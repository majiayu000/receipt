use receipt::ledger::{self, Entry, Recorded};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    fs,
};

thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if size == 1024 * std::mem::size_of::<&str>()
            && layout.size() == 512 * std::mem::size_of::<&str>()
        {
            let _ = COUNT.try_with(|count| {
                if let Some(n) = count.get() {
                    count.set(Some(n + 1));
                }
            });
        }
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

#[test]
fn load_avoids_buffering_line_references() {
    let dir = std::env::temp_dir().join(format!("receipt-ledger-load-{}", std::process::id()));
    fs::create_dir_all(dir.join("sessions")).unwrap();
    // This integration binary has only this test, so no concurrent env mutation.
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let path = dir.join("sessions/synthetic.jsonl");
    let entry = serde_json::to_string(&Entry {
        ts: 12,
        tool_use_id: String::new(),
        agent_id: None,
        step: Recorded::Edit { doc_only: false },
    })
    .unwrap();
    let mut body = format!("{entry}\n\n").repeat(1023);
    body.push_str("{\n \n\t\n"); // partial final nonblank record
    fs::write(&path, &body).unwrap();
    COUNT.with(|count| count.set(Some(0)));
    let loaded = ledger::load("synthetic").unwrap().unwrap();
    let growths = COUNT.with(|count| count.replace(None).unwrap());
    assert_eq!(loaded.len(), 1023);
    assert!(loaded
        .iter()
        .all(|e| e.ts == 12 && matches!(e.step, Recorded::Edit { doc_only: false })));
    // Interior invalid records still fail with their nonblank ordinal.
    fs::write(&path, format!("\n{entry}\n\n{{\n{entry}\n")).unwrap();
    let error = ledger::load("synthetic").unwrap_err().to_string();
    assert!(
        error.contains("synthetic.jsonl:2 is not a ledger entry"),
        "{error}"
    );
    fs::write(&path, "\n\t\n").unwrap();
    assert!(ledger::load("synthetic").unwrap().unwrap().is_empty());
    fs::remove_dir_all(dir).unwrap();
    eprintln!("line reference buffer growths: {growths}");
    assert_eq!(growths, 0);
}
