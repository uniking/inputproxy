import type { AppMode } from "../types";

interface ModeSelectorProps {
  onSelect: (mode: AppMode) => void;
}

export function ModeSelector({ onSelect }: ModeSelectorProps) {
  return (
    <div className="mode-picker">
      <div>
        <h1>选择启动模式</h1>
        <p className="sub">后续可随时在顶部切换模式</p>
      </div>
      <div className="mode-cards">
        <button className="mode-card" onClick={() => onSelect("sender")}>
          <h2>输入模式（发送端 · 手机推荐）</h2>
          <p>
            使用手机豆包等语音输入法在此输入文字，点击发送后，自动路由并输入到局域网内当前处于输入状态的电脑上。
          </p>
        </button>

        <button className="mode-card" onClick={() => onSelect("receiver")}>
          <h2>输入法模式（接收端 · Windows 电脑）</h2>
          <p>
            常驻后台监测本机输入框焦点状态并向局域网广播，收到手机发来的内容后自动上屏到当前光标位置。
          </p>
        </button>
      </div>
    </div>
  );
}
