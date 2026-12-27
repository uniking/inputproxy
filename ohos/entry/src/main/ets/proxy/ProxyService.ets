import { connection, http, socket } from '@kit.NetworkKit';
import { wifiManager } from '@kit.ConnectivityKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  AppMode,
  AppSnapshot,
  BROADCAST_INTERVAL_MS,
  computeGroupHash,
  DEFAULT_HTTP_PORT,
  DISCOVERY_PORT,
  DiscoveryPacket,
  effectiveDiscoveryPort,
  generateUuidV4,
  InjectionStrategy,
  InputRequest,
  InputResponse,
  LocalFocusSnapshot,
  nowMs,
  PEER_TIMEOUT_MS,
  PeerDevice,
  PROTOCOL_VERSION,
  ReceivedLogEntry,
  selectTarget,
  utf8Decode,
  utf8Encode
} from './Protocol';

const DOMAIN = 0x0000;
const TAG = 'InputProxyService';
const RECOVERY_COOLDOWN_MS = 2000;
const MAX_CONSECUTIVE_SEND_ERRORS = 3;

interface CommandArgs {
  suspended?: boolean;
  mode?: AppMode;
  name?: string;
  passphrase?: string;
  strategy?: InjectionStrategy;
  active?: boolean;
  deviceId?: string | null;
  ip?: string;
  port?: number | null;
  text?: string;
  pressEnter?: boolean;
  targetDeviceId?: string | null;
}

export class ProxyService {
  private deviceId: string = generateUuidV4();
  private deviceName: string = 'HarmonyOS';
  private osName: string = 'harmonyos';
  private mode: AppMode = 'sender';
  private httpPort: number = DEFAULT_HTTP_PORT;
  private discoveryPort: number = DISCOVERY_PORT;
  private passphrase: string = '';
  private injectionStrategy: InjectionStrategy = 'auto';
  private forceActive: boolean = false;
  private lockedTargetId: string | null = null;
  private localFocus: LocalFocusSnapshot = {
    input_ready: false,
    force_active: false,
    active_app: '',
    window_title: '',
    last_active_ms: nowMs(),
    detector_note: 'harmonyos_sender'
  };
  private peers: Map<string, PeerDevice> = new Map<string, PeerDevice>();
  private receivedLogs: ReceivedLogEntry[] = [];

  private udpSocket: socket.UDPSocket | null = null;
  private broadcastTimer: number = -1;
  private burstTimers: number[] = [];
  private recoveryTimer: number = -1;
  private netConn: connection.NetConnection | null = null;

  private foreground: boolean = false;
  private initInProgress: boolean = false;
  private pendingClose: Promise<void> = Promise.resolve();
  private generation: number = 0;
  private consecutiveSendErrors: number = 0;
  private lastRestartMs: number = 0;

  constructor() {
    try {
      const market = deviceInfo.marketName;
      const model = deviceInfo.productModel;
      if (market && market.trim().length > 0) {
        this.deviceName = market.trim();
      } else if (model && model.trim().length > 0) {
        this.deviceName = model.trim();
      }
    } catch (err) {
      hilog.warn(DOMAIN, TAG, 'Failed to read deviceInfo: %{public}s', String(err));
    }
  }

  public start(): void {
    this.registerNetListener();
    this.onForeground();
  }

  public onForeground(): void {
    if (this.foreground) {
      if (this.udpSocket !== null) {
        this.broadcastAndUnicast();
        return;
      }
      if (this.initInProgress) {
        return;
      }
    }
    this.foreground = true;
    hilog.info(DOMAIN, TAG, 'App entered foreground, starting discovery');
    this.restartDiscovery('foreground');
  }

  public onBackground(): void {
    if (!this.foreground) {
      return;
    }
    this.foreground = false;
    this.initInProgress = false;
    hilog.info(DOMAIN, TAG, 'App entered background, releasing UDP socket');
    this.generation += 1;
    this.teardownDiscovery();
  }

  public stop(): void {
    this.foreground = false;
    this.generation += 1;
    this.teardownDiscovery();
    this.unregisterNetListener();
  }

  private registerNetListener(): void {
    if (this.netConn !== null) {
      return;
    }
    try {
      const conn = connection.createNetConnection();
      this.netConn = conn;
      conn.on('netAvailable', () => {
        if (this.foreground) {
          hilog.info(DOMAIN, TAG, 'Network became available, scheduling discovery recovery');
          this.scheduleRecovery('net_available');
        }
      });
      conn.on('netConnectionPropertiesChange', () => {
        if (this.foreground) {
          hilog.info(DOMAIN, TAG, 'Network properties changed, scheduling discovery recovery');
          this.scheduleRecovery('net_props_change');
        }
      });
      conn.register((err) => {
        if (err) {
          hilog.warn(DOMAIN, TAG, 'NetConnection register error: %{public}s', JSON.stringify(err));
        }
      });
    } catch (err) {
      hilog.warn(DOMAIN, TAG, 'Failed to register NetConnection: %{public}s', String(err));
    }
  }

  private unregisterNetListener(): void {
    if (this.netConn === null) {
      return;
    }
    const conn = this.netConn;
    this.netConn = null;
    try {
      conn.unregister((err) => {
        if (err) {
          hilog.debug(DOMAIN, TAG, 'NetConnection unregister warning: %{public}s', JSON.stringify(err));
        }
      });
    } catch (err) {
      hilog.debug(DOMAIN, TAG, 'NetConnection unregister threw: %{public}s', String(err));
    }
  }

  private clearTimers(): void {
    if (this.broadcastTimer !== -1) {
      clearInterval(this.broadcastTimer);
      this.broadcastTimer = -1;
    }
    if (this.recoveryTimer !== -1) {
      clearTimeout(this.recoveryTimer);
      this.recoveryTimer = -1;
    }
    for (let i = 0; i < this.burstTimers.length; i++) {
      clearTimeout(this.burstTimers[i]);
    }
    this.burstTimers = [];
  }

  private teardownDiscovery(): void {
    this.clearTimers();
    this.consecutiveSendErrors = 0;
    if (this.udpSocket !== null) {
      const oldSocket = this.udpSocket;
      this.udpSocket = null;
      try {
        oldSocket.off('message');
        oldSocket.off('error');
        oldSocket.off('close');
        this.pendingClose = oldSocket.close().catch((err: Error) => {
          hilog.debug(DOMAIN, TAG, 'Close UDP socket warning: %{public}s', String(err));
        });
      } catch (err) {
        hilog.debug(DOMAIN, TAG, 'Failed to close UDP socket: %{public}s', String(err));
      }
    }
  }

  private scheduleRecovery(reason: string): void {
    if (!this.foreground) {
      return;
    }
    const elapsed = nowMs() - this.lastRestartMs;
    if (elapsed >= RECOVERY_COOLDOWN_MS) {
      this.restartDiscovery(reason);
      return;
    }
    if (this.recoveryTimer !== -1) {
      return;
    }
    const delay = RECOVERY_COOLDOWN_MS - elapsed;
    const expectedGen = this.generation;
    this.recoveryTimer = setTimeout(() => {
      this.recoveryTimer = -1;
      if (this.foreground && this.generation === expectedGen) {
        this.restartDiscovery(reason);
      }
    }, delay);
  }

  private restartDiscovery(reason: string): void {
    if (!this.foreground) {
      return;
    }
    this.lastRestartMs = nowMs();
    this.generation += 1;
    const gen = this.generation;
    hilog.info(DOMAIN, TAG, 'Restarting UDP discovery (reason=%{public}s, gen=%{public}d)', reason, gen);
    this.teardownDiscovery();
    this.initUdpDiscovery(gen);
  }

  private currentGroupHash(): string {
    return computeGroupHash(this.passphrase);
  }

  private buildDiscoveryPacket(): DiscoveryPacket {
    return {
      protocol_version: PROTOCOL_VERSION,
      device_id: this.deviceId,
      device_name: this.deviceName,
      os: this.osName,
      mode: this.mode,
      http_port: this.httpPort,
      discovery_port: this.discoveryPort,
      group_hash: this.currentGroupHash(),
      input_ready: this.localFocus.input_ready || this.forceActive,
      force_active: this.forceActive,
      active_app: this.localFocus.active_app,
      window_title: this.localFocus.window_title,
      last_active_ms: this.localFocus.last_active_ms,
      timestamp_ms: nowMs()
    };
  }

  private async initUdpDiscovery(gen: number): Promise<void> {
    this.initInProgress = true;
    let udp: socket.UDPSocket | null = null;
    try {
      // Wait for any previous socket close to finish so port 45678 is free before rebinding.
      await this.pendingClose;
      if (this.generation !== gen || !this.foreground) {
        return;
      }

      const attachListeners = (sock: socket.UDPSocket): void => {
        sock.on('message', (info: socket.SocketMessageInfo) => {
          if (this.generation !== gen || !this.foreground) {
            return;
          }
          this.handleUdpMessage(info);
        });

        sock.on('error', (err) => {
          if (this.generation !== gen || !this.foreground) {
            return;
          }
          hilog.warn(DOMAIN, TAG, 'UDP socket error (gen=%{public}d): %{public}s', gen, JSON.stringify(err));
          this.scheduleRecovery('socket_error');
        });

        sock.on('close', () => {
          if (this.generation !== gen || !this.foreground) {
            return;
          }
          hilog.warn(DOMAIN, TAG, 'UDP socket closed unexpectedly (gen=%{public}d)', gen);
          this.scheduleRecovery('socket_closed');
        });
      };

      udp = socket.constructUDPSocketInstance();
      attachListeners(udp);

      let boundPort: number = DISCOVERY_PORT;
      const primaryAddr: socket.NetAddress = {
        address: '0.0.0.0',
        port: DISCOVERY_PORT,
        family: 1
      };
      try {
        await udp.bind(primaryAddr);
      } catch (primaryErr) {
        hilog.warn(
          DOMAIN,
          TAG,
          'UDP discovery port %{public}d unavailable (%{public}s); falling back to ephemeral port',
          DISCOVERY_PORT,
          String(primaryErr)
        );
        try {
          udp.off('message');
          udp.off('error');
          udp.off('close');
          await udp.close();
        } catch (_e) {
          // ignore
        }
        if (this.generation !== gen || !this.foreground) {
          return;
        }
        udp = socket.constructUDPSocketInstance();
        attachListeners(udp);
        const fallbackAddr: socket.NetAddress = {
          address: '0.0.0.0',
          port: 0,
          family: 1
        };
        await udp.bind(fallbackAddr);
        const localAddr = await udp.getLocalAddress();
        boundPort = effectiveDiscoveryPort(localAddr.port);
      }

      if (this.generation !== gen || !this.foreground) {
        try {
          udp.off('message');
          udp.off('error');
          udp.off('close');
          await udp.close();
        } catch (_e) {
          // ignore
        }
        return;
      }

      const extraOptions: socket.UDPExtraOptions = {
        broadcast: true,
        reuseAddress: true
      };
      try {
        await udp.setExtraOptions(extraOptions);
      } catch (optErr) {
        hilog.warn(DOMAIN, TAG, 'setExtraOptions warning: %{public}s', String(optErr));
      }

      if (this.generation !== gen || !this.foreground) {
        try {
          udp.off('message');
          udp.off('error');
          udp.off('close');
          await udp.close();
        } catch (_e) {
          // ignore
        }
        return;
      }

      this.udpSocket = udp;
      this.discoveryPort = boundPort;
      this.consecutiveSendErrors = 0;

      // Rapid bursts (0ms, 200ms, 500ms) for instant discovery on launch & resume
      this.broadcastAndUnicast();
      const burstDelays: number[] = [200, 500];
      for (let i = 0; i < burstDelays.length; i++) {
        const t = setTimeout(() => {
          if (this.generation === gen && this.foreground) {
            this.broadcastAndUnicast();
          }
        }, burstDelays[i]);
        this.burstTimers.push(t);
      }

      this.broadcastTimer = setInterval(() => {
        if (this.generation !== gen || !this.foreground) {
          return;
        }
        this.broadcastAndUnicast();
        this.pruneStalePeers();
      }, BROADCAST_INTERVAL_MS);

      hilog.info(DOMAIN, TAG, 'UDP discovery bound on port %{public}d (gen=%{public}d)', boundPort, gen);
    } catch (err) {
      hilog.error(DOMAIN, TAG, 'Failed to init UDP discovery (gen=%{public}d): %{public}s', gen, String(err));
      if (udp !== null) {
        try {
          udp.off('message');
          udp.off('error');
          udp.off('close');
          udp.close().catch(() => {});
        } catch (_e) {
          // ignore
        }
      }
      if (this.generation === gen && this.foreground) {
        this.scheduleRecovery('init_failed');
      }
    } finally {
      if (this.generation === gen) {
        this.initInProgress = false;
      }
    }
  }

  private handleUdpMessage(info: socket.SocketMessageInfo): void {
    try {
      const text = utf8Decode(info.message);
      const packet = JSON.parse(text) as DiscoveryPacket;
      if (
        !packet ||
        packet.protocol_version !== PROTOCOL_VERSION ||
        !packet.device_id ||
        packet.device_id === this.deviceId
      ) {
        return;
      }

      const pktGroup = packet.group_hash ?? '';
      if (pktGroup !== this.currentGroupHash()) {
        return;
      }

      const remoteIp = info.remoteInfo.address;
      const now = nowMs();
      const existing = this.peers.get(packet.device_id);
      const peerDiscoveryPort = effectiveDiscoveryPort(packet.discovery_port);
      const shouldReply =
        existing === undefined ||
        existing.ip !== remoteIp ||
        effectiveDiscoveryPort(existing.discovery_port) !== peerDiscoveryPort;

      const peer: PeerDevice = {
        device_id: packet.device_id,
        device_name: packet.device_name || 'Unknown',
        os: packet.os || 'unknown',
        ip: remoteIp,
        http_port: packet.http_port || DEFAULT_HTTP_PORT,
        discovery_port: peerDiscoveryPort,
        mode: packet.mode === 'receiver' ? 'receiver' : 'sender',
        input_ready: Boolean(packet.input_ready),
        force_active: Boolean(packet.force_active),
        active_app: packet.active_app || '',
        window_title: packet.window_title || '',
        last_active_ms: typeof packet.last_active_ms === 'number' ? packet.last_active_ms : now,
        last_seen_ms: now,
        is_manual: existing ? existing.is_manual : false
      };

      this.peers.set(packet.device_id, peer);

      // Instant unicast reply when hearing a new peer or a peer whose IP/port changed
      if (shouldReply && remoteIp.length > 0) {
        this.sendUdpJson(remoteIp, peerDiscoveryPort, this.buildDiscoveryPacket());
      }
    } catch (err) {
      hilog.debug(DOMAIN, TAG, 'Ignoring malformed UDP packet: %{public}s', String(err));
    }
  }

  private getDirectedBroadcastIp(): string | null {
    try {
      const ipInfo = wifiManager.getIpInfo();
      if (ipInfo && ipInfo.ipAddress !== 0 && ipInfo.netmask !== 0) {
        // HarmonyOS wifiManager returns big-endian IPv4 integers
        const ip = ipInfo.ipAddress >>> 0;
        const mask = ipInfo.netmask >>> 0;
        const bcast = ((ip & mask) | (~mask >>> 0)) >>> 0;
        const a = (bcast >>> 24) & 0xff;
        const b = (bcast >>> 16) & 0xff;
        const c = (bcast >>> 8) & 0xff;
        const d = bcast & 0xff;
        if (a !== 0 && a !== 127) {
          return `${a}.${b}.${c}.${d}`;
        }
      }
    } catch (err) {
      hilog.debug(DOMAIN, TAG, 'wifiManager.getIpInfo unavailable: %{public}s', String(err));
    }
    return null;
  }

  private sendUdpJson(address: string, port: number, packet: DiscoveryPacket): void {
    const activeSocket = this.udpSocket;
    if (activeSocket === null || !this.foreground) {
      return;
    }
    const gen = this.generation;
    try {
      const payload = utf8Encode(JSON.stringify(packet));
      const sendOpts: socket.UDPSendOptions = {
        data: payload.buffer,
        address: {
          address: address,
          port: port,
          family: 1
        }
      };
      activeSocket.send(sendOpts)
        .then(() => {
          if (this.generation === gen) {
            this.consecutiveSendErrors = 0;
          }
        })
        .catch((err: Error) => {
          if (this.generation !== gen || !this.foreground) {
            return;
          }
          hilog.debug(DOMAIN, TAG, 'UDP send to %{public}s failed: %{public}s', address, String(err));
          this.consecutiveSendErrors += 1;
          if (this.consecutiveSendErrors >= MAX_CONSECUTIVE_SEND_ERRORS) {
            this.consecutiveSendErrors = 0;
            this.scheduleRecovery('send_failures');
          }
        });
    } catch (err) {
      hilog.debug(DOMAIN, TAG, 'UDP send threw: %{public}s', String(err));
      this.consecutiveSendErrors += 1;
      if (this.consecutiveSendErrors >= MAX_CONSECUTIVE_SEND_ERRORS) {
        this.consecutiveSendErrors = 0;
        this.scheduleRecovery('send_exception');
      }
    }
  }

  private broadcastAndUnicast(): void {
    if (this.udpSocket === null || !this.foreground) {
      return;
    }
    const packet = this.buildDiscoveryPacket();
    const sentTargets = new Set<string>();

    const directed = this.getDirectedBroadcastIp();
    if (directed !== null) {
      const key = `${directed}:${DISCOVERY_PORT}`;
      sentTargets.add(key);
      this.sendUdpJson(directed, DISCOVERY_PORT, packet);
    }

    const limitedKey = `255.255.255.255:${DISCOVERY_PORT}`;
    if (!sentTargets.has(limitedKey)) {
      sentTargets.add(limitedKey);
      this.sendUdpJson('255.255.255.255', DISCOVERY_PORT, packet);
    }

    this.peers.forEach((peer: PeerDevice) => {
      if (peer.ip) {
        const peerPort = effectiveDiscoveryPort(peer.discovery_port);
        const key = `${peer.ip}:${peerPort}`;
        if (!sentTargets.has(key)) {
          sentTargets.add(key);
          this.sendUdpJson(peer.ip, peerPort, packet);
        }
      }
    });
  }

  private pruneStalePeers(): void {
    const current = nowMs();
    const toRemove: string[] = [];
    this.peers.forEach((peer: PeerDevice, id: string) => {
      if (!peer.is_manual && current - peer.last_seen_ms > PEER_TIMEOUT_MS) {
        toRemove.push(id);
      }
    });
    for (let i = 0; i < toRemove.length; i++) {
      this.peers.delete(toRemove[i]);
    }
  }

  public getSnapshot(): AppSnapshot {
    const peerList: PeerDevice[] = [];
    this.peers.forEach((peer: PeerDevice) => {
      peerList.push(peer);
    });
    peerList.sort((a: PeerDevice, b: PeerDevice) => {
      if (a.input_ready !== b.input_ready) {
        return a.input_ready ? -1 : 1;
      }
      return b.last_active_ms - a.last_active_ms;
    });

    const route = selectTarget(peerList, this.lockedTargetId, nowMs());
    const focusCopy: LocalFocusSnapshot = {
      input_ready: this.localFocus.input_ready,
      force_active: this.forceActive,
      active_app: this.localFocus.active_app,
      window_title: this.localFocus.window_title,
      last_active_ms: this.localFocus.last_active_ms,
      detector_note: this.localFocus.detector_note
    };

    return {
      device_id: this.deviceId,
      device_name: this.deviceName,
      os: this.osName,
      mode: this.mode,
      http_port: this.httpPort,
      passphrase: this.passphrase,
      injection_strategy: this.injectionStrategy,
      locked_target_id: this.lockedTargetId,
      local_focus: focusCopy,
      peers: peerList,
      route: route,
      received_logs: this.receivedLogs.slice()
    };
  }

  private async probePeer(ip: string, port: number): Promise<DiscoveryPacket> {
    const url = `http://${ip}:${port}/api/v1/status`;
    const httpReq = http.createHttp();
    try {
      const resp = await httpReq.request(url, {
        method: http.RequestMethod.GET,
        connectTimeout: 4000,
        readTimeout: 4000,
        expectDataType: http.HttpDataType.STRING
      });
      if (resp.responseCode < 200 || resp.responseCode >= 300) {
        throw new Error(`目标返回异常状态: HTTP ${resp.responseCode}`);
      }
      const raw = typeof resp.result === 'string' ? resp.result : String(resp.result);
      return JSON.parse(raw) as DiscoveryPacket;
    } catch (err) {
      if (err instanceof Error) {
        throw err;
      }
      throw new Error(`无法连接到 ${url}: ${String(err)}`);
    } finally {
      httpReq.destroy();
    }
  }

  private async postInput(peer: PeerDevice, req: InputRequest): Promise<InputResponse> {
    const url = `http://${peer.ip}:${peer.http_port}/api/v1/input`;
    const httpReq = http.createHttp();
    try {
      const resp = await httpReq.request(url, {
        method: http.RequestMethod.POST,
        header: {
          'Content-Type': 'application/json'
        },
        extraData: JSON.stringify(req),
        connectTimeout: 4000,
        readTimeout: 4000,
        expectDataType: http.HttpDataType.STRING
      });
      const raw = typeof resp.result === 'string' ? resp.result : String(resp.result);
      const body = JSON.parse(raw) as InputResponse;
      if (!body.ok) {
        throw new Error(body.error_message || '目标设备注入失败');
      }
      return body;
    } catch (err) {
      if (err instanceof Error) {
        throw err;
      }
      throw new Error(`无法连接到 ${peer.device_name} (${url}): ${String(err)}`);
    } finally {
      httpReq.destroy();
    }
  }

  public async handleCommand(cmd: string, argsJson: string): Promise<string> {
    const args = (argsJson && argsJson.length > 0 ? JSON.parse(argsJson) : {}) as CommandArgs;

    switch (cmd) {
      case 'get_snapshot':
        return JSON.stringify(this.getSnapshot());

      case 'set_background_suspended': {
        // HarmonyOS native onPageShow/onPageHide is the authoritative lifecycle source;
        // ignore delayed WebView visibility events so they cannot tear down an active socket.
        return JSON.stringify(null);
      }

      case 'set_mode': {
        if (args.mode === 'sender' || args.mode === 'receiver') {
          this.mode = args.mode;
          this.broadcastAndUnicast();
        }
        return JSON.stringify(this.getSnapshot());
      }

      case 'set_device_name': {
        const trimmed = (args.name || '').trim();
        if (trimmed.length === 0) {
          throw new Error('设备名称不能为空');
        }
        this.deviceName = trimmed;
        this.broadcastAndUnicast();
        return JSON.stringify(this.getSnapshot());
      }

      case 'set_passphrase': {
        this.passphrase = (args.passphrase || '').trim();
        this.lockedTargetId = null;
        this.peers.clear();
        this.broadcastAndUnicast();
        return JSON.stringify(this.getSnapshot());
      }

      case 'set_injection_strategy': {
        if (
          args.strategy === 'auto' ||
          args.strategy === 'send_input' ||
          args.strategy === 'clipboard'
        ) {
          this.injectionStrategy = args.strategy;
        }
        return JSON.stringify(this.getSnapshot());
      }

      case 'set_force_active': {
        this.forceActive = Boolean(args.active);
        if (this.forceActive) {
          this.localFocus.last_active_ms = nowMs();
        }
        this.broadcastAndUnicast();
        return JSON.stringify(this.getSnapshot());
      }

      case 'set_locked_target': {
        this.lockedTargetId = args.deviceId ?? null;
        return JSON.stringify(this.getSnapshot());
      }

      case 'add_manual_peer': {
        const cleanIp = (args.ip || '').trim();
        if (cleanIp.length === 0) {
          throw new Error('IP 地址不能为空');
        }
        const port = args.port && args.port > 0 ? args.port : DEFAULT_HTTP_PORT;
        const packet = await this.probePeer(cleanIp, port);
        if ((packet.group_hash ?? '') !== this.currentGroupHash()) {
          throw new Error('目标设备的分组口令与本机不一致，请先统一设置相同口令');
        }
        const peer: PeerDevice = {
          device_id: packet.device_id,
          device_name: packet.device_name,
          os: packet.os,
          ip: cleanIp,
          http_port: packet.http_port || port,
          discovery_port: effectiveDiscoveryPort(packet.discovery_port),
          mode: packet.mode === 'receiver' ? 'receiver' : 'sender',
          input_ready: Boolean(packet.input_ready),
          force_active: Boolean(packet.force_active),
          active_app: packet.active_app || '',
          window_title: packet.window_title || '',
          last_active_ms: packet.last_active_ms || nowMs(),
          last_seen_ms: nowMs(),
          is_manual: true
        };
        this.peers.set(packet.device_id, peer);
        return JSON.stringify(this.getSnapshot());
      }

      case 'remove_manual_peer': {
        const id = args.deviceId || '';
        this.peers.delete(id);
        if (this.lockedTargetId === id) {
          this.lockedTargetId = null;
        }
        return JSON.stringify(this.getSnapshot());
      }

      case 'send_input': {
        const text = args.text ?? '';
        const pressEnter = Boolean(args.pressEnter);
        if (text.length === 0 && !pressEnter) {
          throw new Error('发送内容不能为空');
        }
        const snap = this.getSnapshot();
        let target: PeerDevice | null = null;
        if (args.targetDeviceId) {
          for (let i = 0; i < snap.peers.length; i++) {
            if (snap.peers[i].device_id === args.targetDeviceId) {
              target = snap.peers[i];
              break;
            }
          }
          if (target === null) {
            throw new Error('指定的目标设备已离线');
          }
        } else {
          target = snap.route.target;
          if (target === null) {
            throw new Error('局域网内未发现处于「输入法模式」的在线电脑');
          }
        }

        const req: InputRequest = {
          request_id: generateUuidV4(),
          sender_id: this.deviceId,
          sender_name: this.deviceName,
          group_hash: this.currentGroupHash(),
          text: text,
          press_enter: pressEnter,
          strategy_override: null
        };
        const resp = await this.postInput(target, req);
        return JSON.stringify(resp);
      }

      case 'clear_received_logs': {
        this.receivedLogs = [];
        return JSON.stringify(this.getSnapshot());
      }

      default:
        throw new Error(`Unsupported command: ${cmd}`);
    }
  }
}
