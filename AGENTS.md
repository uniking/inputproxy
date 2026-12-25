# AGENTS.md — AI Coding Agent Guide for InputProxy

This file provides context, architecture boundaries, engineering conventions, and contribution targets for AI coding agents working on **InputProxy**.

---

## 1. Project Overview & Pain Points Solved

**InputProxy** is a cross-platform LAN input method content proxy built with **Tauri v2 (Rust + React + TypeScript)**.

### Typical Use Cases & Pain Points
- **No microphone on target PCs**: Modern mobile voice input methods (such as Doubao / system ASR) are far faster than typing—especially for long AI prompts—but remote-controlled PCs, office desktops, and lab machines often lack microphones.
- **Multi-PC switching friction**: Users frequently work across multiple computers on the same LAN. Existing remote-input or clipboard tools require manually selecting a target every time.
- **Shared office LAN interference**: In an office where multiple colleagues use InputProxy on the same subnet, devices must not accidentally send text to a colleague's PC.

### How InputProxy Solves This
1. **Single app, dual modes**:
   - **Input Mode (`sender`, phone)**: Voice-input friendly text box with the **Send bar positioned above the textarea** so users can tap Send without dismissing the mobile keyboard.
   - **IME Mode (`receiver`, desktop)**: Runs in the background/tray, detects whether the foreground window has an active editable input focus, broadcasts status on the LAN, and injects incoming text at the cursor.
2. **Zero-config LAN discovery + smart auto-routing**:
   - Per-interface directed UDP subnet broadcast (`45678`) + instant unicast reply + unicast status updates to known peers (handles multi-NIC Windows hosts with WSL/Hyper-V/VPNs and bypasses Android Wi-Fi broadcast filters).
   - Pure routing policy automatically sends text to the computer currently in an editable input state (disambiguated by most recent user activity), with manual lock and force-active overrides.
3. **Optional group passphrase isolation**:
   - Empty by default (plug-and-play on a home LAN).
   - Setting a personal passphrase isolates discovery and HTTP delivery using a SHA-256 `group_hash` (plaintext is never sent over the network).

---

## 2. Repository & Module Map

```text
├── README.md                        # User-facing overview & quickstart
├── TODO.md                          # Phased roadmap & task status
├── LICENSE                          # MIT License
├── src/                             # Frontend (React 19 + TypeScript + Vite)
│   ├── App.tsx                      # Mode persistence, passphrase sync, polling loop
│   ├── api.ts                       # Tauri invoke wrappers
│   ├── types.ts                     # TypeScript types mirroring Rust protocol
│   └── components/
│       ├── ModeSelector.tsx         # First-launch dual-mode chooser
│       ├── SenderView.tsx           # Mobile-friendly sender UI (top Send bar, target drawer, history)
│       └── ReceiverView.tsx         # Desktop receiver UI (live focus preview, settings, received log)
└── src-tauri/                       # Backend (Rust + Tauri v2)
    ├── build.rs                     # tauri-build + rerun-if-changed for icons
    ├── tauri.conf.json              # Tauri v2 app & bundle config
    └── src/
        ├── lib.rs                   # AppState, background tasks, desktop tray, Tauri commands
        ├── protocol.rs              # Shared wire types, group_hash helper, port constants
        ├── discovery.rs             # Multi-NIC UDP broadcast, instant unicast reply, peer pruning
        ├── router.rs                # Pure routing policy (no I/O)
        ├── server.rs                # Axum HTTP receiver (/api/v1/health, /status, /input)
        ├── client.rs                # Reqwest HTTP sender & manual IP probe
        └── engine/
            ├── mod.rs               # PlatformEngine trait (detect_focus + inject_text)
            ├── windows.rs           # Windows UIA + Caret + GetLastInputInfo + SendInput/Clipboard hybrid
            └── fallback.rs          # Stub for platforms without a native receiver engine yet
```

---

## 3. Core Design Principles & Invariants

When modifying or extending this repository, preserve these invariants:

1. **Separate Policy from Mechanism, Interface from Engine**:
   - Keep `router.rs` pure (no network/OS side effects).
   - All OS-specific focus detection and text injection MUST live behind `PlatformEngine` in `src-tauri/src/engine/`.
2. **Protocol Compatibility**:
   - Default ports: UDP discovery `45678`, HTTP API `45679` (falls back to ephemeral port if busy and advertises actual port).
   - Use `#[serde(default)]` for additive fields in `DiscoveryPacket` and `InputRequest`.
   - Never transmit plaintext passphrases on the wire; always compare `group_hash`.
3. **Multi-NIC & Mobile Reliability**:
   - Do not regress per-interface directed subnet broadcasting in `discovery.rs` (critical for hosts with WSL/Hyper-V/Docker/VPN adapters).
   - Keep Android `WifiManager.MulticastLock` (`MainActivity.kt`), `android:windowSoftInputMode="adjustResize"` (`AndroidManifest.xml`), and the top-mounted Send bar in `SenderView.tsx`.
4. **Desktop & Mobile Conditional Compilation**:
   - `tray-icon` is desktop-only (`#[cfg(not(any(target_os = "android", target_os = "ios")))]`).
   - Keep `reqwest` TLS-free (`default-features = false, features = ["json"]`) for fast, trouble-free LAN HTTP on all mobile targets.

---

## 4. Welcome Contributions (Cross-Platform & Features)

PRs from human developers and AI coding agents are warmly welcome—especially for expanding platform support!

### Priority 1: New Platform Engines (`src-tauri/src/engine/`)
Implement the `PlatformEngine` trait (`detect_focus` + `inject_text`) and wire it in `engine/mod.rs`:
- **macOS Receiver (`engine/macos.rs`)**:
  - Focus detection: Accessibility API (`AXUIElement` focused element role/editable check + frontmost app name + idle time via `CGEventSourceSecondsSinceLastEventType`).
  - Text injection: `CGEvent` Unicode input for short text; `NSPasteboard` backup → write → `Cmd+V` → restore for long/multiline text.
- **Linux Receiver (`engine/linux.rs`)**:
  - Support X11 (e.g., AT-SPI2 / X11 focus + `XTest` / clipboard `Ctrl+V`) and Wayland (clipboard + `wtype` / `ydotool` / portal fallback), gracefully reporting missing permissions/tools.
- **iOS Sender**:
  - Initialize `npx tauri ios init`, configure `NSLocalNetworkUsageDescription` in `Info.plist`, and verify LAN UDP discovery + HTTP delivery on iOS devices.

### Priority 2: UX & Automation Enhancements
- Global hotkey on desktop to toggle **Force Active** without switching windows.
- Desktop **Launch at Startup** option.
- **QR Code quick-connect** on Receiver UI (for enterprise networks that block UDP broadcast).
- Optional **voice-pause auto-send** timer on Sender UI.
- Release APK signing workflow (GitHub Actions CI for Windows EXE/MSI, macOS DMG, Linux AppImage, Android APK).

---

## 5. Build & Development Reference

- **Frontend typecheck & bundle**: `npm run build`
- **Rust backend check**: `cargo check --manifest-path src-tauri/Cargo.toml`
- **Desktop dev mode**: `npm run tauri dev`
- **Windows standalone EXE**: `npx tauri build --no-bundle`
- **Android Release APK (`aarch64`)**: `npx tauri android build --apk --target aarch64` (requires `ANDROID_HOME`, `NDK_HOME`, JDK 17+; output is unsigned and MUST be signed before release)
- **HarmonyOS Release HAP**: `.\ohos\build-ohos.ps1 -BuildMode release`
- **Regenerate all platform icons**: `npx tauri icon design/app-icon.png`

### Release Packaging Rules (Mandatory)
- **Always publish signed Release packages**: When building and publishing a new GitHub Release, every mobile/installable artifact MUST be a **signed Release build** (never upload unsigned APKs/HAPs or debug builds as release assets).
- **Android APK**: Build in Release mode (`npx tauri android build --apk --target aarch64`), sign the resulting `app-universal-release-unsigned.apk` with `apksigner` into `release/InputProxy-android-arm64.apk` (passing keystore passwords via environment variables, never plaintext CLI args), and verify with `apksigner verify --print-certs` before uploading.
- **HarmonyOS HAP**: Build with `.\ohos\build-ohos.ps1 -BuildMode release` and publish the signed `entry-default-signed.hap` as `release/InputProxy-harmonyos-signed.hap`.
- **Windows EXE**: Build with `npx tauri build --no-bundle` and publish `src-tauri/target/release/input-proxy.exe` as `release/InputProxy-windows-x64.exe`.
