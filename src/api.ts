import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import type {
  AppMode,
  AppSnapshot,
  InjectionStrategy,
  InputResponse,
} from "./types";

interface OhosBridge {
  invoke(callId: string, cmd: string, argsJson: string): void;
}

interface PendingCall {
  resolve: (value: unknown) => void;
  reject: (reason?: unknown) => void;
}

declare global {
  interface Window {
    __INPUT_PROXY_OHOS__?: OhosBridge;
    __INPUT_PROXY_OHOS_RESOLVE__?: (
      callId: string,
      ok: boolean,
      payloadJson: string
    ) => void;
  }
}

const ohosPending = new Map<string, PendingCall>();
let ohosCallSeq = 0;

if (typeof window !== "undefined") {
  window.__INPUT_PROXY_OHOS_RESOLVE__ = (
    callId: string,
    ok: boolean,
    payloadJson: string
  ) => {
    const entry = ohosPending.get(callId);
    if (!entry) return;
    ohosPending.delete(callId);
    try {
      const parsed = JSON.parse(payloadJson);
      if (ok) {
        entry.resolve(parsed);
      } else {
        entry.reject(typeof parsed === "string" ? parsed : String(parsed));
      }
    } catch {
      if (ok) {
        entry.resolve(payloadJson);
      } else {
        entry.reject(payloadJson);
      }
    }
  };
}

function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const bridge =
    typeof window !== "undefined" ? window.__INPUT_PROXY_OHOS__ : undefined;
  if (bridge && typeof bridge.invoke === "function") {
    return new Promise<T>((resolve, reject) => {
      const callId = `c_${++ohosCallSeq}`;
      ohosPending.set(callId, {
        resolve: resolve as (v: unknown) => void,
        reject,
      });
      try {
        bridge.invoke(callId, cmd, JSON.stringify(args ?? {}));
      } catch (err) {
        ohosPending.delete(callId);
        reject(err instanceof Error ? err.message : String(err));
      }
    });
  }
  return tauriInvoke<T>(cmd, args);
}

export const api = {
  getSnapshot: () => invoke<AppSnapshot>("get_snapshot"),

  setBackgroundSuspended: (suspended: boolean) =>
    invoke<void>("set_background_suspended", { suspended }),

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
