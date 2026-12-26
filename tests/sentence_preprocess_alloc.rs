use receipt::claims::sentences;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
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

#[test]
fn no_backticks_does_not_copy_entire_report() {
    let line = format!("{}。\n", "中abc ".repeat(30));
    let report = line.repeat(1024);
    let expected = sentences(&report);
    assert_eq!(expected.len(), 1024);
    assert!(expected.iter().all(|x| x == line.trim()));
    COUNT.with(|c| c.set(Some(0)));
    let actual = sentences(&report);
    let large = COUNT.with(|c| c.replace(None).unwrap());
    assert_eq!(actual, expected);
    eprintln!("allocation requests >= 64 KiB: {large}");
    assert_eq!(large, 0, "unnecessary full preprocessing copy");
}

#[test]
fn preprocessing_retains_existing_fence_quote_and_inline_backtick_behavior() {
    let cases = [
        (
            "cargo `test` passed. 已提交。",
            vec!["cargo test passed.", "已提交。"],
        ),
        (
            "before.\n~~~sh\ncargo test passed.\n~~~\nafter.",
            vec!["before.", "after."],
        ),
        ("a \"tests passed\" done.", vec!["a   done."]),
        ("a 「测试通过」 done.", vec!["a   done."]),
        (
            "hello `x.rs` v1.2. done.",
            vec!["hello x.rs v1.2.", "done."],
        ),
        (
            "12 passed; 0 failed. end.",
            vec!["12 passed; 0 failed.", "end."],
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(sentences(input), expected, "{input}");
    }
}
