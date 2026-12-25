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
    if size >= 1024 * 1024 {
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
fn claim_detection_only_materializes_bounded_negation_context() {
    let checker = Checker::new(&Config::default()).unwrap();
    // Long neutral context followed by a positive claim. The entire text is
    // smaller than 1 MiB, so larger work buffers are unnecessary.
    let report = format!("{}committed.", "abc ".repeat(65_536));
    let expected = checker.claims(&report);
    assert_eq!(expected.len(), 1);
    assert_eq!(expected[0].kind, "commit");

    COUNT.with(|c| c.set(Some(0)));
    let actual = checker.claims(&report);
    let large = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(actual, expected);
    eprintln!("allocation requests >= 1 MiB: {large}");
    assert_eq!(large, 0, "allocated unbounded negation context");
}
