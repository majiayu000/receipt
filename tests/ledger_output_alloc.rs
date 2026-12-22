use receipt::ledger::{self, Recorded};
use serde_json::json;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size < 128 * 1024 {
        return;
    }
    let _ = COUNT.try_with(|c| {
        if let Some(n) = c.get() {
            c.set(Some(n + 1));
        }
    });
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
fn record_borrows_single_output_payload() {
    let dir = std::env::temp_dir().join(format!("receipt-output-alloc-{}", std::process::id()));
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let long = format!("{}\nPASS final", "x".repeat(256 * 1024));
    let make = |response| {
        json!({
            "session_id": "synthetic", "tool_name": "Bash",
            "tool_input": {"command": "cargo test"},
            "tool_response": response
        })
    };
    let mut failed = make(json!(null));
    failed["hook_event_name"] = json!("PostToolUseFailure");
    failed["error"] = json!(format!("Exit code 1\n{long}"));
    let cases = [
        (make(json!(long)), "unknown", None),
        (make(json!({"stdout": long, "exit_code": 0})), "ok", Some(0)),
        (failed, "failed", Some(1)),
    ];
    for (input, _, _) in &cases {
        ledger::record(input).unwrap();
    }
    let mut counts = Vec::new();
    for (input, _, _) in &cases {
        COUNT.with(|c| c.set(Some(0)));
        ledger::record(input).unwrap();
        counts.push(COUNT.with(|c| c.replace(None).unwrap()));
    }
    ledger::record(&make(
        json!({"stdout": "PASS first", "stderr": "FAIL second", "exit_code": 1}),
    ))
    .unwrap();
    let entries = ledger::load("synthetic").unwrap().unwrap();
    let Recorded::Run {
        summary,
        outcome,
        exit,
        ..
    } = &entries.last().unwrap().step
    else {
        panic!("expected run");
    };
    assert_eq!(summary, &["PASS first", "FAIL second"]);
    assert_eq!(outcome, "failed");
    assert_eq!(*exit, Some(1));
    std::fs::remove_dir_all(dir).unwrap();
    for ((_, expected_outcome, expected_exit), entry) in
        cases.iter().zip(entries.iter().skip(cases.len()))
    {
        let Recorded::Run {
            summary,
            outcome,
            exit,
            ..
        } = &entry.step
        else {
            panic!("expected run");
        };
        assert_eq!(summary.last().unwrap(), "PASS final");
        assert_eq!(outcome, expected_outcome);
        assert_eq!(exit, expected_exit);
    }
    eprintln!("large allocations: {counts:?}");
    assert_eq!(counts, vec![0, 0, 0]);
}
