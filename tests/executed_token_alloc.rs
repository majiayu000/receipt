use receipt::transcript::executed;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

const TOKEN_POOL: usize = 4096 * std::mem::size_of::<&str>();
thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size == TOKEN_POOL {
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

#[test]
fn wrapper_detection_does_not_buffer_every_argument() {
    let args = " alpha".repeat(4092);
    let plain = format!("cargo test{args}");
    let wrapped = format!("python3 gate.py cargo test{args}");
    // Warm up the regexes before counting heap requests.
    assert_eq!(executed(&plain), vec![plain.clone()]);
    assert_eq!(executed(&wrapped), vec![plain.clone()]);
    COUNT.with(|c| c.set(Some(0)));
    let direct = executed(&plain);
    let through_wrapper = executed(&wrapped);
    let count = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(direct, vec![plain.clone()]);
    assert_eq!(through_wrapper, vec![plain]);
    eprintln!("large token workspace allocations: {count}");
    assert_eq!(count, 0);
}

#[test]
fn preserves_short_and_nonlauncher_commands() {
    for (input, expected) in [
        ("python3", vec!["python3"]),
        ("python3 a.py", vec!["python3 a.py"]),
        ("python3 a.py echo ok", vec!["python3 a.py echo ok"]),
        ("python3 a.txt cargo test", vec!["python3 a.txt cargo test"]),
        ("node run.js npm test", vec!["npm test"]),
        (
            "python3  检查cargo.py\t cargo test -q",
            vec!["cargo test -q"],
        ),
        (
            "/opt/go/bin/python3 gate.py go test ./...",
            vec!["go test ./..."],
        ),
        ("bun gate.ts bun test", vec!["bun test"]),
        (
            "bash helper.sh cargo test && go test ./...",
            vec!["cargo test", "go test ./..."],
        ),
    ] {
        assert_eq!(executed(input), expected, "{input}");
    }
}
