//! Borrow text that is only inspected; own it only when multiple blocks must be joined.

use serde_json::Value;
use std::borrow::Cow;

pub(super) fn text_of(v: &Value) -> Cow<'_, str> {
    match v {
        Value::String(s) => Cow::Borrowed(s),
        Value::Array(a) => {
            let mut texts = a
                .iter()
                .filter_map(|b| b.get("text").and_then(Value::as_str));
            let Some(first) = texts.next() else {
                return Cow::Borrowed("");
            };
            let Some(second) = texts.next() else {
                return Cow::Borrowed(first);
            };
            // Preserve all separators, including those around empty text blocks.
            // The sizing pass uses borrowed slices, so no temporary pointer vector is needed.
            let size =
                first.len() + second.len() + 1 + texts.clone().map(|s| s.len() + 1).sum::<usize>();
            let mut out = String::with_capacity(size);
            out.push_str(first);
            for text in std::iter::once(second).chain(texts) {
                out.push('\n');
                out.push_str(text);
            }
            Cow::Owned(out)
        }
        _ => Cow::Borrowed(""),
    }
}
