//! Recognize Codex's record envelope without looking at nested tool input.

use serde_json::Value;

pub(super) fn is_codex(v: &Value) -> bool {
    let Some(payload) = v.get("payload").filter(|p| p.is_object()) else {
        return false;
    };
    match v.get("type").and_then(Value::as_str) {
        Some("session_meta" | "event_msg" | "response_item" | "turn_context") => true,
        // Retain support for unwrapped event objects from older exports.
        None => matches!(
            payload.get("type").and_then(Value::as_str),
            Some("task_complete" | "item_completed" | "exec_command_end" | "patch_apply_end")
        ),
        _ => false,
    }
}
