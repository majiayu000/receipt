//! Identify real user prompts when finding audited turn boundaries.

use serde_json::Value;

pub(super) fn is_prompt(v: &Value) -> bool {
    if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return false;
    }
    // A prompt can contain media alone or alongside text. A tool result,
    // notification, or blank text alone does not start a new user turn.
    match v.pointer("/message/content") {
        Some(Value::String(s)) => !s.trim().is_empty() && !s.contains("<task-notification>"),
        Some(Value::Array(parts)) => {
            parts.iter().any(|b| match b["type"].as_str() {
                Some("image" | "document") => true,
                Some("text") => b["text"].as_str().is_some_and(|s| !s.trim().is_empty()),
                _ => false,
            }) && !parts.iter().any(|b| {
                b["type"] == "tool_result"
                    || b["text"]
                        .as_str()
                        .is_some_and(|s| s.contains("<task-notification>"))
            })
        }
        _ => false,
    }
}
