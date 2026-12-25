export type Locale = "en" | "zh";

export function detectLocale(): Locale {
  const candidates =
    typeof navigator !== "undefined"
      ? navigator.languages && navigator.languages.length > 0
        ? navigator.languages
        : [navigator.language]
      : [];

  for (const lang of candidates) {
    if (!lang) continue;
    const lower = lang.toLowerCase();
    if (lower.startsWith("zh")) return "zh";
    if (lower.startsWith("en")) return "en";
  }

  return "en";
}

export const translations = {
  en: {
    appStarting: "Starting InputProxy...",
    modeSender: "Input Mode",
    modeReceiver: "IME Mode",

    selectorTitle: "Choose Startup Mode",
    selectorSub: "You can switch modes anytime from the top bar",
    selectorSenderTitle: "Input Mode (Sender · Recommended for Phone)",
    selectorSenderDesc:
      "Use your mobile voice input method (e.g., Doubao / system ASR) to type here, then tap Send to automatically route and type into the active computer on your LAN.",
    selectorReceiverTitle: "IME Mode (Receiver · Windows PC)",
    selectorReceiverDesc:
      "Runs in the background to monitor input focus state and broadcast it on your LAN. Incoming text from your phone is automatically injected at the cursor.",

    reasonLocked: "Locked",
    reasonForceActive: "Force Active",
    reasonInputReady: "Auto · Typing",
    reasonFallback: "Auto · Recent",
    reasonOffline: "No PC Online",

    toastNoReceiver: "No PC running IME Mode found on the LAN",
    toastSent: (name: string, method: string) =>
      `Sent to ${name} (${method})`,
    toastAddedManual: (ip: string) => `Added manual device ${ip}`,
    toastPassphraseEnabled:
      "Group passphrase enabled; only matching PCs will be discovered",
    toastPassphraseCleared:
      "Passphrase cleared; restored open LAN discovery",

    waitingForPc: "Waiting for LAN PC...",
    waitingForPcHint:
      "Start InputProxy on the target PC and choose IME Mode",
    passphraseIsolated: "Passphrase",
    collapse: "Hide",
    devicesCount: (count: number) => `Devices(${count})`,
    noAutoDiscoveredPeers:
      "No receiver PCs discovered automatically. Enter a LAN IP below to add manually.",
    statusForceActive: "Force Active",
    statusInputReady: "Ready",
    statusIdle: "Idle",
    unlock: "Unlock",
    lock: "Lock",
    delete: "Delete",
    manualIpPlaceholder:
      "Enter PC IP manually if broadcast is blocked (e.g. 192.168.1.10)",
    add: "Add",
    passphrasePlaceholderSender:
      "Group passphrase (empty = open LAN; set one in shared offices)",
    apply: "Apply",
    clear: "Clear",
    pressEnterAfter: "Press Enter after typing",
    sending: "Sending...",
    send: "Send",
    composerPlaceholder:
      "Use voice input here—no need to close the keyboard, tap Send above to type on the target PC...",
    recentSent: (count: number) => `Recent Sent (${count})`,
    clearHistory: "Clear History",
    expand: "Expand",
    resend: "Resend",

    receiverStatusTitle: "Local Input Proxy Status",
    receiverForceActiveBadge: "Force Active",
    receiverFocusBadge: "Input Focus Detected",
    receiverIdleBadge: "Idle / Waiting for Focus",
    noForegroundApp: "No foreground app detected",
    noWindowTitle:
      "Switch to any editable window to automatically broadcast ready status",
    detectorInfo: (note: string, port: number) =>
      `Signal: ${note} · Port: ${port}`,
    forceActiveOn: "Force Active is ON (click to disable)",
    forceActiveOff: "Force Active (for special remote/custom windows)",
    receiverSettingsTitle: "Receiver Settings",
    deviceName: "Device Name",
    save: "Save",
    groupPassphrase: "Group Passphrase",
    passphraseIsolatedSuffix: " (Isolated)",
    passphraseOpenSuffix: " (Open)",
    passphrasePlaceholderReceiver:
      "Empty = open LAN; set one in shared offices",
    injectionStrategy: "Text Injection Strategy",
    strategyAuto: "Auto Hybrid (SendInput short / Clipboard long)",
    strategySendInput: "SendInput Only (does not touch clipboard)",
    strategyClipboard: "Clipboard Paste Only (Ctrl+V + auto restore)",
    receivedLogsTitle: (count: number) => `Received Log (${count})`,
    noReceivedLogs:
      "No text received yet. Open InputProxy in Input Mode on your phone on the same LAN and send text.",
    fromSender: (sender: string) => `From ${sender}`,
    statusOk: (method: string) => `OK (${method})`,
    statusFailed: (err: string) => `Failed: ${err}`,
    copy: "Copy",
  },
  zh: {
    appStarting: "正在启动 InputProxy...",
    modeSender: "输入模式",
    modeReceiver: "输入法模式",

    selectorTitle: "选择启动模式",
    selectorSub: "后续可随时在顶部切换模式",
    selectorSenderTitle: "输入模式（发送端 · 手机推荐）",
    selectorSenderDesc:
      "使用手机豆包等语音输入法在此输入文字，点击发送后，自动路由并输入到局域网内当前处于输入状态的电脑上。",
    selectorReceiverTitle: "输入法模式（接收端 · Windows 电脑）",
    selectorReceiverDesc:
      "常驻后台监测本机输入框焦点状态并向局域网广播，收到手机发来的内容后自动上屏到当前光标位置。",

    reasonLocked: "已手动锁定",
    reasonForceActive: "强制激活",
    reasonInputReady: "自动 · 输入中",
    reasonFallback: "自动 · 最近活跃",
    reasonOffline: "无在线电脑",

    toastNoReceiver: "局域网内暂未发现运行「输入法模式」的电脑",
    toastSent: (name: string, method: string) =>
      `已发送至 ${name}（${method}）`,
    toastAddedManual: (ip: string) => `已添加手动设备 ${ip}`,
    toastPassphraseEnabled: "已启用分组口令，仅发现同口令电脑",
    toastPassphraseCleared: "已清空口令，恢复家庭局域网免密互通",

    waitingForPc: "等待发现局域网电脑...",
    waitingForPcHint: "请在目标电脑上启动 InputProxy 并选择「输入法模式」",
    passphraseIsolated: "口令隔离",
    collapse: "收起",
    devicesCount: (count: number) => `设备(${count})`,
    noAutoDiscoveredPeers:
      "暂未自动发现接收端电脑，可在下方手动输入局域网 IP。",
    statusForceActive: "强制激活",
    statusInputReady: "可输入",
    statusIdle: "空闲",
    unlock: "取消锁定",
    lock: "锁定",
    delete: "删除",
    manualIpPlaceholder: "广播受限时手动输入电脑 IP（如 192.168.1.10）",
    add: "添加",
    passphrasePlaceholderSender:
      "分组口令（留空=家庭免密；公司多人请设个人口令）",
    apply: "应用",
    clear: "清空",
    pressEnterAfter: "输入后回车",
    sending: "发送中...",
    send: "发送",
    composerPlaceholder:
      "在此使用豆包等语音输入法输入内容，无需收起输入法，直接点上方「发送」即可上屏到目标电脑...",
    recentSent: (count: number) => `最近发送 (${count})`,
    clearHistory: "清空记录",
    expand: "展开",
    resend: "重发",

    receiverStatusTitle: "本机输入法代理状态",
    receiverForceActiveBadge: "强制激活中",
    receiverFocusBadge: "检测到输入焦点",
    receiverIdleBadge: "空闲 / 等待焦点",
    noForegroundApp: "未检测到前台应用",
    noWindowTitle: "切换到任意可输入窗口后将自动广播「可输入」状态",
    detectorInfo: (note: string, port: number) =>
      `探测信号：${note} · 监听端口：${port}`,
    forceActiveOn: "已开启「强制输入状态」（点击取消）",
    forceActiveOff: "强制声明为输入状态（适用于特殊远控/自绘窗口）",
    receiverSettingsTitle: "接收端设置",
    deviceName: "设备名称",
    save: "保存",
    groupPassphrase: "分组口令",
    passphraseIsolatedSuffix: " (已隔离)",
    passphraseOpenSuffix: " (免密)",
    passphrasePlaceholderReceiver: "留空=家庭免密；公司请设个人口令",
    injectionStrategy: "文本上屏策略",
    strategyAuto: "自动混合（短文本直输 / 长文本粘贴）",
    strategySendInput: "仅 SendInput（不触碰剪贴板）",
    strategyClipboard: "仅剪贴板粘贴（Ctrl+V + 自动还原）",
    receivedLogsTitle: (count: number) =>
      `接收记录 (${count})`,
    noReceivedLogs:
      "尚未收到任何输入内容。请在同一局域网内的手机端打开 InputProxy「输入模式」并发送文字。",
    fromSender: (sender: string) => `来自 ${sender}`,
    statusOk: (method: string) => `成功 (${method})`,
    statusFailed: (err: string) => `失败: ${err}`,
    copy: "复制",
  },
} as const;

export type Messages = (typeof translations)[Locale];

export function getMessages(locale: Locale): Messages {
  return translations[locale];
}
