use receipt::transcript::codex_command;
use serde_json::{json, Value};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! { static COUNT: Cell<Option<usize>> = const { Cell::new(None) }; }
struct Measure;
fn count(size: usize) {
    if size >= 64 * 1024 {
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
fn oracle(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            if parts.first().is_some_and(|p| p.ends_with("sh"))
                && parts.len() >= 3
                && parts[1].starts_with('-')
            {
                parts[2..].join(" ")
            } else {
                parts.join(" ")
            }
        }
        _ => String::new(),
    }
}
#[test]
fn codex_argv_preserves_filtering_shell_and_empty_arguments() {
    let pool = [
        json!(null),
        json!(7),
        json!({"text":"x"}),
        json!(""),
        json!("bash"),
        json!("-lc"),
        json!("é"),
        json!("🚀"),
    ];
    for a in &pool {
        for b in &pool {
            for c in &pool {
                for d in &pool {
                    let val = json!([a, b, c, d]);
                    assert_eq!(codex_command(Some(&val)), oracle(Some(&val)));
                }
            }
        }
    }
    for v in [
        json!([]),
        json!(["bash", "-lc"]),
        json!("literal"),
        json!({}),
        json!(null),
    ] {
        assert_eq!(codex_command(Some(&v)), oracle(Some(&v)));
    }
    assert_eq!(codex_command(None), "");
}
#[test]
fn no_large_pointer_buffer_for_many_short_arguments() {
    let mut args = vec![json!("/bin/zsh"), json!(null), json!("-lc")];
    args.extend((0..8192).flat_map(|_| [json!("é"), json!(null)]));
    let val = Value::Array(args);
    let expected = oracle(Some(&val));
    assert!(expected.len() < 65536);
    COUNT.with(|c| c.set(Some(0)));
    let actual = codex_command(Some(&val));
    let n = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(actual, expected);
    eprintln!("large allocation/reallocation requests: {n}");
    assert_eq!(n, 0);
}
