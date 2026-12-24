import { useEffect, useState } from "react";
import { api } from "./api";
import { ModeSelector } from "./components/ModeSelector";
import { ReceiverView } from "./components/ReceiverView";
import { SenderView } from "./components/SenderView";
import type { AppMode, AppSnapshot } from "./types";

const MODE_STORAGE_KEY = "input_proxy_mode";
const PASSPHRASE_STORAGE_KEY = "input_proxy_passphrase";

export function App() {
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);
  const [modeChosen, setModeChosen] = useState<boolean>(() => {
    return localStorage.getItem(MODE_STORAGE_KEY) !== null;
  });

  useEffect(() => {
    let active = true;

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
    };

    init().catch(console.error);

    const timer = window.setInterval(() => {
      api
        .getSnapshot()
        .then((snap) => {
          if (active) setSnapshot(snap);
        })
        .catch(() => {});
    }, 800);

    return () => {
      active = false;
      window.clearInterval(timer);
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
        <div className="target-meta">正在启动 InputProxy...</div>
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
              输入模式
            </button>
            <button
              className={snapshot.mode === "receiver" ? "active" : ""}
              onClick={() => handleSelectMode("receiver")}
            >
              输入法模式
            </button>
          </div>
        )}
      </header>

      {!modeChosen ? (
        <ModeSelector onSelect={handleSelectMode} />
      ) : snapshot.mode === "sender" ? (
        <SenderView snapshot={snapshot} onSnapshotChange={setSnapshot} />
      ) : (
        <ReceiverView snapshot={snapshot} onSnapshotChange={setSnapshot} />
      )}
    </div>
  );
}

export default App;
