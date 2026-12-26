use receipt::{Checker, Config};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size == std::mem::size_of::<&str>() * 4 {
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
fn enumerated_results_are_streamed_into_the_claims() {
    let checker = Checker::new(&Config::default()).unwrap();
    let sentence = "格式、严格 Clippy、release 测试编译均通过。";
    let expected = checker.claims(sentence);
    assert_eq!(
        expected.iter().map(|c| c.kind).collect::<Vec<_>>(),
        ["format", "lint", "build"]
    );
    let report = sentence.repeat(512);
    assert_eq!(checker.claims(&report), expected);
    COUNT.with(|c| c.set(Some(0)));
    let actual = checker.claims(&report);
    let count = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(actual, expected);
    eprintln!("requests of four borrowed strings: {count}");
    assert!(count < 512, "one item vector was allocated per clause");
}
