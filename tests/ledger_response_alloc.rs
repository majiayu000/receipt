use receipt::ledger::{self, Recorded};
use serde_json::{json, Value};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size >= 128 * 1024 {
        let _ = COUNT.try_with(|c| {
            if let Some(n) = c.get() {
                c.set(Some(n + 1));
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

#[test]
fn record_borrows_single_response_text() {
    let dir = std::env::temp_dir().join(format!("receipt-response-alloc-{}", std::process::id()));
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let output = format!("Exit code 7\r\n{}\r\nPASS final", "é".repeat(131071));
    let input = |response: Value| {
        json!({"session_id":"synthetic","tool_name":"Bash","tool_input":{"command":"cargo test"},
            "tool_response":response})
    };
    let mut failed = input(Value::Null);
    failed["hook_event_name"] = json!("PostToolUseFailure");
    failed["error"] = json!(output);
    let cases = [
        (input(json!(output)), "failed", Some(7)),
        (input(json!({"stdout":output})), "ok", Some(0)),
        (
            input(json!({"stderr":output,"output":null})),
            "failed",
            Some(7),
        ),
        (
            input(json!({"formatted_output":output,"exit_code":0})),
            "ok",
            Some(0),
        ),
        (failed, "failed", Some(7)),
        (
            input(
                json!({"output":"Exit code 7","stderr":"","stdout":null,"formatted_output":"PASS final"}),
            ),
            "failed",
            Some(7),
        ),
        (
            input(json!({"stdout":"","stderr":"PASS final","exit_code":0})),
            "ok",
            Some(0),
        ),
        (
            input(json!({"output":"PASS\r","aggregated_output":"final","stderr":5})),
            "unknown",
            None,
        ),
        (input(json!({"output":null})), "unknown", None),
    ];
    for (value, _, _) in &cases {
        ledger::record(value).unwrap();
    }
    let mut counts = vec![];
    for (value, _, _) in &cases {
        COUNT.with(|c| c.set(Some(0)));
        ledger::record(value).unwrap();
        counts.push(COUNT.with(|c| c.replace(None).unwrap()));
    }
    let entries = ledger::load("synthetic").unwrap().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    for (i, (entry, (_, expected, code))) in entries.iter().skip(cases.len()).zip(cases).enumerate()
    {
        let Recorded::Run {
            outcome,
            exit,
            summary,
            ..
        } = &entry.step
        else {
            panic!("expected run")
        };
        assert_eq!((outcome.as_str(), *exit), (expected, code), "case {i}");
        let expected_summary: &[&str] = match i {
            0..=6 => &["PASS final"],
            7 => &["PASS"],
            _ => &[],
        };
        assert_eq!(summary, expected_summary, "case {i}");
    }
    eprintln!("large allocation requests: {counts:?}");
    assert_eq!(counts, vec![0; 9], "copied response that was only read");
}
