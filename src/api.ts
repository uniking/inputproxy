import { invoke } from "@tauri-apps/api/core";
import type {
  AppMode,
  AppSnapshot,
  InjectionStrategy,
  InputResponse,
} from "./types";

export const api = {
  getSnapshot: () => invoke<AppSnapshot>("get_snapshot"),

  setMode: (mode: AppMode) => invoke<AppSnapshot>("set_mode", { mode }),

  setDeviceName: (name: string) =>
    invoke<AppSnapshot>("set_device_name", { name }),

  setPassphrase: (passphrase: string) =>
    invoke<AppSnapshot>("set_passphrase", { passphrase }),

  setInjectionStrategy: (strategy: InjectionStrategy) =>
    invoke<AppSnapshot>("set_injection_strategy", { strategy }),

  setForceActive: (active: boolean) =>
    invoke<AppSnapshot>("set_force_active", { active }),

  setLockedTarget: (deviceId: string | null) =>
    invoke<AppSnapshot>("set_locked_target", { deviceId }),

  addManualPeer: (ip: string, port?: number) =>
    invoke<AppSnapshot>("add_manual_peer", { ip, port: port ?? null }),

  removeManualPeer: (deviceId: string) =>
    invoke<AppSnapshot>("remove_manual_peer", { deviceId }),

  sendInput: (
    text: string,
    pressEnter: boolean,
    targetDeviceId: string | null = null
  ) =>
    invoke<InputResponse>("send_input", {
      text,
      pressEnter,
      targetDeviceId,
    }),

  clearReceivedLogs: () => invoke<AppSnapshot>("clear_received_logs"),
};
