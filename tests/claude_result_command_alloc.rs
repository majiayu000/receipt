use receipt::transcript::{parse_str, Markers, Outcome, Step};
use regex::Regex;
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

fn call(command: &str) -> String {
    json!({"type":"assistant","message":{"content":[{"type":"tool_use","id":"synthetic","name":"Bash","input":{"command":command}}]}}).to_string()
}
fn result(content: &str, is_error: bool, interrupted: bool) -> String {
    json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"synthetic","content":content,"is_error":is_error}]},"toolUseResult":{"interrupted":interrupted}}).to_string()
}

#[test]
fn result_does_not_copy_full_saved_command() {
    let command = format!("cargo test {}", "é🚀".repeat(65536));
    let pending = call(&command);
    let completed = format!("{pending}\n{}", result("ok", false, false));
    let markers = Markers { kinds: vec![] };
    parse_str(&completed, &markers).unwrap(); // Warm regex machinery.
    let measure = |raw: &str| {
        COUNT.with(|c| c.set(Some(0)));
        let session = parse_str(raw, &markers).unwrap();
        let count = COUNT.with(|c| c.replace(None).unwrap());
        (session, count)
    };
    let (before, pending_allocs) = measure(&pending);
    let (after, completed_allocs) = measure(&completed);
    assert!(
        matches!(&before.steps[..], [Step::Run(r)] if r.command == command && r.outcome == Outcome::NoResult)
    );
    assert!(
        matches!(&after.steps[..], [Step::Run(r)] if r.command == command && r.outcome == Outcome::Ok)
    );
    eprintln!("large allocations: pending={pending_allocs}, completed={completed_allocs}");
    assert_eq!(
        pending_allocs, completed_allocs,
        "result processing copied saved command"
    );
}

#[test]
fn result_outcomes_and_failure_markers_remain_exact() {
    let markers = Markers {
        kinds: vec![(
            "test",
            Regex::new("cargo test").unwrap(),
            Some(Regex::new("FAIL").unwrap()),
        )],
    };
    for (output, error, interrupted, outcome, failures) in [
        ("ok", false, false, Outcome::Ok, false),
        ("FAIL", false, false, Outcome::Ok, true),
        (
            "Exit code 5\nFAIL",
            true,
            false,
            Outcome::Failed(Some(5)),
            true,
        ),
        ("blocked", true, false, Outcome::NotRun, false),
        ("FAIL", false, true, Outcome::Failed(None), true),
        (
            "running in background with ID abc",
            false,
            false,
            Outcome::Pending,
            false,
        ),
    ] {
        let raw = format!(
            "{}\n{}",
            call("cargo test --locked"),
            result(output, error, interrupted)
        );
        let session = parse_str(&raw, &markers).unwrap();
        let [Step::Run(run)] = &session.steps[..] else {
            panic!("expected one run")
        };
        assert_eq!(run.id, "synthetic");
        assert_eq!(run.command, "cargo test --locked");
        assert_eq!(run.outcome, outcome);
        assert_eq!(
            run.output_failures,
            if failures { vec!["test"] } else { vec![] }
        );
    }
}
