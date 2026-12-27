export type AppMode = "sender" | "receiver";

export type InjectionStrategy = "auto" | "send_input" | "clipboard";

export type RouteReason =
  | "locked"
  | "force_active"
  | "input_ready_most_recent"
  | "fallback_most_recent"
  | "no_receiver_online";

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

export interface InputResponse {
  ok: boolean;
  request_id: string;
  method_used: string;
  error_code: string | null;
  error_message: string | null;
}
