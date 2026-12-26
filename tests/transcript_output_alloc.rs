use receipt::transcript::{parse_str, turn_finals, Markers, Outcome, Step};
use regex::Regex;
use serde_json::{json, Value};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static COUNT: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size >= 128 * 1024 {
        let _ = COUNT.try_with(|c| {
            if let Some((calls, bytes)) = c.get() {
                c.set(Some((calls + 1, bytes + size)));
            }
        });
    }
}
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

fn call() -> String {
    json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"known","name":"Bash","input":{"command":"cargo test --locked"}}]}}).to_string()
}
fn result(id: &str, content: &Value, is_error: bool, interrupted: bool) -> String {
    json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":id,"content":content,"is_error":is_error}]},"toolUseResult":{"interrupted":interrupted}}).to_string()
}
fn raw(id: &str, content: &Value, is_error: bool, interrupted: bool) -> String {
    format!("{}\n{}", call(), result(id, content, is_error, interrupted))
}
fn measured(raw: &str, markers: &Markers) -> (usize, usize) {
    COUNT.with(|c| c.set(Some((0, 0))));
    let parsed = parse_str(raw, markers).unwrap();
    let result = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(parsed.steps.len(), 1);
    result
}

#[test]
fn inspected_single_output_uses_no_additional_large_allocation() {
    let large = "é🚀".repeat(65536);
    let markers = Markers { kinds: vec![] };
    // Matching and unmatched result rows are identical except for the id.
    // Both must deserialize the large JSON text; only the former inspects it.
    for content in [
        json!(large),
        json!([{"type":"text","text":large}]),
        json!([{"type":"image"},{"text":large},{"text":false}]),
    ] {
        let matching = raw("known", &content, false, false);
        let unmatched = raw("other", &content, false, false);
        parse_str(&matching, &markers).unwrap();
        parse_str(&unmatched, &markers).unwrap();
        let baseline = measured(&unmatched, &markers);
        let actual = measured(&matching, &markers);
        eprintln!("unmatched={baseline:?} matched={actual:?}");
        assert!(
            matches!(&parse_str(&matching, &markers).unwrap().steps[..], [Step::Run(r)] if r.outcome == Outcome::Ok)
        );
        assert!(
            matches!(&parse_str(&unmatched, &markers).unwrap().steps[..], [Step::Run(r)] if r.outcome == Outcome::NoResult)
        );
        assert_eq!(
            actual, baseline,
            "inspecting a single text value copied its backing bytes"
        );
    }
}

#[test]
fn inspected_outputs_preserve_join_and_status_semantics() {
    let markers = Markers {
        kinds: vec![(
            "test",
            Regex::new("cargo test").unwrap(),
            Some(Regex::new("first\n\nFAIL").unwrap()),
        )],
    };
    for (content, is_error, interrupted, expected, failure) in [
        (json!("first\n\nFAIL"), false, false, Outcome::Ok, true),
        (
            json!([{"text":"first"}, {"text":""}, {"text":"FAIL"}]),
            false,
            false,
            Outcome::Ok,
            true,
        ),
        (
            json!([{"text":"first"}, {"type":"image"}, {"text":"FAIL"}]),
            false,
            false,
            Outcome::Ok,
            false,
        ),
        (
            json!([{"text":"Exit code 5"}, {"text":"first\n\nFAIL"}]),
            true,
            false,
            Outcome::Failed(Some(5)),
            true,
        ),
        (
            json!([{"text":"blocked"}]),
            true,
            false,
            Outcome::NotRun,
            false,
        ),
        (
            json!([{"text":"first\n\nFAIL"}]),
            false,
            true,
            Outcome::Failed(None),
            true,
        ),
        (
            json!([{"text":"running in background with ID abc"}]),
            false,
            false,
            Outcome::Pending,
            false,
        ),
        (Value::Null, false, false, Outcome::Ok, false),
        (
            json!([{"text":false},{"text":42},{}]),
            false,
            false,
            Outcome::Ok,
            false,
        ),
        (json!(""), false, false, Outcome::Ok, false),
    ] {
        let parsed = parse_str(&raw("known", &content, is_error, interrupted), &markers).unwrap();
        let [Step::Run(r)] = parsed.steps.as_slice() else {
            panic!("expected one run")
        };
        assert_eq!(r.command, "cargo test --locked");
        assert_eq!(r.id, "known");
        assert_eq!(r.outcome, expected);
        assert_eq!(
            r.output_failures,
            if failure { vec!["test"] } else { vec![] }
        );
    }
}

#[test]
fn retained_text_is_still_owned_and_newline_exact() {
    let markers = Markers { kinds: vec![] };
    for (value, expected) in [
        (json!("é🚀"), "é🚀"),
        (
            json!([{"text":"a"}, {"type":"image"}, {"text":""}, {"text":"世界"}]),
            "a\n\n世界",
        ),
        (json!([{"text":"é🚀"}]), "é🚀"),
    ] {
        let codex = json!({"payload":{"type":"item_completed","item":{"type":"AgentMessage","content":value}}}).to_string();
        assert_eq!(parse_str(&codex, &markers).unwrap().last_text, expected);
        let claude = json!({"type":"assistant","message":{"content":value}}).to_string();
        assert_eq!(
            turn_finals(&[&claude]),
            ("claude", vec![(1, expected.to_owned())])
        );
    }
}
