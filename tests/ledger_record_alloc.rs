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
fn count() {
    let _ = COUNT.try_with(|c| {
        if let Some(n) = c.get() {
            c.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

#[test]
fn record_only_allocates_retained_summary_lines() {
    let dir = std::env::temp_dir().join(format!("receipt-record-alloc-{}", std::process::id()));
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let make = |n: usize| {
        let lines: Vec<_> = (0..n)
            .map(|i| format!("PASS {i:04} {}é\r\nignored\r\n", "x".repeat(198)))
            .collect();
        json!({
            "session_id": "synthetic",
            "tool_name": "Bash",
            "tool_input": {"command": "cargo test"},
            "tool_response": {"stdout": lines.concat(), "exit_code": 0}
        })
    };
    let measure = |value: &serde_json::Value| {
        COUNT.with(|c| c.set(Some(0)));
        ledger::record(value).unwrap();
        COUNT.with(|c| c.replace(None).unwrap())
    };
    let short = make(20);
    let long = make(1024);
    ledger::record(&short).unwrap();
    let small = measure(&short);
    let large = measure(&long);
    let entries = ledger::load("synthetic").unwrap().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    let Recorded::Run { summary, .. } = &entries.last().unwrap().step else {
        panic!("expected run");
    };
    let expected: Vec<String> = (1004..1024)
        .map(|i| format!("PASS {i:04} {}", "x".repeat(190)))
        .collect();
    assert_eq!(summary, &expected);
    eprintln!("allocation requests: short={small}, long={large}");
    assert!(large <= small + 4, "allocated discarded summary lines");
}
