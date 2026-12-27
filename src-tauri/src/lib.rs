mod autostart;
mod client;
mod discovery;
mod engine;
mod protocol;
mod router;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod server;

use client::ProxyClient;
use discovery::{spawn_discovery_tasks, PeerMap};
use engine::{create_platform_engine, PlatformEngine};
use protocol::{
    compute_group_hash, effective_discovery_port, now_ms, AppMode, AppSnapshot, DiscoveryPacket,
    InjectionStrategy, InputRequest, InputResponse, LocalFocusSnapshot, PeerDevice,
    ReceivedLogEntry, DEFAULT_HTTP_PORT, DISCOVERY_PORT, PROTOCOL_VERSION,
};
use router::select_target;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use server::spawn_http_server;

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, RwLock};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::time::Duration;
use tauri::State;
use tokio::sync::{watch, Notify, RwLock as AsyncRwLock};
use uuid::Uuid;

pub struct AppState {
    pub device_id: String,
    pub device_name: RwLock<String>,
    pub os: String,
    pub mode: RwLock<AppMode>,
    pub http_port: AtomicU16,
    pub discovery_port: Arc<AtomicU16>,
    pub passphrase: RwLock<String>,
    pub injection_strategy: RwLock<InjectionStrategy>,
    pub force_active: AtomicBool,
    pub locked_target_id: RwLock<Option<String>>,
    pub local_focus: RwLock<LocalFocusSnapshot>,
    pub peers: PeerMap,
    pub received_logs: RwLock<VecDeque<ReceivedLogEntry>>,
    pub engine: Arc<Box<dyn PlatformEngine>>,
    pub client: ProxyClient,
    pub broadcast_notify: Arc<Notify>,
    pub mode_notify: Arc<Notify>,
    pub suspend_tx: watch::Sender<bool>,
}

impl AppState {
    fn new() -> Self {
        let default_mode = if cfg!(any(target_os = "android", target_os = "ios")) {
            AppMode::Sender
        } else {
            AppMode::Receiver
        };

        let host_name = hostname::get()
            .ok()
            .and_then(|s| s.into_string().ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("{}-device", std::env::consts::OS));

        let (suspend_tx, _) = watch::channel(false);

        Self {
            device_id: Uuid::new_v4().to_string(),
            device_name: RwLock::new(host_name),
            os: std::env::consts::OS.to_string(),
            mode: RwLock::new(default_mode),
            http_port: AtomicU16::new(DEFAULT_HTTP_PORT),
            discovery_port: Arc::new(AtomicU16::new(DISCOVERY_PORT)),
            passphrase: RwLock::new(String::new()),
            injection_strategy: RwLock::new(InjectionStrategy::Auto),
            force_active: AtomicBool::new(false),
            locked_target_id: RwLock::new(None),
            local_focus: RwLock::new(LocalFocusSnapshot {
                input_ready: false,
                force_active: false,
                active_app: String::new(),
                window_title: String::new(),
                last_active_ms: now_ms(),
                detector_note: "initializing".to_string(),
            }),
            peers: Arc::new(AsyncRwLock::new(HashMap::new())),
            received_logs: RwLock::new(VecDeque::new()),
            engine: Arc::new(create_platform_engine()),
            client: ProxyClient::new(),
            broadcast_notify: Arc::new(Notify::new()),
            mode_notify: Arc::new(Notify::new()),
            suspend_tx,
        }
    }

    pub fn current_group_hash(&self) -> String {
        let pass = self.passphrase.read().unwrap();
        compute_group_hash(&pass)
    }

    pub fn build_discovery_packet_sync(&self) -> DiscoveryPacket {
        let focus = self.local_focus.read().unwrap().clone();
        let force_active = self.force_active.load(Ordering::Relaxed);
        DiscoveryPacket {
            protocol_version: PROTOCOL_VERSION,
            device_id: self.device_id.clone(),
            device_name: self.device_name.read().unwrap().clone(),
            os: self.os.clone(),
            mode: *self.mode.read().unwrap(),
            http_port: self.http_port.load(Ordering::Relaxed),
            discovery_port: self.discovery_port.load(Ordering::Relaxed),
            group_hash: self.current_group_hash(),
            input_ready: focus.input_ready || force_active,
            force_active,
            active_app: focus.active_app,
            window_title: focus.window_title,
            last_active_ms: focus.last_active_ms,
            timestamp_ms: now_ms(),
        }
    }

    pub async fn snapshot(&self) -> AppSnapshot {
        let peers_vec: Vec<PeerDevice> = {
            let map = self.peers.read().await;
            let mut list: Vec<PeerDevice> = map.values().cloned().collect();
            list.sort_by(|a, b| {
                b.input_ready
                    .cmp(&a.input_ready)
                    .then_with(|| b.last_active_ms.cmp(&a.last_active_ms))
            });
            list
        };

        let locked_target_id = self.locked_target_id.read().unwrap().clone();
        let route = select_target(&peers_vec, locked_target_id.as_deref(), now_ms());

        let mut local_focus = self.local_focus.read().unwrap().clone();
        local_focus.force_active = self.force_active.load(Ordering::Relaxed);

        let received_logs = self.received_logs.read().unwrap().iter().cloned().collect();

        AppSnapshot {
            device_id: self.device_id.clone(),
            device_name: self.device_name.read().unwrap().clone(),
            os: self.os.clone(),
            mode: *self.mode.read().unwrap(),
            http_port: self.http_port.load(Ordering::Relaxed),
            passphrase: self.passphrase.read().unwrap().clone(),
            injection_strategy: *self.injection_strategy.read().unwrap(),
            locked_target_id,
            local_focus,
            peers: peers_vec,
            route,
            received_logs,
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn spawn_focus_monitor(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut not_ready_streak: u8 = 0;

        loop {
            // Park with zero timer ticks whenever not in Receiver mode.
            if *state.mode.read().unwrap() != AppMode::Receiver {
                not_ready_streak = 0;
                state.mode_notify.notified().await;
                continue;
            }

            let mut interval = tokio::time::interval(Duration::from_millis(450));

            loop {
                tokio::select! {
                    _ = interval.tick() => {}
                    _ = state.mode_notify.notified() => {
                        if *state.mode.read().unwrap() != AppMode::Receiver {
                            not_ready_streak = 0;
                            break;
                        }
                        continue;
                    }
                }

                if *state.mode.read().unwrap() != AppMode::Receiver {
                    not_ready_streak = 0;
                    break;
                }

                let engine = Arc::clone(&state.engine);
                let obs = match tokio::task::spawn_blocking(move || engine.detect_focus()).await {
                    Ok(v) => v,
                    Err(_) => continue,
                };

                let changed = {
                    let mut guard = state.local_focus.write().unwrap();
                    let same_app = !obs.active_app.is_empty() && obs.active_app == guard.active_app;
                    let is_transient_uia_miss = obs.detector_note == "uia_no_focus"
                        || obs.detector_note == "uia_init_failed";

                    let effective_ready = if obs.input_ready {
                        not_ready_streak = 0;
                        true
                    } else if guard.input_ready && same_app && is_transient_uia_miss {
                        // Ignore transient UIA query misses while still in the same app
                        true
                    } else if guard.input_ready {
                        not_ready_streak = not_ready_streak.saturating_add(1);
                        // Asymmetric hysteresis: require 3 consecutive non-editable polls (~1.35s)
                        // before downgrading input_ready from true to false
                        not_ready_streak < 3
                    } else {
                        not_ready_streak = 0;
                        false
                    };

                    let prev_ready = guard.input_ready;
                    let prev_app = guard.active_app.clone();

                    guard.input_ready = effective_ready;
                    // Avoid flickering active_app during transient 1-2 poll drops
                    if obs.input_ready || !effective_ready {
                        guard.active_app = obs.active_app;
                        guard.window_title = obs.window_title;
                    }
                    guard.last_active_ms = obs.last_active_ms;
                    guard.detector_note = obs.detector_note;

                    prev_ready != guard.input_ready || prev_app != guard.active_app
                };

                if changed {
                    state.broadcast_notify.notify_one();
                }
            }
        }
    });
}

#[tauri::command]
async fn get_snapshot(state: State<'_, Arc<AppState>>) -> Result<AppSnapshot, String> {
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn set_background_suspended(
    suspended: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    // Desktop Receiver mode must stay active in the system tray even when hidden.
    let effective = if cfg!(any(target_os = "android", target_os = "ios")) {
        suspended
    } else {
        suspended && (*state.mode.read().unwrap() == AppMode::Sender)
    };
    let _ = state.suspend_tx.send(effective);
    Ok(())
}

#[tauri::command]
async fn set_mode(mode: AppMode, state: State<'_, Arc<AppState>>) -> Result<AppSnapshot, String> {
    *state.mode.write().unwrap() = mode;
    if mode == AppMode::Receiver {
        let _ = state.suspend_tx.send(false);
    }
    state.mode_notify.notify_one();
    state.broadcast_notify.notify_one();
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn set_device_name(
    name: String,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("设备名称不能为空".to_string());
    }
    *state.device_name.write().unwrap() = trimmed.to_string();
    state.broadcast_notify.notify_one();
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn set_passphrase(
    passphrase: String,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    let clean = passphrase.trim().to_string();
    {
        *state.passphrase.write().unwrap() = clean;
        *state.locked_target_id.write().unwrap() = None;
    }
    state.peers.write().await.clear();
    state.broadcast_notify.notify_one();
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn set_injection_strategy(
    strategy: InjectionStrategy,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    *state.injection_strategy.write().unwrap() = strategy;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn set_force_active(
    active: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    state.force_active.store(active, Ordering::Relaxed);
    if active {
        state.local_focus.write().unwrap().last_active_ms = now_ms();
    }
    state.broadcast_notify.notify_one();
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn set_locked_target(
    device_id: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    *state.locked_target_id.write().unwrap() = device_id;
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn add_manual_peer(
    ip: String,
    port: Option<u16>,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    let clean_ip = ip.trim().to_string();
    if clean_ip.is_empty() {
        return Err("IP 地址不能为空".to_string());
    }
    let port = port.unwrap_or(DEFAULT_HTTP_PORT);
    let packet = state.client.probe_peer(&clean_ip, port).await?;

    if packet.group_hash != state.current_group_hash() {
        return Err("目标设备的分组口令与本机不一致，请先统一设置相同口令".to_string());
    }

    let peer = PeerDevice {
        device_id: packet.device_id.clone(),
        device_name: packet.device_name,
        os: packet.os,
        ip: clean_ip,
        http_port: packet.http_port,
        discovery_port: effective_discovery_port(packet.discovery_port),
        mode: packet.mode,
        input_ready: packet.input_ready,
        force_active: packet.force_active,
        active_app: packet.active_app,
        window_title: packet.window_title,
        last_active_ms: packet.last_active_ms,
        last_seen_ms: now_ms(),
        is_manual: true,
    };

    state.peers.write().await.insert(packet.device_id, peer);
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn remove_manual_peer(
    device_id: String,
    state: State<'_, Arc<AppState>>,
) -> Result<AppSnapshot, String> {
    state.peers.write().await.remove(&device_id);
    {
        let mut locked = state.locked_target_id.write().unwrap();
        if locked.as_deref() == Some(device_id.as_str()) {
            *locked = None;
        }
    }
    Ok(state.snapshot().await)
}

#[tauri::command]
async fn send_input(
    text: String,
    press_enter: bool,
    target_device_id: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<InputResponse, String> {
    if text.is_empty() && !press_enter {
        return Err("发送内容不能为空".to_string());
    }

    let snapshot = state.snapshot().await;
    let target = if let Some(explicit_id) = target_device_id {
        snapshot
            .peers
            .into_iter()
            .find(|p| p.device_id == explicit_id)
            .ok_or_else(|| "指定的目标设备已离线".to_string())?
    } else {
        snapshot
            .route
            .target
            .ok_or_else(|| "局域网内未发现处于「输入法模式」的在线电脑".to_string())?
    };

    let req = InputRequest {
        request_id: Uuid::new_v4().to_string(),
        sender_id: state.device_id.clone(),
        sender_name: state.device_name.read().unwrap().clone(),
        group_hash: state.current_group_hash(),
        text,
        press_enter,
        strategy_override: None,
    };

    state.client.send_input(&target, &req).await
}

#[tauri::command]
async fn clear_received_logs(state: State<'_, Arc<AppState>>) -> Result<AppSnapshot, String> {
    state.received_logs.write().unwrap().clear();
    Ok(state.snapshot().await)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn setup_desktop_tray(app: &tauri::App) -> tauri::Result<()> {
    #[cfg(target_os = "windows")]
    use tauri::menu::CheckMenuItem;
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::Manager;

    let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    #[cfg(target_os = "windows")]
    let autostart_item = CheckMenuItem::with_id(
        app,
        "autostart",
        "开机自启动",
        true,
        autostart::is_autostart_enabled(),
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 InputProxy", true, None::<&str>)?;

    #[cfg(target_os = "windows")]
    let menu = Menu::with_items(app, &[&show_item, &autostart_item, &separator, &quit_item])?;
    #[cfg(not(target_os = "windows"))]
    let menu = Menu::with_items(app, &[&show_item, &separator, &quit_item])?;

    #[cfg(target_os = "windows")]
    let autostart_item_for_event = autostart_item.clone();

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("InputProxy");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            #[cfg(target_os = "windows")]
            "autostart" => {
                let target_enabled = !autostart::is_autostart_enabled();
                if let Err(err) = autostart::set_autostart_enabled(target_enabled) {
                    tracing::warn!("failed to toggle autostart: {}", err);
                }
                let actual = autostart::is_autostart_enabled();
                let _ = autostart_item_for_event.set_checked(actual);
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter("input_proxy=info,warn")
        .try_init();

    let app_state = Arc::new(AppState::new());

    let builder = tauri::Builder::default().manage(Arc::clone(&app_state));

    #[cfg(target_os = "windows")]
    let builder = builder.on_window_event(|window, event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window.hide();
        }
    });

    builder
        .setup(move |_app| {
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                let _ = setup_desktop_tray(_app);
            }

            let state_for_bg = Arc::clone(&app_state);
            tauri::async_runtime::spawn(async move {
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                {
                    spawn_http_server(Arc::clone(&state_for_bg));
                    spawn_focus_monitor(Arc::clone(&state_for_bg));
                }

                let state_for_packet = Arc::clone(&state_for_bg);
                spawn_discovery_tasks(
                    state_for_bg.device_id.clone(),
                    Arc::clone(&state_for_bg.peers),
                    Arc::clone(&state_for_bg.discovery_port),
                    Arc::clone(&state_for_bg.broadcast_notify),
                    state_for_bg.suspend_tx.subscribe(),
                    move || state_for_packet.build_discovery_packet_sync(),
                );
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_background_suspended,
            set_mode,
            set_device_name,
            set_passphrase,
            set_injection_strategy,
            set_force_active,
            set_locked_target,
            add_manual_peer,
            remove_manual_peer,
            send_input,
            clear_received_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running InputProxy");
}
