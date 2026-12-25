use receipt::{Checker, Config};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! { static COUNT: Cell<Option<(usize, usize)>> = const { Cell::new(None) }; }
struct Monitor;
fn measure(size: usize) {
    let _ = COUNT.try_with(|c| {
        if let Some((total, relevant)) = c.get() {
            c.set(Some((
                total + size,
                relevant
                    + if (400..=12000).contains(&size) {
                        size
                    } else {
                        0
                    },
            )));
        }
    });
}
unsafe impl GlobalAlloc for Monitor {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        measure(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        measure(n);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Monitor = Monitor;
#[test]
fn evidence_regex_construction() {
    let mut cfg = Config::default();
    let extras = (0..256)
        .map(|i| format!("custom-check-{i:04}"))
        .collect::<Vec<_>>();
    cfg.evidence.insert("test".into(), extras);
    let _ = Checker::new(&cfg).unwrap();
    COUNT.with(|c| c.set(Some((0, 0))));
    let checker = Checker::new(&cfg).unwrap();
    let (total, bytes) = COUNT.with(|c| c.replace(None).unwrap());
    let expected = format!(
        "{}|{}",
        receipt::rules::kind("test").unwrap().evidence,
        cfg.evidence["test"].join("|")
    );
    let mut found = false;
    for (kind, regex, _) in &checker.markers.kinds {
        if *kind == "test" {
            found = true;
            assert_eq!(regex.as_str(), expected);
            for i in 0..256 {
                assert!(regex.is_match(&format!("custom-check-{i:04}")));
            }
            assert!(regex.is_match("cargo test"));
            assert!(!regex.is_match("custom-check-9999"));
        }
    }
    assert!(found);
    eprintln!(
        "whole construction allocation bytes: {total}; allocation bytes (400..12000): {bytes}"
    );
    assert!(bytes < 9_500_000, "{bytes}");
}
