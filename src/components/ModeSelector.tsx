import type { Messages } from "../i18n";
import type { AppMode } from "../types";

interface ModeSelectorProps {
  t: Messages;
  onSelect: (mode: AppMode) => void;
}

export function ModeSelector({ t, onSelect }: ModeSelectorProps) {
  return (
    <div className="mode-picker">
      <div>
        <h1>{t.selectorTitle}</h1>
        <p className="sub">{t.selectorSub}</p>
      </div>
      <div className="mode-cards">
        <button className="mode-card" onClick={() => onSelect("sender")}>
          <h2>{t.selectorSenderTitle}</h2>
          <p>{t.selectorSenderDesc}</p>
        </button>

        <button className="mode-card" onClick={() => onSelect("receiver")}>
          <h2>{t.selectorReceiverTitle}</h2>
          <p>{t.selectorReceiverDesc}</p>
        </button>
      </div>
    </div>
  );
}
