use receipt::transcript::{parse_str, Markers, Step};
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
    if size != 2048 * std::mem::size_of::<&str>() {
        return;
    }
    let _ = COUNT.try_with(|c| {
        if let Some(n) = c.get() {
            c.set(Some(n + 1));
        }
    });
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
fn classify_bash_edits_without_collecting_every_path() {
    let markers = Markers { kinds: vec![] };
    let raw = |command: &str| {
        json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "synthetic", "name": "Bash", "input": {"command": command}}
        ]}})
        .to_string()
    };
    let fixtures = [
        ("sed -i s/a/b/ src/lib.rs".to_owned(), false),
        ("sed -i s/a/b/ guide.md".to_owned(), true),
        ("sed -i s/a/b/".to_owned(), false),
        ("sed -i s/a/b/ guide.md src/lib.rs".to_owned(), false),
        ("sed -i s/a/b/ /tmp/thing.rs notes.md".to_owned(), true),
        (
            format!("sed -i s/a/b/ src/lib.rs {}", "guide.md ".repeat(2047)),
            false,
        ),
        (format!("sed -i s/a/b/ {}", "guide.md ".repeat(2048)), true),
    ];
    for (command, expected) in &fixtures {
        let parsed = parse_str(&raw(command), &markers).unwrap();
        assert!(matches!(parsed.steps[0], Step::Edit {doc_only} if doc_only == *expected));
    }
    for (command, _) in &fixtures[5..] {
        let raw = raw(command);
        COUNT.with(|c| c.set(Some(0)));
        let parsed = parse_str(&raw, &markers).unwrap();
        let count = COUNT.with(|c| c.replace(None).unwrap());
        assert_eq!(parsed.steps.len(), 2);
        eprintln!("path-vector allocations: {count}");
        assert_eq!(count, 0);
    }
}
