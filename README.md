# InputProxy

English | **[简体中文](./README.zh-CN.md)**

> A cross-platform LAN input method content proxy — turn your phone's voice input method into a wireless keyboard for any microphone-less PC on your local network.

## Download (Pre-built Binaries)

Get the latest pre-built packages from **[Releases](https://github.com/uniking/inputproxy/releases/latest)**:

- **Windows Desktop (x64 portable single-file)**: `InputProxy-windows-x64.exe`
- **Android Mobile (arm64 APK)**: `InputProxy-android-arm64.apk`

> When Windows Firewall prompts on first launch, please allow network access (used for UDP `45678` LAN discovery and TCP `45679` text delivery). Home LANs work out of the box with no passphrase; in shared offices, set the same **Group Passphrase** on both devices to isolate your traffic.

## Background & Pain Points

As mobile voice input methods (such as Doubao / system ASR) get faster and daily AI prompting requires more text, typing on a physical keyboard alone can feel slow. However, in many everyday scenarios you cannot use voice input directly on your PC:

- Remote-controlled PCs or office desktops lack microphones;
- Switching between multiple PCs makes manual pairing or reconnecting tedious;
- You want to dictate on your phone with your favorite voice input method, tap Send, and have the text appear right at the cursor on whichever PC you are currently using.

**InputProxy** is a lightweight, cross-platform input relay designed to solve exactly this.

---

## Core Features

### 1. Single App, Dual Modes
The same cross-platform app lets you switch between two modes on startup (or anytime from the top bar):

- **IME Mode (Receiver / Desktop, Windows first)**
  - Runs in the system tray as a virtual input proxy without hijacking your normal input method.
  - Automatically injects incoming LAN text into the currently focused editable field.
- **Input Mode (Sender / Mobile)**
  - Clean, ready-to-use input UI with the **Send bar positioned above the textarea** so you never have to dismiss the mobile keyboard.
  - Dictate with your mobile voice input method, tap Send, and deliver straight to the target PC.

### 2. Zero-Config LAN Auto-Discovery
- Uses **UDP broadcast + periodic heartbeats** (with per-interface directed subnet broadcast for multi-NIC hosts) to automatically find all receivers on the same LAN.
- No manual IP or port setup required.

### 3. Smart Auto-Routing by Input Focus
When multiple PCs are online on your LAN, you don't need to pick a target every time:

- Each receiver reports:
  - Whether it is **input-ready** (focus is inside an editable control);
  - Active window title / app name;
  - **Last activity timestamp** (most recent keyboard/mouse input or window switch).
- The sender automatically routes text to the **most recently active input-ready PC** and shows the active target at the top (e.g. `Office-PC · Chrome`).
- **Manual lock** and **Force Active** overrides are always available as fallbacks.

---

## Technical Overview

### Stack: Tauri v2 (Rust + React + TypeScript)
- **Cross-platform**: One codebase targeting Windows / macOS / Linux and Android / iOS.
- **Lightweight**: Rust backend handles OS integration and networking with low memory usage and fast startup.
- **Layered & Decoupled**:
  - **Discovery & Transport**: UDP LAN discovery + HTTP text delivery.
  - **Router Policy**: Pure policy separated from I/O, supporting auto-routing and manual overrides.
  - **Platform Engine**: Unified `PlatformEngine` trait (`detect_focus` + `inject_text`), currently implemented on Windows and extensible to macOS / Linux.

### Windows Receiver Design (Background Proxy)
Instead of writing a heavy system-level TSF COM IME, InputProxy runs as a lightweight background proxy with zero driver signing and no conflicts with existing IMEs:

1. **Hybrid Text Injection**
   - **Short text**: Injected via Windows `SendInput` (`KEYEVENTF_UNICODE`) without touching the clipboard.
   - **Long / multiline text**: Backs up clipboard → writes text → sends `Ctrl+V` → restores clipboard, avoiding accidental message submission on Enter in chat/AI apps.
   - **Great support**: Chrome / Edge (AI web apps), VS Code / Cursor / IDEs, WeChat / DingTalk / Feishu, Office, Windows Terminal, etc.
   - **Known limitations**:
     - If the target window runs as **Administrator** (UIPI), InputProxy must also run elevated to inject into it.
     - Some anti-cheat games or custom remote-control windows may block synthetic input.

2. **Multi-Signal Focus Detection**
   - Uses **Windows UI Automation (UIA)** to inspect whether the focused element is editable (`Edit` / `Document` / writable `ValuePattern` / `TextPattern`), supplemented by Win32 Caret detection.
   - Combines **last user input timestamp (LRU)** to disambiguate multiple idle editable PCs.
   - Includes a **Force Active** toggle for special windows that do not expose a UIA tree.

---

## Architecture Overview

```text
+---------------------------------------------------------------+
|                    Tauri v2 Cross-Platform App                |
|  +-------------------------+   +---------------------------+  |
|  |   Input Mode (Sender)   |   |   IME Mode (Receiver)     |  |
|  |  - Voice textarea       |   |  - Tray & focus status    |  |
|  |  - Auto-route banner    |   |  - Received log / toggle  |  |
|  |  - Peer list & lock     |   |  - Injection settings     |  |
|  +------------+------------+   +-------------+-------------+  |
|               |                              |                |
|  +------------v------------------------------v-------------+  |
|  |                 Rust Core (Shared Logic)                |  |
|  |  [LAN Discovery (UDP)]  [Router Policy]  [HTTP API]     |  |
|  +-------------------------------------------+-------------+  |
|                                              |                |
|                                 +------------v-------------+  |
|                                 | Platform Engine (Win32)  |  |
|                                 | - UIA Focus Detector     |  |
|                                 | - SendInput / Clipboard  |  |
|                                 +--------------------------+  |
+---------------------------------------------------------------+
```

---

## Quick Start

### Local Development (Windows Desktop)
```powershell
npm install
npm run tauri dev
```

### Build Windows Package
```powershell
npm run tauri build
```

### Build Android APK (requires `ANDROID_HOME` and `NDK_HOME`)
```powershell
npx tauri android init
npx tauri android build --apk
```

> On first run on Windows, allow `InputProxy` on **Private networks** in the firewall prompt (UDP `45678` for discovery, TCP `45679` for text delivery).

---

## Roadmap & Progress

See [TODO.md](./TODO.md) for the detailed phased task list.

- **Phase 0**: Project scaffolding and protocol design (Tauri v2, discovery & message protocol)
- **Phase 1**: Windows receiver core loop (UIA focus detection + hybrid text injection + system tray)
- **Phase 2**: LAN auto-discovery and multi-PC auto-routing (UDP broadcast/heartbeat + router policy + sender loop)
- **Phase 3**: Mobile packaging and polish (Android APK, one-tap send, reconnect & force-active)
- **Phase 4**: Security & cross-platform expansion (group passphrase supported; macOS/Linux engines planned)

---

## License

Released under the [MIT License](./LICENSE).
