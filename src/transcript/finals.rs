//! Extract turn-final report messages in source order.

use super::{audit_host, content_text::text_of, user_prompt};
use serde_json::Value;

/// Turn-final assistant messages, each with the number of transcript lines up to it.
/// Used by the eval and replay tools to look at every stop of a past session.
pub fn turn_finals(lines: &[&str]) -> (&'static str, Vec<(usize, String)>) {
    let mut out = vec![];
    let host = try_visit_turn_finals(lines, |upto, text| {
        out.push((upto, text));
        Ok::<_, std::convert::Infallible>(())
    })
    .unwrap_or_else(|never| match never {});
    (host, out)
}

/// Visit final messages one at a time without retaining all their text.
/// Returns the host label after scanning the input.
pub fn try_visit_turn_finals<E>(
    lines: &[&str],
    mut visit: impl FnMut(usize, String) -> Result<(), E>,
) -> Result<&'static str, E> {
    let mut codex = false;
    let mut last: Option<(usize, String)> = None;
    for (i, line) in lines.iter().enumerate() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        codex |= audit_host::is_codex(&v);
        if codex {
            if v.pointer("/payload/type").and_then(Value::as_str) == Some("task_complete") {
                if let Some(t) = v
                    .pointer("/payload/last_agent_message")
                    .and_then(Value::as_str)
                {
                    visit(i + 1, t.to_string())?;
                }
            }
            continue;
        }
        if v.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        match v.get("type").and_then(Value::as_str) {
            Some("assistant") => {
                let text = v
                    .pointer("/message/content")
                    .map(text_of)
                    .unwrap_or_default();
                if !text.trim().is_empty() {
                    last = Some((i + 1, text.into_owned()));
                }
            }
            Some("user") if user_prompt::is_prompt(&v) => {
                if let Some((upto, text)) = last.take() {
                    visit(upto, text)?;
                }
            }
            _ => {}
        }
    }
    if let Some((upto, text)) = last {
        visit(upto, text)?;
    }
    Ok(if codex { "codex" } else { "claude" })
}
