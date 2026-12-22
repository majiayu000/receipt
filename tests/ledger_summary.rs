use receipt::ledger::{self, Entry, Recorded};
use receipt::transcript::{Markers, Outcome, Session, Step};
use regex::Regex;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

const SIZE: usize = 131071;
thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size == SIZE {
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
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

fn entry(summary: Vec<String>) -> Entry {
    Entry {
        ts: 1,
        tool_use_id: "x".into(),
        agent_id: None,
        step: Recorded::Run {
            command: "cargo test".into(),
            outcome: "ok".into(),
            exit: Some(0),
            summary,
        },
    }
}

#[test]
fn single_summary_line_is_not_copied() {
    let markers = Markers {
        kinds: vec![
            (
                "test",
                Regex::new("cargo test").unwrap(),
                Some(Regex::new("failed$").unwrap()),
            ),
            (
                "cross",
                Regex::new("cargo test").unwrap(),
                Some(Regex::new("first\nfailed").unwrap()),
            ),
        ],
    };
    let entries = [
        entry(vec![format!("{}failed", "x".repeat(SIZE - 6))]),
        entry(vec!["first".into(), "failed".into()]),
        entry(vec![]),
        entry(vec![String::new()]),
    ];
    // Warm up every marker and command tokenizer before counting.
    let _ = ledger::session(&entries, None, &Session::default(), &markers);
    COUNT.with(|c| c.set(Some(0)));
    let projected = ledger::session(&entries, None, &Session::default(), &markers);
    let count = COUNT.with(|c| c.replace(None).unwrap());
    let expected: [&[&str]; 4] = [&["test"], &["test", "cross"], &[], &[]];
    for (step, expected) in projected.steps.iter().zip(expected) {
        let Step::Run(run) = step else {
            panic!("expected run")
        };
        assert_eq!(run.outcome, Outcome::Ok);
        assert_eq!(run.output_failures, expected);
    }
    assert_eq!(projected.steps.len(), 4);
    eprintln!("large summary copies: {count}");
    assert_eq!(count, 0);
}
