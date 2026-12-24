use crate::protocol::{AppMode, PeerDevice, RouteDecision, RouteReason, PEER_TIMEOUT_MS};

/// Pure routing policy: selects the best receiver peer given current peer states and optional lock.
pub fn select_target(
    peers: &[PeerDevice],
    locked_device_id: Option<&str>,
    now_ms: u64,
) -> RouteDecision {
    let receivers: Vec<&PeerDevice> = peers
        .iter()
        .filter(|p| {
            p.mode == AppMode::Receiver
                && (p.is_manual || now_ms.saturating_sub(p.last_seen_ms) <= PEER_TIMEOUT_MS)
        })
        .collect();

    if receivers.is_empty() {
        return RouteDecision {
            target: None,
            reason: RouteReason::NoReceiverOnline,
        };
    }

    // 1. User manually locked a specific online receiver
    if let Some(lock_id) = locked_device_id {
        if let Some(locked) = receivers.iter().find(|p| p.device_id == lock_id) {
            return RouteDecision {
                target: Some((*locked).clone()),
                reason: RouteReason::Locked,
            };
        }
    }

    // 2. Receiver explicitly marked as force-active (e.g., via hotkey or toggle)
    if let Some(best_forced) = receivers
        .iter()
        .filter(|p| p.force_active)
        .max_by_key(|p| (p.last_active_ms, p.last_seen_ms))
    {
        return RouteDecision {
            target: Some((*best_forced).clone()),
            reason: RouteReason::ForceActive,
        };
    }

    // 3. Receiver currently in an editable input state, disambiguated by most recent activity
    if let Some(best_ready) = receivers
        .iter()
        .filter(|p| p.input_ready)
        .max_by_key(|p| (p.last_active_ms, p.last_seen_ms))
    {
        return RouteDecision {
            target: Some((*best_ready).clone()),
            reason: RouteReason::InputReadyMostRecent,
        };
    }

    // 4. Fallback: most recently active online receiver
    let fallback = receivers
        .iter()
        .max_by_key(|p| (p.last_active_ms, p.last_seen_ms))
        .expect("receivers is non-empty");

    RouteDecision {
        target: Some((*fallback).clone()),
        reason: RouteReason::FallbackMostRecent,
    }
}
