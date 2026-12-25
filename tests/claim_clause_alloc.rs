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
    if size >= 32 * 1024 {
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
fn claim_detection_streams_clause_slices_without_an_index_vector() {
    let checker = Checker::new(&Config::default()).unwrap();
    // The text is below 32 KiB; only a collected index of clause slices
    // would require an intermediate allocation of that size.
    let report = format!("{}committed.", "abc, ".repeat(2_048));
    let expected = checker.claims("committed.");
    assert_eq!(expected.len(), 1);
    assert_eq!(expected[0].kind, "commit");
    assert_eq!(checker.claims(&report), expected);

    COUNT.with(|c| c.set(Some(0)));
    let actual = checker.claims(&report);
    let large = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(actual, expected);
    eprintln!("allocation requests >= 32 KiB: {large}");
    assert_eq!(large, 0, "collected clause slice index");
}

#[test]
fn streamed_clauses_preserve_order_and_negated_list_boundaries() {
    let checker = Checker::new(&Config::default()).unwrap();
    for (report, expected) in [
        ("    , committed, , ,", vec!["commit"]),
        ("committed, but tests pass.", vec!["commit", "test"]),
        ("I haven't run the tests, or made a commit.", vec![]),
        ("Tests pass, tests pass, committed.", vec!["test", "commit"]),
        ("已提交， 然后测试通过。", vec!["commit", "test"]),
    ] {
        let claims = checker.claims(report);
        assert_eq!(
            claims.iter().map(|c| c.kind).collect::<Vec<_>>(),
            expected,
            "{report}"
        );
    }
}
