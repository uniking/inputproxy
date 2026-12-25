import { useEffect, useState } from "react";
import { api } from "./api";
import { ModeSelector } from "./components/ModeSelector";
import { ReceiverView } from "./components/ReceiverView";
import { SenderView } from "./components/SenderView";
import { detectLocale, getMessages } from "./i18n";
import type { AppMode, AppSnapshot } from "./types";

const MODE_STORAGE_KEY = "input_proxy_mode";
const PASSPHRASE_STORAGE_KEY = "input_proxy_passphrase";

export function App() {
  const [locale] = useState(() => detectLocale());
  const t = getMessages(locale);
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);
  const [modeChosen, setModeChosen] = useState<boolean>(() => {
    return localStorage.getItem(MODE_STORAGE_KEY) !== null;
  });

  useEffect(() => {
    let active = true;
    let pollTimer: number | null = null;

    const fetchSnapshot = () => {
      api
        .getSnapshot()
        .then((snap) => {
          if (active) setSnapshot(snap);
        })
        .catch(() => {});
    };

    const startPolling = () => {
      if (pollTimer !== null) return;
      pollTimer = window.setInterval(fetchSnapshot, 800);
    };

    const stopPolling = () => {
      if (pollTimer !== null) {
        window.clearInterval(pollTimer);
        pollTimer = null;
      }
    };

    const applyVisibility = (hidden: boolean) => {
      if (hidden) {
        stopPolling();
        api.setBackgroundSuspended(true).catch(() => {});
      } else {
        api.setBackgroundSuspended(false).catch(() => {});
        fetchSnapshot();
        startPolling();
      }
    };

    const isOhos = Boolean(
      (window as Window & { __INPUT_PROXY_OHOS__?: unknown }).__INPUT_PROXY_OHOS__
    );
    const winWithNative = window as Window & {
      __INPUT_PROXY_NATIVE_VISIBILITY__?: (hidden: boolean) => void;
    };
    winWithNative.__INPUT_PROXY_NATIVE_VISIBILITY__ = (hidden: boolean) => {
      applyVisibility(hidden);
    };

    const handleVisibilityChange = () => {
      if (!isOhos) {
        applyVisibility(document.hidden);
      }
    };

    const handlePageHide = () => {
      if (!isOhos) {
        applyVisibility(true);
      }
    };

    const handlePageShow = () => {
      if (!isOhos && !document.hidden) {
        applyVisibility(false);
      }
    };

    const init = async () => {
      const savedPass = localStorage.getItem(PASSPHRASE_STORAGE_KEY);
      if (savedPass && savedPass.trim()) {
        await api.setPassphrase(savedPass.trim());
      }
      const savedMode = localStorage.getItem(MODE_STORAGE_KEY) as AppMode | null;
      const snap = savedMode
        ? await api.setMode(savedMode)
        : await api.getSnapshot();
      if (active) setSnapshot(snap);
      applyVisibility(isOhos ? false : document.hidden);
    };

    init().catch(console.error);

    document.addEventListener("visibilitychange", handleVisibilityChange);
    window.addEventListener("pagehide", handlePageHide);
    window.addEventListener("pageshow", handlePageShow);

    return () => {
      active = false;
      stopPolling();
      delete winWithNative.__INPUT_PROXY_NATIVE_VISIBILITY__;
      document.removeEventListener("visibilitychange", handleVisibilityChange);
      window.removeEventListener("pagehide", handlePageHide);
      window.removeEventListener("pageshow", handlePageShow);
    };
  }, []);

  const handleSelectMode = async (mode: AppMode) => {
    localStorage.setItem(MODE_STORAGE_KEY, mode);
    setModeChosen(true);
    const updated = await api.setMode(mode);
    setSnapshot(updated);
  };

  if (!snapshot) {
    return (
      <div className="app-shell" style={{ justifyContent: "center", alignItems: "center" }}>
        <div className="target-meta">{t.appStarting}</div>
      </div>
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <img
            src="./icon.png"
            alt="InputProxy"
            style={{ width: 22, height: 22, borderRadius: 6 }}
          />
          <span>InputProxy</span>
        </div>

        {modeChosen && (
          <div className="mode-switch">
            <button
              className={snapshot.mode === "sender" ? "active" : ""}
              onClick={() => handleSelectMode("sender")}
            >
              {t.modeSender}
            </button>
            <button
              className={snapshot.mode === "receiver" ? "active" : ""}
              onClick={() => handleSelectMode("receiver")}
            >
              {t.modeReceiver}
            </button>
          </div>
        )}
      </header>

      {!modeChosen ? (
        <ModeSelector t={t} onSelect={handleSelectMode} />
      ) : snapshot.mode === "sender" ? (
        <SenderView t={t} snapshot={snapshot} onSnapshotChange={setSnapshot} />
      ) : (
        <ReceiverView t={t} snapshot={snapshot} onSnapshotChange={setSnapshot} />
      )}
    </div>
  );
}

export default App;
