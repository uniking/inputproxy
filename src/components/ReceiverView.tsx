import { useState } from "react";
import { api } from "../api";
import type { AppSnapshot, InjectionStrategy } from "../types";

interface ReceiverViewProps {
  snapshot: AppSnapshot;
  onSnapshotChange: (snap: AppSnapshot) => void;
}

export function ReceiverView({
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
          <span className="section-title">本机输入法代理状态</span>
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
              ? "强制激活中"
              : effectiveReady
                ? "检测到输入焦点"
                : "空闲 / 等待焦点"}
          </span>
        </div>

        <div className="target-info" style={{ marginBottom: 12 }}>
          <span className={`dot ${effectiveReady ? "green" : "gray"}`} />
          <div style={{ minWidth: 0 }}>
            <div className="target-title">
              {focus.active_app || "未检测到前台应用"}
            </div>
            <div className="target-meta">
              {focus.window_title || "切换到任意可输入窗口后将自动广播「可输入」状态"}
            </div>
            <div className="target-meta" style={{ marginTop: 2 }}>
              探测信号：{focus.detector_note} · 监听端口：{snapshot.http_port}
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
          {focus.force_active
            ? "已开启「强制输入状态」（点击取消）"
            : "强制声明为输入状态（适用于特殊远控/自绘窗口）"}
        </button>
      </div>

      <div className="card">
        <div className="section-title">接收端设置</div>

        <div className="setting-row">
          <span style={{ fontSize: 13 }}>设备名称</span>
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
              保存
            </button>
          </div>
        </div>

        <div className="setting-row">
          <span style={{ fontSize: 13 }}>
            分组口令
            {snapshot.passphrase ? " (已隔离)" : " (免密)"}
          </span>
          <div style={{ display: "flex", gap: 6, flex: 1, maxWidth: 280 }}>
            <input
              className="input-text"
              type="password"
              placeholder="留空=家庭免密；公司请设个人口令"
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
              应用
            </button>
            {snapshot.passphrase && (
              <button
                className="btn btn-sm"
                disabled={savingPass}
                onClick={() => handleSavePassphrase("")}
              >
                清空
              </button>
            )}
          </div>
        </div>

        <div className="setting-row">
          <span style={{ fontSize: 13 }}>文本上屏策略</span>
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
            <option value="auto">自动混合（短文本直输 / 长文本粘贴）</option>
            <option value="send_input">仅 SendInput（不触碰剪贴板）</option>
            <option value="clipboard">仅剪贴板粘贴（Ctrl+V + 自动还原）</option>
          </select>
        </div>
      </div>

      <div className="card" style={{ flex: 1, display: "flex", flexDirection: "column" }}>
        <div className="section-header">
          <span className="section-title">
            接收记录 ({snapshot.received_logs.length})
          </span>
          {snapshot.received_logs.length > 0 && (
            <button
              className="btn btn-sm"
              onClick={async () =>
                onSnapshotChange(await api.clearReceivedLogs())
              }
            >
              清空
            </button>
          )}
        </div>

        {snapshot.received_logs.length === 0 ? (
          <div className="target-meta">
            尚未收到任何输入内容。请在同一局域网内的手机端打开 InputProxy「输入模式」并发送文字。
          </div>
        ) : (
          <div className="history-list" style={{ maxHeight: "none", flex: 1 }}>
            {snapshot.received_logs.map((entry) => (
              <div key={entry.id} className="history-item">
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="history-text">{entry.text}</div>
                  <div className="history-meta">
                    来自 {entry.sender_name} ·{" "}
                    {new Date(entry.received_at_ms).toLocaleTimeString()} ·{" "}
                    {entry.ok
                      ? `成功 (${entry.method_used})`
                      : `失败: ${entry.error_message}`}
                  </div>
                </div>
                <button
                  className="btn btn-sm"
                  onClick={() => navigator.clipboard?.writeText(entry.text)}
                >
                  复制
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </>
  );
}
