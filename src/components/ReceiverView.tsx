import { useState } from "react";
import { api } from "../api";
import type { Messages } from "../i18n";
import type { AppSnapshot, InjectionStrategy } from "../types";

interface ReceiverViewProps {
  t: Messages;
  snapshot: AppSnapshot;
  onSnapshotChange: (snap: AppSnapshot) => void;
}

export function ReceiverView({
  t,
  snapshot,
  onSnapshotChange,
}: ReceiverViewProps) {
  const [nameDraft, setNameDraft] = useState(snapshot.device_name);
  const [savingName, setSavingName] = useState(false);
  const [passDraft, setPassDraft] = useState(snapshot.passphrase);
  const [savingPass, setSavingPass] = useState(false);

  const focus = snapshot.local_focus;
  const effectiveReady = focus.input_ready || focus.force_active;

  const handleSaveName = async () => {
    if (!nameDraft.trim() || nameDraft.trim() === snapshot.device_name) return;
    setSavingName(true);
    try {
      const updated = await api.setDeviceName(nameDraft.trim());
      onSnapshotChange(updated);
    } finally {
      setSavingName(false);
    }
  };

  const handleSavePassphrase = async (nextPass?: string) => {
    const clean = (nextPass ?? passDraft).trim();
    setSavingPass(true);
    try {
      localStorage.setItem("input_proxy_passphrase", clean);
      setPassDraft(clean);
      const updated = await api.setPassphrase(clean);
      onSnapshotChange(updated);
    } finally {
      setSavingPass(false);
    }
  };

  return (
    <>
      <div className="card">
        <div className="section-header">
          <span className="section-title">{t.receiverStatusTitle}</span>
          <span
            className={`badge ${
              focus.force_active
                ? "amber"
                : effectiveReady
                  ? "green"
                  : ""
            }`}
          >
            {focus.force_active
              ? t.receiverForceActiveBadge
              : effectiveReady
                ? t.receiverFocusBadge
                : t.receiverIdleBadge}
          </span>
        </div>

        <div className="target-info" style={{ marginBottom: 12 }}>
          <span className={`dot ${effectiveReady ? "green" : "gray"}`} />
          <div style={{ minWidth: 0 }}>
            <div className="target-title">
              {focus.active_app || t.noForegroundApp}
            </div>
            <div className="target-meta">
              {focus.window_title || t.noWindowTitle}
            </div>
            <div className="target-meta" style={{ marginTop: 2 }}>
              {t.detectorInfo(focus.detector_note, snapshot.http_port)}
            </div>
          </div>
        </div>

        <button
          className={`btn ${focus.force_active ? "btn-active" : ""}`}
          style={{ width: "100%" }}
          onClick={async () =>
            onSnapshotChange(await api.setForceActive(!focus.force_active))
          }
        >
          {focus.force_active ? t.forceActiveOn : t.forceActiveOff}
        </button>
      </div>

      <div className="card">
        <div className="section-title">{t.receiverSettingsTitle}</div>

        <div className="setting-row">
          <span style={{ fontSize: 13 }}>{t.deviceName}</span>
          <div style={{ display: "flex", gap: 6, flex: 1, maxWidth: 280 }}>
            <input
              className="input-text"
              value={nameDraft}
              onChange={(e) => setNameDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleSaveName();
              }}
            />
            <button
              className="btn btn-sm"
              disabled={savingName || nameDraft.trim() === snapshot.device_name}
              onClick={handleSaveName}
            >
              {t.save}
            </button>
          </div>
        </div>

        <div className="setting-row">
          <span style={{ fontSize: 13 }}>
            {t.groupPassphrase}
            {snapshot.passphrase
              ? t.passphraseIsolatedSuffix
              : t.passphraseOpenSuffix}
          </span>
          <div style={{ display: "flex", gap: 6, flex: 1, maxWidth: 280 }}>
            <input
              className="input-text"
              type="password"
              placeholder={t.passphrasePlaceholderReceiver}
              value={passDraft}
              onChange={(e) => setPassDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleSavePassphrase();
              }}
            />
            <button
              className="btn btn-sm"
              disabled={savingPass || passDraft.trim() === snapshot.passphrase}
              onClick={() => handleSavePassphrase()}
            >
              {t.apply}
            </button>
            {snapshot.passphrase && (
              <button
                className="btn btn-sm"
                disabled={savingPass}
                onClick={() => handleSavePassphrase("")}
              >
                {t.clear}
              </button>
            )}
          </div>
        </div>

        <div className="setting-row">
          <span style={{ fontSize: 13 }}>{t.injectionStrategy}</span>
          <select
            className="select-input"
            value={snapshot.injection_strategy}
            onChange={async (e) =>
              onSnapshotChange(
                await api.setInjectionStrategy(
                  e.target.value as InjectionStrategy
                )
              )
            }
          >
            <option value="auto">{t.strategyAuto}</option>
            <option value="send_input">{t.strategySendInput}</option>
            <option value="clipboard">{t.strategyClipboard}</option>
          </select>
        </div>
      </div>

      <div className="card" style={{ flex: 1, display: "flex", flexDirection: "column" }}>
        <div className="section-header">
          <span className="section-title">
            {t.receivedLogsTitle(snapshot.received_logs.length)}
          </span>
          {snapshot.received_logs.length > 0 && (
            <button
              className="btn btn-sm"
              onClick={async () =>
                onSnapshotChange(await api.clearReceivedLogs())
              }
            >
              {t.clear}
            </button>
          )}
        </div>

        {snapshot.received_logs.length === 0 ? (
          <div className="target-meta">{t.noReceivedLogs}</div>
        ) : (
          <div className="history-list" style={{ maxHeight: "none", flex: 1 }}>
            {snapshot.received_logs.map((entry) => (
              <div key={entry.id} className="history-item">
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="history-text">{entry.text}</div>
                  <div className="history-meta">
                    {t.fromSender(entry.sender_name)} ·{" "}
                    {new Date(entry.received_at_ms).toLocaleTimeString()} ·{" "}
                    {entry.ok
                      ? t.statusOk(entry.method_used)
                      : t.statusFailed(entry.error_message ?? "")}
                  </div>
                </div>
                <button
                  className="btn btn-sm"
                  onClick={() => navigator.clipboard?.writeText(entry.text)}
                >
                  {t.copy}
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </>
  );
}
