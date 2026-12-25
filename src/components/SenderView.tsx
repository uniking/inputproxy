import { useRef, useState } from "react";
import { api } from "../api";
import type { Messages } from "../i18n";
import type { AppSnapshot, RouteReason } from "../types";

const PRESS_ENTER_STORAGE_KEY = "input_proxy_press_enter";

interface SentItem {
  id: string;
  text: string;
  targetName: string;
  method: string;
  time: string;
}

interface SenderViewProps {
  t: Messages;
  snapshot: AppSnapshot;
  onSnapshotChange: (snap: AppSnapshot) => void;
}

function reasonLabel(
  reason: RouteReason,
  t: Messages
): { text: string; tone: string } {
  switch (reason) {
    case "locked":
      return { text: t.reasonLocked, tone: "accent" };
    case "force_active":
      return { text: t.reasonForceActive, tone: "amber" };
    case "input_ready_most_recent":
      return { text: t.reasonInputReady, tone: "green" };
    case "fallback_most_recent":
      return { text: t.reasonFallback, tone: "amber" };
    case "no_receiver_online":
      return { text: t.reasonOffline, tone: "" };
  }
}

export function SenderView({ t, snapshot, onSnapshotChange }: SenderViewProps) {
  const [text, setText] = useState("");
  const [pressEnter, setPressEnter] = useState<boolean>(() => {
    return localStorage.getItem(PRESS_ENTER_STORAGE_KEY) === "true";
  });
  const [sending, setSending] = useState(false);
  const [showPeers, setShowPeers] = useState(false);
  const [showHistory, setShowHistory] = useState(false);
  const [manualIp, setManualIp] = useState("");
  const [passDraft, setPassDraft] = useState(snapshot.passphrase);
  const [toast, setToast] = useState<{ msg: string; error?: boolean } | null>(
    null
  );
  const [history, setHistory] = useState<SentItem[]>([]);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const receivers = snapshot.peers.filter((p) => p.mode === "receiver");
  const target = snapshot.route.target;
  const badge = reasonLabel(snapshot.route.reason, t);

  const handleSend = async (overrideText?: string) => {
    const content = overrideText ?? text;
    if (!content.trim() && !pressEnter) return;
    if (!target) {
      setToast({
        msg: t.toastNoReceiver,
        error: true,
      });
      return;
    }

    setSending(true);
    setToast(null);
    try {
      const resp = await api.sendInput(content, pressEnter, null);
      setToast({
        msg: t.toastSent(target.device_name, resp.method_used),
      });
      setHistory((prev) => [
        {
          id: resp.request_id,
          text: content,
          targetName: target.device_name,
          method: resp.method_used,
          time: new Date().toLocaleTimeString(),
        },
        ...prev.slice(0, 19),
      ]);
      if (overrideText === undefined) {
        setText("");
        textareaRef.current?.focus();
      }
    } catch (err) {
      setToast({ msg: String(err), error: true });
    } finally {
      setSending(false);
    }
  };

  const handleToggleLock = async (deviceId: string) => {
    const nextLock = snapshot.locked_target_id === deviceId ? null : deviceId;
    const updated = await api.setLockedTarget(nextLock);
    onSnapshotChange(updated);
  };

  const handleAddManual = async () => {
    const ip = manualIp.trim();
    if (!ip) return;
    try {
      const updated = await api.addManualPeer(ip);
      onSnapshotChange(updated);
      setManualIp("");
      setToast({ msg: t.toastAddedManual(ip) });
    } catch (err) {
      setToast({ msg: String(err), error: true });
    }
  };

  const handleSavePassphrase = async (nextPass?: string) => {
    const clean = (nextPass ?? passDraft).trim();
    localStorage.setItem("input_proxy_passphrase", clean);
    setPassDraft(clean);
    const updated = await api.setPassphrase(clean);
    onSnapshotChange(updated);
    setToast({
      msg: clean ? t.toastPassphraseEnabled : t.toastPassphraseCleared,
    });
  };

  return (
    <>
      <div className="card">
        <div
          className="target-banner"
          onClick={() => setShowPeers((v) => !v)}
          role="button"
          tabIndex={0}
        >
          <div className="target-info">
            <span
              className={`dot ${
                !target
                  ? "gray"
                  : target.input_ready
                    ? "green"
                    : "amber"
              }`}
            />
            <div style={{ minWidth: 0 }}>
              <div className="target-title">
                {target ? target.device_name : t.waitingForPc}
              </div>
              <div className="target-meta">
                {target
                  ? `${target.active_app || target.os} · ${target.ip}:${target.http_port}`
                  : t.waitingForPcHint}
              </div>
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
            {snapshot.passphrase && (
              <span className="badge accent">{t.passphraseIsolated}</span>
            )}
            <span className={`badge ${badge.tone}`}>{badge.text}</span>
            <span className="badge">
              {showPeers ? t.collapse : t.devicesCount(receivers.length)}
            </span>
          </div>
        </div>

        {showPeers && (
          <div className="peer-list">
            {receivers.length === 0 ? (
              <div className="target-meta">{t.noAutoDiscoveredPeers}</div>
            ) : (
              receivers.map((peer) => {
                const isLocked = snapshot.locked_target_id === peer.device_id;
                const isSelected = target?.device_id === peer.device_id;
                return (
                  <div
                    key={peer.device_id}
                    className={`peer-row ${isSelected ? "selected" : ""}`}
                  >
                    <div className="target-info">
                      <span
                        className={`dot ${peer.input_ready ? "green" : "amber"}`}
                      />
                      <div style={{ minWidth: 0 }}>
                        <div className="target-title">
                          {peer.device_name}
                          {peer.active_app ? ` · ${peer.active_app}` : ""}
                        </div>
                        <div className="target-meta">
                          {peer.ip}:{peer.http_port} ·{" "}
                          {peer.force_active
                            ? t.statusForceActive
                            : peer.input_ready
                              ? t.statusInputReady
                              : t.statusIdle}
                        </div>
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        className={`btn btn-sm ${isLocked ? "btn-active" : ""}`}
                        onClick={() => handleToggleLock(peer.device_id)}
                      >
                        {isLocked ? t.unlock : t.lock}
                      </button>
                      {peer.is_manual && (
                        <button
                          className="btn btn-sm"
                          onClick={async () =>
                            onSnapshotChange(
                              await api.removeManualPeer(peer.device_id)
                            )
                          }
                        >
                          {t.delete}
                        </button>
                      )}
                    </div>
                  </div>
                );
              })
            )}

            <div className="manual-add">
              <input
                className="input-text"
                placeholder={t.manualIpPlaceholder}
                value={manualIp}
                onChange={(e) => setManualIp(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleAddManual();
                }}
              />
              <button className="btn btn-sm" onClick={handleAddManual}>
                {t.add}
              </button>
            </div>

            <div className="manual-add" style={{ marginTop: 6 }}>
              <input
                className="input-text"
                type="password"
                placeholder={t.passphrasePlaceholderSender}
                value={passDraft}
                onChange={(e) => setPassDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleSavePassphrase();
                }}
              />
              <button
                className="btn btn-sm"
                onClick={() => handleSavePassphrase()}
              >
                {t.apply}
              </button>
              {snapshot.passphrase && (
                <button
                  className="btn btn-sm"
                  onClick={() => handleSavePassphrase("")}
                >
                  {t.clear}
                </button>
              )}
            </div>
          </div>
        )}
      </div>

      <div className="card composer-card">
        <div className="composer-actions">
          <label className="checkbox-label">
            <input
              type="checkbox"
              checked={pressEnter}
              onChange={(e) => {
                const checked = e.target.checked;
                setPressEnter(checked);
                localStorage.setItem(PRESS_ENTER_STORAGE_KEY, String(checked));
              }}
            />
            {t.pressEnterAfter}
          </label>
          <div style={{ display: "flex", gap: 8 }}>
            <button
              className="btn"
              onPointerDown={(e) => e.preventDefault()}
              onClick={() => {
                setText("");
                textareaRef.current?.focus();
              }}
              disabled={!text}
            >
              {t.clear}
            </button>
            <button
              className="btn btn-primary"
              onPointerDown={(e) => e.preventDefault()}
              disabled={sending || !target || (!text.trim() && !pressEnter)}
              onClick={() => handleSend()}
            >
              {sending ? t.sending : t.send}
            </button>
          </div>
        </div>

        {toast && (
          <div className={`status-toast ${toast.error ? "error" : ""}`}>
            {toast.msg}
          </div>
        )}

        <textarea
          ref={textareaRef}
          className="composer-textarea"
          placeholder={t.composerPlaceholder}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
              e.preventDefault();
              handleSend();
            }
          }}
        />
      </div>

      {history.length > 0 && (
        <div className={`card history-card ${showHistory ? "" : "collapsed"}`}>
          <div
            className="section-header history-header"
            onClick={() => setShowHistory((v) => !v)}
            role="button"
            tabIndex={0}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                setShowHistory((v) => !v);
              }
            }}
          >
            <span className="section-title">{t.recentSent(history.length)}</span>
            <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
              {showHistory && (
                <button
                  className="btn btn-sm"
                  onClick={(e) => {
                    e.stopPropagation();
                    setHistory([]);
                    setShowHistory(false);
                  }}
                >
                  {t.clearHistory}
                </button>
              )}
              <span className="badge">{showHistory ? t.collapse : t.expand}</span>
            </div>
          </div>
          {showHistory && (
            <div className="history-list">
              {history.map((item) => (
                <div key={item.id} className="history-item">
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div className="history-text">{item.text}</div>
                    <div className="history-meta">
                      {item.time} → {item.targetName} ({item.method})
                    </div>
                  </div>
                  <button
                    className="btn btn-sm"
                    onClick={() => handleSend(item.text)}
                    disabled={sending || !target}
                  >
                    {t.resend}
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </>
  );
}
