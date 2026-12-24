use receipt::ledger::{self, Entry, Recorded};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    fs,
    io::{BufWriter, Write},
};

thread_local! {
    static MAX: Cell<Option<usize>> = const { Cell::new(None) };
}
struct Measure;
fn measure(size: usize) {
    let _ = MAX.try_with(|max| {
        if let Some(previous) = max.get() {
            max.set(Some(previous.max(size)));
        }
    });
}
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        measure(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        measure(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        measure(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

// This integration binary has one test, so no concurrent env mutation.
#[test]
fn load_does_not_allocate_the_whole_ledger_again() {
    let dir = std::env::temp_dir().join(format!("receipt-ledger-stream-{}", std::process::id()));
    fs::create_dir_all(dir.join("sessions")).unwrap();
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let path = dir.join("sessions/synthetic.jsonl");
    let command = format!("echo {}", "x".repeat(2048));
    let entry = serde_json::to_string(&Entry {
        ts: 1,
        tool_use_id: "fixture".into(),
        agent_id: None,
        step: Recorded::Run {
            command: command.clone(),
            outcome: "ok".into(),
            exit: Some(0),
            summary: vec!["completed".into()],
        },
    })
    .unwrap();
    let mut output = BufWriter::new(fs::File::create(&path).unwrap());
    for _ in 0..4096 {
        write!(output, "{entry}\r\n\n").unwrap();
    }
    write!(output, "{{\r\n \t\n").unwrap();
    output.flush().unwrap();
    drop(output);
    let bytes = path.metadata().unwrap().len();
    assert!(bytes > 8 * 1024 * 1024);
    MAX.with(|max| max.set(Some(0)));
    let entries = ledger::load("synthetic").unwrap().unwrap();
    let maximum = MAX.with(|max| max.replace(None).unwrap());
    assert_eq!(entries.len(), 4096);
    for e in entries {
        assert_eq!(e.tool_use_id, "fixture");
        assert!(
            matches!(e.step, Recorded::Run { command: c, outcome: o, exit: Some(0), summary } if c == command && o == "ok" && summary == ["completed"])
        );
    }
    eprintln!("ledger bytes: {bytes}, largest requested allocation: {maximum}");

    // Existing controls: a valid last line without a newline is still loaded;
    // any earlier invalid nonblank record is reported with its ordinal.
    fs::write(&path, format!("\n{entry}\r\n\n{entry}")).unwrap();
    assert_eq!(ledger::load("synthetic").unwrap().unwrap().len(), 2);
    fs::write(&path, format!("\n{entry}\r\n\n{{\n \t\n{entry}\r\n")).unwrap();
    let error = ledger::load("synthetic").unwrap_err().to_string();
    assert!(
        error.contains("synthetic.jsonl:2 is not a ledger entry"),
        "{error}"
    );
    // A later invalid UTF-8 read still supersedes an earlier JSON parse error,
    // just as when the entire file was decoded before parsing.
    fs::write(&path, b"{\n{}\n\xff\n").unwrap();
    let error = ledger::load("synthetic").unwrap_err().to_string();
    assert!(error.starts_with("read "), "{error}");
    fs::remove_dir_all(&dir).unwrap();
    assert!(maximum <= 1024 * 1024, "load allocated {maximum} bytes");
}
