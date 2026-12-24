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
fn record_only_owns_retained_command_prefix() {
    let dir = std::env::temp_dir().join(format!("receipt-command-alloc-{}", std::process::id()));
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let command = "aé🚀".repeat(65536);
    let input = |tool_input: serde_json::Value| {
        json!({
            "session_id": "synthetic",
            "tool_name": "Bash",
            "tool_input": tool_input,
            "tool_response": {"stdout": "PASS final", "exit_code": 0}
        })
    };
    let long = input(json!({"command": command}));
    ledger::record(&input(json!({"command": "warmup"}))).unwrap();
    COUNT.with(|c| c.set(Some(0)));
    ledger::record(&long).unwrap();
    let large = COUNT.with(|c| c.replace(None).unwrap());
    let mut expected = vec!["warmup".to_owned(), command.chars().take(4000).collect()];
    for n in [0, 3999, 4000, 4001] {
        let cmd = "🚀".repeat(n);
        ledger::record(&input(json!({"cmd": cmd}))).unwrap();
        expected.push(cmd.chars().take(4000).collect());
    }
    ledger::record(&input(
        json!({"command": ["bash", "-lc", "é".repeat(4001)]}),
    ))
    .unwrap();
    expected.push("é".repeat(4000));
    ledger::record(&input(json!({"command": "", "cmd": "ignored"}))).unwrap();
    expected.push(String::new());
    let entries = ledger::load("synthetic").unwrap().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    for (entry, expected) in entries.iter().zip(&expected) {
        let Recorded::Run {
            command, summary, ..
        } = &entry.step
        else {
            panic!("expected run");
        };
        assert_eq!(command, expected);
        assert_eq!(summary, &["PASS final"]);
    }
    assert_eq!(entries.len(), expected.len());
    eprintln!("large command allocation requests: {large}");
    assert_eq!(large, 0, "allocated the discarded command tail");
}
