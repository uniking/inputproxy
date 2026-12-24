use crate::protocol::{
    now_ms, AppMode, DiscoveryPacket, InputRequest, InputResponse, ReceivedLogEntry,
    DEFAULT_HTTP_PORT,
};
use crate::AppState;
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::{info, warn};

pub fn spawn_http_server(state: Arc<AppState>) {
    tokio::spawn(async move {
        let primary = SocketAddr::from(([0, 0, 0, 0], DEFAULT_HTTP_PORT));
        let listener = match TcpListener::bind(primary).await {
            Ok(l) => l,
            Err(_) => match TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], 0))).await {
                Ok(l) => l,
                Err(err) => {
                    warn!("Failed to bind local HTTP server: {err}");
                    return;
                }
            },
        };

        if let Ok(local_addr) = listener.local_addr() {
            state.http_port.store(local_addr.port(), Ordering::Relaxed);
            state.broadcast_notify.notify_one();
            info!("InputProxy HTTP server listening on {}", local_addr);
        }

        let app = Router::new()
            .route("/api/v1/health", get(handle_health))
            .route("/api/v1/status", get(handle_status))
            .route("/api/v1/input", post(handle_input))
            .with_state(state);

        if let Err(err) = axum::serve(listener, app).await {
            warn!("HTTP server stopped with error: {err}");
        }
    });
}

async fn handle_health() -> &'static str {
    "ok"
}

async fn handle_status(State(state): State<Arc<AppState>>) -> Json<DiscoveryPacket> {
    Json(state.build_discovery_packet_sync())
}

async fn handle_input(
    State(state): State<Arc<AppState>>,
    Json(req): Json<InputRequest>,
) -> Json<InputResponse> {
    let expected_group = state.current_group_hash();
    if req.group_hash != expected_group {
        return Json(InputResponse {
            ok: false,
            request_id: req.request_id,
            method_used: "none".to_string(),
            error_code: Some("GROUP_MISMATCH".to_string()),
            error_message: Some("分组口令不匹配，目标电脑拒绝了本次输入".to_string()),
        });
    }

    let current_mode = *state.mode.read().unwrap();
    if current_mode != AppMode::Receiver {
        return Json(InputResponse {
            ok: false,
            request_id: req.request_id,
            method_used: "none".to_string(),
            error_code: Some("NOT_IN_RECEIVER_MODE".to_string()),
            error_message: Some("目标设备当前处于「输入模式」，未开启「输入法模式」".to_string()),
        });
    }

    let strategy = req
        .strategy_override
        .unwrap_or_else(|| *state.injection_strategy.read().unwrap());
    let engine = Arc::clone(&state.engine);
    let text_clone = req.text.clone();
    let press_enter = req.press_enter;

    let inject_result =
        tokio::task::spawn_blocking(move || engine.inject_text(&text_clone, press_enter, strategy))
            .await;

    let (ok, method_used, error_code, error_message) = match inject_result {
        Ok(Ok(outcome)) => (true, outcome.method_used, None, None),
        Ok(Err(err)) => (false, "failed".to_string(), Some(err.code), Some(err.message)),
        Err(join_err) => (
            false,
            "failed".to_string(),
            Some("TASK_PANIC".to_string()),
            Some(format!("注入任务异常: {join_err}")),
        ),
    };

    let log_entry = ReceivedLogEntry {
        id: req.request_id.clone(),
        sender_name: req.sender_name,
        text: req.text,
        press_enter: req.press_enter,
        method_used: method_used.clone(),
        ok,
        error_message: error_message.clone(),
        received_at_ms: now_ms(),
    };

    {
        let mut logs = state.received_logs.write().unwrap();
        logs.push_front(log_entry);
        while logs.len() > 50 {
            logs.pop_back();
        }
    }

    Json(InputResponse {
        ok,
        request_id: req.request_id,
        method_used,
        error_code,
        error_message,
    })
}
