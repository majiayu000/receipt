use receipt::transcript::non_code;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

const SIZE: usize = 131_071;
thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == SIZE {
            let _ = COUNT.try_with(|count| {
                if let Some(n) = count.get() {
                    count.set(Some(n + 1));
                }
            });
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

#[test]
fn path_classification_does_not_copy_path() {
    let path = format!("{}.MD", "X".repeat(SIZE - 3));
    COUNT.with(|count| count.set(Some(0)));
    let result = non_code(&path);
    let copies = COUNT.with(|count| count.replace(None).unwrap());
    assert!(result);
    eprintln!("path-sized allocations: {copies}");
    assert_eq!(copies, 0);
    for (path, expected) in [
        ("é.MARKDOWN", true),
        ("é.RS", false),
        ("é.md.rs", false),
        ("/PRIVATE/TMP/é.RS", true),
        ("/TMP", false),
        ("", false),
        ("é", false),
        ("/VAR/FOLDERS/é.RS", true),
        ("𐐀.MD", true),
    ] {
        assert_eq!(non_code(path), expected, "{path}");
    }
}
