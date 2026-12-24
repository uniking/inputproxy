use crate::protocol::{
    now_ms, DiscoveryPacket, PeerDevice, BROADCAST_INTERVAL_MS, DISCOVERY_PORT, PEER_TIMEOUT_MS,
    PROTOCOL_VERSION,
};
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::{watch, Notify, RwLock};
use tracing::{debug, info, warn};

pub type PeerMap = Arc<RwLock<HashMap<String, PeerDevice>>>;

pub fn create_discovery_socket() -> std::io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;

    let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT);
    socket.bind(&bind_addr.into())?;

    let std_socket: std::net::UdpSocket = socket.into();
    UdpSocket::from_std(std_socket)
}

/// Collects (local_ipv4, directed_broadcast_ipv4) for every active non-loopback,
/// non-link-local IPv4 interface so multi-NIC hosts (WSL/Hyper-V/VPN/Wi-Fi) broadcast on all LANs.
fn collect_lan_broadcast_targets() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let mut targets = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let if_addrs::IfAddr::V4(v4) = iface.addr {
                let ip = v4.ip;
                if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
                    continue;
                }
                let mask = v4.netmask;
                // Skip /32 point-to-point interfaces (e.g. Tailscale) for subnet broadcast
                if mask == Ipv4Addr::BROADCAST {
                    continue;
                }
                let bcast = v4.broadcast.unwrap_or_else(|| {
                    let ip_u = u32::from(ip);
                    let mask_u = u32::from(mask);
                    Ipv4Addr::from((ip_u & mask_u) | !mask_u)
                });
                if seen.insert((ip, bcast)) {
                    targets.push((ip, bcast));
                }
            }
        }
    }

    targets
}

/// Sends a payload out each local IPv4 interface's directed broadcast address,
/// falls back to 255.255.255.255, and also unicasts directly to all known peers
/// (bypassing Android Wi-Fi broadcast power-save filters).
async fn broadcast_and_unicast(
    main_socket: &UdpSocket,
    peers: &PeerMap,
    payload: &[u8],
) {
    // 1. Per-interface directed broadcast (critical on Windows with WSL/Hyper-V/VirtualBox)
    let targets = collect_lan_broadcast_targets();
    for (local_ip, bcast_ip) in targets {
        if let Ok(sock) = std::net::UdpSocket::bind(SocketAddrV4::new(local_ip, 0)) {
            let _ = sock.set_broadcast(true);
            let dst = SocketAddrV4::new(bcast_ip, DISCOVERY_PORT);
            let _ = sock.send_to(payload, dst);
        }
    }

    // 2. Limited broadcast fallback
    let limited_bcast: SocketAddr =
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, DISCOVERY_PORT));
    if let Err(err) = main_socket.send_to(payload, limited_bcast).await {
        debug!("Limited UDP broadcast failed: {err}");
    }

    // 3. Direct unicast to known peers so real-time status updates are never dropped by Wi-Fi filters
    let peer_ips: Vec<Ipv4Addr> = {
        let map = peers.read().await;
        map.values()
            .filter_map(|p| p.ip.parse::<Ipv4Addr>().ok())
            .collect()
    };
    for ip in peer_ips {
        let dst = SocketAddr::V4(SocketAddrV4::new(ip, DISCOVERY_PORT));
        let _ = main_socket.send_to(payload, dst).await;
    }
}

pub fn spawn_discovery_tasks<F>(
    own_device_id: String,
    peers: PeerMap,
    broadcast_notify: Arc<Notify>,
    mut suspend_rx: watch::Receiver<bool>,
    build_packet: F,
) where
    F: Fn() -> DiscoveryPacket + Send + Sync + 'static,
{
    let build_packet = Arc::new(build_packet);

    tokio::spawn(async move {
        loop {
            // Park with zero timers and zero open sockets while background-suspended.
            if *suspend_rx.borrow() {
                info!("UDP discovery suspended (background power-save)");
                while *suspend_rx.borrow() {
                    if suspend_rx.changed().await.is_err() {
                        return;
                    }
                }
                info!("UDP discovery resumed (foreground)");
            }

            let socket = match create_discovery_socket() {
                Ok(s) => Arc::new(s),
                Err(err) => {
                    warn!("Failed to bind UDP discovery socket on port {DISCOVERY_PORT}: {err}");
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(2)) => continue,
                        res = suspend_rx.changed() => {
                            if res.is_err() {
                                return;
                            }
                            continue;
                        }
                    }
                }
            };

            // Listener task with instant unicast reply to newly discovered peers
            let recv_sock = Arc::clone(&socket);
            let recv_peers = Arc::clone(&peers);
            let recv_own_id = own_device_id.clone();
            let recv_build_packet = Arc::clone(&build_packet);
            let recv_handle = tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                loop {
                    match recv_sock.recv_from(&mut buf).await {
                        Ok((len, src_addr)) => {
                            if let Ok(packet) =
                                serde_json::from_slice::<DiscoveryPacket>(&buf[..len])
                            {
                                if packet.protocol_version != PROTOCOL_VERSION
                                    || packet.device_id == recv_own_id
                                {
                                    continue;
                                }
                                let own_pkt = recv_build_packet();
                                if packet.group_hash != own_pkt.group_hash {
                                    continue;
                                }
                                let now = now_ms();
                                let ip_str = match src_addr {
                                    SocketAddr::V4(v4) => v4.ip().to_string(),
                                    SocketAddr::V6(v6) => v6.ip().to_string(),
                                };
                                let peer = PeerDevice {
                                    device_id: packet.device_id.clone(),
                                    device_name: packet.device_name,
                                    os: packet.os,
                                    ip: ip_str,
                                    http_port: packet.http_port,
                                    mode: packet.mode,
                                    input_ready: packet.input_ready,
                                    force_active: packet.force_active,
                                    active_app: packet.active_app,
                                    window_title: packet.window_title,
                                    last_active_ms: packet.last_active_ms,
                                    last_seen_ms: now,
                                    is_manual: false,
                                };

                                let is_new = {
                                    let mut map = recv_peers.write().await;
                                    let existed = map.contains_key(&packet.device_id);
                                    map.insert(packet.device_id, peer);
                                    !existed
                                };

                                // Instantly unicast our own status back when we hear a new peer (<50ms discovery!)
                                if is_new {
                                    if let SocketAddr::V4(v4) = src_addr {
                                        let reply_addr = SocketAddr::V4(SocketAddrV4::new(
                                            *v4.ip(),
                                            DISCOVERY_PORT,
                                        ));
                                        let reply_pkt = recv_build_packet();
                                        if let Ok(reply_bytes) = serde_json::to_vec(&reply_pkt) {
                                            let _ =
                                                recv_sock.send_to(&reply_bytes, reply_addr).await;
                                        }
                                    }
                                }
                            }
                        }
                        Err(err) => {
                            debug!("UDP recv error: {err}");
                            tokio::time::sleep(Duration::from_millis(200)).await;
                        }
                    }
                }
            });

            // Rapid startup / foreground-resume bursts (0ms, 150ms, 250ms) for instant discovery
            let mut suspended = false;
            for delay_ms in [0u64, 150, 250] {
                if delay_ms > 0 {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
                        res = suspend_rx.changed() => {
                            if res.is_err() {
                                recv_handle.abort();
                                let _ = recv_handle.await;
                                return;
                            }
                            if *suspend_rx.borrow() {
                                suspended = true;
                                break;
                            }
                        }
                    }
                }
                if *suspend_rx.borrow() {
                    suspended = true;
                    break;
                }
                let packet = build_packet();
                if let Ok(payload) = serde_json::to_vec(&packet) {
                    broadcast_and_unicast(&socket, &peers, &payload).await;
                }
            }

            // Periodic broadcaster + stale-peer pruner task
            if !suspended {
                let mut interval =
                    tokio::time::interval(Duration::from_millis(BROADCAST_INTERVAL_MS));
                // Skip the immediate tick since the rapid burst above just sent packets.
                interval.tick().await;

                loop {
                    tokio::select! {
                        _ = interval.tick() => {}
                        _ = broadcast_notify.notified() => {}
                        res = suspend_rx.changed() => {
                            if res.is_err() {
                                recv_handle.abort();
                                let _ = recv_handle.await;
                                return;
                            }
                            if *suspend_rx.borrow() {
                                break;
                            }
                            continue;
                        }
                    }

                    if *suspend_rx.borrow() {
                        break;
                    }

                    let packet = build_packet();
                    if let Ok(payload) = serde_json::to_vec(&packet) {
                        broadcast_and_unicast(&socket, &peers, &payload).await;
                    }

                    // Prune timed-out non-manual peers
                    let now = now_ms();
                    let mut map = peers.write().await;
                    map.retain(|_, p| {
                        p.is_manual || now.saturating_sub(p.last_seen_ms) <= PEER_TIMEOUT_MS
                    });
                }
            }

            // Abort listener and drop the UDP socket so incoming LAN traffic causes 0 CPU wakeups.
            recv_handle.abort();
            let _ = recv_handle.await;
            drop(socket);
        }
    });
}
