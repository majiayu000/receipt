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
fn record_stops_classifying_patch_paths_after_a_code_file() {
    let dir = std::env::temp_dir().join(format!("receipt-patch-alloc-{}", std::process::id()));
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let input = |patch: &str| json!({"session_id":"synthetic", "tool_name":"apply_patch", "tool_input":{"patch":patch}});
    let code_first = |n: usize| {
        input(&format!(
            "*** Update File: src/main.rs\n{}",
            "*** Add File: guide.md\n".repeat(n)
        ))
    };
    let measure = |value: &serde_json::Value| {
        COUNT.with(|c| c.set(Some(0)));
        ledger::record(value).unwrap();
        COUNT.with(|c| c.replace(None).unwrap())
    };
    let short = code_first(1);
    let long = code_first(2048);
    ledger::record(&short).unwrap();
    let small = measure(&short);
    let large = measure(&long);
    for (fixture, expected) in [
        ("empty", false),
        ("*** Add File: guide.md\n*** Delete File: notes.md", true),
        ("*** Add File: guide.md\n*** Update File: src/lib.rs", false),
        (
            "*** Update File: src/lib.rs\n*** Delete File: notes.md",
            false,
        ),
    ] {
        ledger::record(&input(&format!("{fixture}\n"))).unwrap();
        let entries = ledger::load("synthetic").unwrap().unwrap();
        assert!(
            matches!(entries.last().unwrap().step, Recorded::Edit {doc_only} if doc_only == expected)
        );
    }
    let entries = ledger::load("synthetic").unwrap().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(entries[..3]
        .iter()
        .all(|e| matches!(e.step, Recorded::Edit { doc_only: false })));
    eprintln!("allocation requests: short={small}, long={large}");
    assert!(large <= small + 20, "allocated paths after a code file");
}
