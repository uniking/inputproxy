use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PROTOCOL_VERSION: u8 = 1;
pub const DISCOVERY_PORT: u16 = 45678;
pub const DEFAULT_HTTP_PORT: u16 = 45679;
pub const BROADCAST_INTERVAL_MS: u64 = 1200;
pub const PEER_TIMEOUT_MS: u64 = 10000;

pub fn default_discovery_port() -> u16 {
    DISCOVERY_PORT
}

pub fn effective_discovery_port(port: u16) -> u16 {
    if port == 0 {
        DISCOVERY_PORT
    } else {
        port
    }
}

/// Computes a deterministic group hash for LAN isolation.
/// Empty passphrase returns "" (open home LAN mode).
pub fn compute_group_hash(passphrase: &str) -> String {
    let trimmed = passphrase.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut hasher = Sha256::new();
    hasher.update(b"input-proxy-group-v1:");
    hasher.update(trimmed.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppMode {
    Sender,
    Receiver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InjectionStrategy {
    #[default]
    Auto,
    SendInput,
    Clipboard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryPacket {
    pub protocol_version: u8,
    pub device_id: String,
    pub device_name: String,
    pub os: String,
    pub mode: AppMode,
    pub http_port: u16,
    #[serde(default)]
    pub discovery_port: u16,
    #[serde(default)]
    pub group_hash: String,
    pub input_ready: bool,
    pub force_active: bool,
    pub active_app: String,
    pub window_title: String,
    pub last_active_ms: u64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerDevice {
    pub device_id: String,
    pub device_name: String,
    pub os: String,
    pub ip: String,
    pub http_port: u16,
    #[serde(default = "default_discovery_port")]
    pub discovery_port: u16,
    pub mode: AppMode,
    pub input_ready: bool,
    pub force_active: bool,
    pub active_app: String,
    pub window_title: String,
    pub last_active_ms: u64,
    pub last_seen_ms: u64,
    pub is_manual: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteReason {
    Locked,
    ForceActive,
    InputReadyMostRecent,
    FallbackMostRecent,
    NoReceiverOnline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteDecision {
    pub target: Option<PeerDevice>,
    pub reason: RouteReason,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputRequest {
    pub request_id: String,
    pub sender_id: String,
    pub sender_name: String,
    #[serde(default)]
    pub group_hash: String,
    pub text: String,
    #[serde(default)]
    pub press_enter: bool,
    #[serde(default)]
    pub strategy_override: Option<InjectionStrategy>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputResponse {
    pub ok: bool,
    pub request_id: String,
    pub method_used: String,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalFocusSnapshot {
    pub input_ready: bool,
    pub force_active: bool,
    pub active_app: String,
    pub window_title: String,
    pub last_active_ms: u64,
    pub detector_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivedLogEntry {
    pub id: String,
    pub sender_name: String,
    pub text: String,
    pub press_enter: bool,
    pub method_used: String,
    pub ok: bool,
    pub error_message: Option<String>,
    pub received_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub device_id: String,
    pub device_name: String,
    pub os: String,
    pub mode: AppMode,
    pub http_port: u16,
    pub passphrase: String,
    pub injection_strategy: InjectionStrategy,
    pub locked_target_id: Option<String>,
    pub local_focus: LocalFocusSnapshot,
    pub peers: Vec<PeerDevice>,
    pub route: RouteDecision,
    pub received_logs: Vec<ReceivedLogEntry>,
}
