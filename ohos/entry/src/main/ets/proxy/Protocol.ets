import { util } from '@kit.ArkTS';

export const PROTOCOL_VERSION: number = 1;
export const DISCOVERY_PORT: number = 45678;
export const DEFAULT_HTTP_PORT: number = 45679;
export const BROADCAST_INTERVAL_MS: number = 1200;
export const PEER_TIMEOUT_MS: number = 10000;

export function effectiveDiscoveryPort(port?: number): number {
  return port !== undefined && port > 0 && port <= 65535 ? port : DISCOVERY_PORT;
}

export type AppMode = 'sender' | 'receiver';
export type InjectionStrategy = 'auto' | 'send_input' | 'clipboard';
export type RouteReason =
  | 'locked'
  | 'force_active'
  | 'input_ready_most_recent'
  | 'fallback_most_recent'
  | 'no_receiver_online';

export interface DiscoveryPacket {
  protocol_version: number;
  device_id: string;
  device_name: string;
  os: string;
  mode: AppMode;
  http_port: number;
  discovery_port?: number;
  group_hash?: string;
  input_ready: boolean;
  force_active: boolean;
  active_app: string;
  window_title: string;
  last_active_ms: number;
  timestamp_ms: number;
}

export interface PeerDevice {
  device_id: string;
  device_name: string;
  os: string;
  ip: string;
  http_port: number;
  discovery_port?: number;
  mode: AppMode;
  input_ready: boolean;
  force_active: boolean;
  active_app: string;
  window_title: string;
  last_active_ms: number;
  last_seen_ms: number;
  is_manual: boolean;
}

export interface RouteDecision {
  target: PeerDevice | null;
  reason: RouteReason;
}

export interface LocalFocusSnapshot {
  input_ready: boolean;
  force_active: boolean;
  active_app: string;
  window_title: string;
  last_active_ms: number;
  detector_note: string;
}

export interface ReceivedLogEntry {
  id: string;
  sender_name: string;
  text: string;
  press_enter: boolean;
  method_used: string;
  ok: boolean;
  error_message: string | null;
  received_at_ms: number;
}

export interface AppSnapshot {
  device_id: string;
  device_name: string;
  os: string;
  mode: AppMode;
  http_port: number;
  passphrase: string;
  injection_strategy: InjectionStrategy;
  locked_target_id: string | null;
  local_focus: LocalFocusSnapshot;
  peers: PeerDevice[];
  route: RouteDecision;
  received_logs: ReceivedLogEntry[];
}

export interface InputRequest {
  request_id: string;
  sender_id: string;
  sender_name: string;
  group_hash: string;
  text: string;
  press_enter: boolean;
  strategy_override: InjectionStrategy | null;
}

export interface InputResponse {
  ok: boolean;
  request_id: string;
  method_used: string;
  error_code: string | null;
  error_message: string | null;
}

export function nowMs(): number {
  return Date.now();
}

export function generateUuidV4(): string {
  const hex = '0123456789abcdef';
  let out = '';
  for (let i = 0; i < 36; i++) {
    if (i === 8 || i === 13 || i === 18 || i === 23) {
      out += '-';
    } else if (i === 14) {
      out += '4';
    } else if (i === 19) {
      out += hex.charAt((Math.floor(Math.random() * 16) & 0x3) | 0x8);
    } else {
      out += hex.charAt(Math.floor(Math.random() * 16));
    }
  }
  return out;
}

export function utf8Encode(text: string): Uint8Array {
  const encoder = util.TextEncoder.create('utf-8');
  return encoder.encodeInto(text);
}

export function utf8Decode(buffer: ArrayBuffer): string {
  const decoder = util.TextDecoder.create('utf-8', { ignoreBOM: true });
  return decoder.decodeToString(new Uint8Array(buffer));
}

const SHA256_K: number[] = [
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2
];

function rotr(value: number, bits: number): number {
  return (value >>> bits) | (value << (32 - bits));
}

function sha256Hex(bytes: Uint8Array): string {
  const bitLen = bytes.length * 8;
  const paddedLen = (((bytes.length + 9 + 63) >> 6) << 6);
  const padded = new Uint8Array(paddedLen);
  padded.set(bytes);
  padded[bytes.length] = 0x80;

  const view = new DataView(padded.buffer);
  const hiBits = Math.floor(bitLen / 0x100000000);
  const loBits = bitLen >>> 0;
  view.setUint32(paddedLen - 8, hiBits, false);
  view.setUint32(paddedLen - 4, loBits, false);

  let h0 = 0x6a09e667;
  let h1 = 0xbb67ae85;
  let h2 = 0x3c6ef372;
  let h3 = 0xa54ff53a;
  let h4 = 0x510e527f;
  let h5 = 0x9b05688c;
  let h6 = 0x1f83d9ab;
  let h7 = 0x5be0cd19;

  const w = new Uint32Array(64);
  for (let offset = 0; offset < paddedLen; offset += 64) {
    for (let i = 0; i < 16; i++) {
      w[i] = view.getUint32(offset + i * 4, false);
    }
    for (let i = 16; i < 64; i++) {
      const s0 = rotr(w[i - 15], 7) ^ rotr(w[i - 15], 18) ^ (w[i - 15] >>> 3);
      const s1 = rotr(w[i - 2], 17) ^ rotr(w[i - 2], 19) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }

    let a = h0;
    let b = h1;
    let c = h2;
    let d = h3;
    let e = h4;
    let f = h5;
    let g = h6;
    let h = h7;

    for (let i = 0; i < 64; i++) {
      const s1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
      const ch = (e & f) ^ (~e & g);
      const temp1 = (h + s1 + ch + SHA256_K[i] + w[i]) >>> 0;
      const s0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const temp2 = (s0 + maj) >>> 0;

      h = g;
      g = f;
      f = e;
      e = (d + temp1) >>> 0;
      d = c;
      c = b;
      b = a;
      a = (temp1 + temp2) >>> 0;
    }

    h0 = (h0 + a) >>> 0;
    h1 = (h1 + b) >>> 0;
    h2 = (h2 + c) >>> 0;
    h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0;
    h5 = (h5 + f) >>> 0;
    h6 = (h6 + g) >>> 0;
    h7 = (h7 + h) >>> 0;
  }

  const words: number[] = [h0, h1, h2, h3, h4, h5, h6, h7];
  let hex = '';
  for (let i = 0; i < words.length; i++) {
    hex += (words[i] >>> 0).toString(16).padStart(8, '0');
  }
  return hex;
}

/**
 * Matches Rust compute_group_hash("input-proxy-group-v1:" + trimmed).
 */
export function computeGroupHash(passphrase: string): string {
  const trimmed = passphrase.trim();
  if (trimmed.length === 0) {
    return '';
  }
  return sha256Hex(utf8Encode('input-proxy-group-v1:' + trimmed));
}

function pickMostRecent(list: PeerDevice[]): PeerDevice {
  let best = list[0];
  for (let i = 1; i < list.length; i++) {
    const p = list[i];
    if (
      p.last_active_ms > best.last_active_ms ||
      (p.last_active_ms === best.last_active_ms && p.last_seen_ms > best.last_seen_ms)
    ) {
      best = p;
    }
  }
  return best;
}

/**
 * Pure routing policy matching src-tauri/src/router.rs.
 */
export function selectTarget(
  peers: PeerDevice[],
  lockedDeviceId: string | null,
  currentNowMs: number
): RouteDecision {
  const receivers: PeerDevice[] = [];
  for (let i = 0; i < peers.length; i++) {
    const p = peers[i];
    if (p.mode === 'receiver' && (p.is_manual || currentNowMs - p.last_seen_ms <= PEER_TIMEOUT_MS)) {
      receivers.push(p);
    }
  }

  if (receivers.length === 0) {
    return { target: null, reason: 'no_receiver_online' };
  }

  if (lockedDeviceId !== null) {
    for (let i = 0; i < receivers.length; i++) {
      if (receivers[i].device_id === lockedDeviceId) {
        return { target: receivers[i], reason: 'locked' };
      }
    }
  }

  const forced: PeerDevice[] = [];
  for (let i = 0; i < receivers.length; i++) {
    if (receivers[i].force_active) {
      forced.push(receivers[i]);
    }
  }
  if (forced.length > 0) {
    return { target: pickMostRecent(forced), reason: 'force_active' };
  }

  const ready: PeerDevice[] = [];
  for (let i = 0; i < receivers.length; i++) {
    if (receivers[i].input_ready) {
      ready.push(receivers[i]);
    }
  }
  if (ready.length > 0) {
    return { target: pickMostRecent(ready), reason: 'input_ready_most_recent' };
  }

  return { target: pickMostRecent(receivers), reason: 'fallback_most_recent' };
}
