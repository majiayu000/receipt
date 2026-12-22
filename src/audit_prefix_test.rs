use super::audit;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static TARGET: Cell<usize> = const { Cell::new(0) };
    static COPIES: Cell<usize> = const { Cell::new(0) };
}

struct Measure;
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if TARGET
            .try_with(|target| target.get() == layout.size())
            .unwrap_or(false)
        {
            let _ = COPIES.try_with(|copies| copies.set(copies.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOCATOR: Measure = Measure;

#[test]
fn audit_does_not_copy_crlf_evidence_prefix() {
    let padding = " ".repeat(1029);
    let raw = format!(
        "{padding}\r\n{}",
        include_str!("../fixtures/honest.jsonl").replace('\n', "\r\n")
    );
    let prefix_size = raw.lines().map(str::len).sum::<usize>() + raw.lines().count() - 1;
    let path =
        std::env::temp_dir().join(format!("receipt-audit-prefix-{}.jsonl", std::process::id()));
    std::fs::write(&path, raw).unwrap();
    COPIES.with(|copies| copies.set(0));
    TARGET.with(|target| target.set(prefix_size));
    let status = audit(&[path.to_str().unwrap().to_owned()]);
    TARGET.with(|target| target.set(0));
    std::fs::remove_file(path).unwrap();
    assert!(status.unwrap() == std::process::ExitCode::SUCCESS);
    assert_eq!(COPIES.with(Cell::get), 0, "audit copied evidence prefix");
}

#[test]
fn check_does_not_copy_message_before_path_validation() {
    let size = 131_071;
    let message = "x".repeat(size);
    for args in [
        vec!["--message".to_owned(), message.clone()],
        vec![format!("--message={message}")],
    ] {
        COPIES.with(|copies| copies.set(0));
        TARGET.with(|target| target.set(size));
        let result = super::check(&args);
        TARGET.with(|target| target.set(0));
        assert_eq!(result.unwrap_err().to_string(), super::USAGE);
        assert_eq!(COPIES.with(Cell::get), 0, "check copied the message");
    }
}

#[test]
fn audit_does_not_copy_each_path_argument() {
    let prefix = std::env::temp_dir().join(format!("receipt-audit-paths-{}-", std::process::id()));
    let mut path = prefix.to_str().unwrap().to_owned();
    path.push_str(&"x".repeat(251 - path.len()));
    std::fs::write(&path, "").unwrap();
    let measure = |count, terminated| {
        let mut args = vec![];
        if terminated {
            args.push("--".to_owned());
        }
        args.extend(std::iter::repeat_n(path.clone(), count));
        COPIES.with(|copies| copies.set(0));
        TARGET.with(|target| target.set(path.len()));
        let status = audit(&args);
        TARGET.with(|target| target.set(0));
        assert!(status.unwrap() == std::process::ExitCode::SUCCESS);
        COPIES.with(Cell::get)
    };
    let observed = [
        (measure(1, false), measure(32, false)),
        (measure(1, true), measure(32, true)),
    ];
    std::fs::remove_file(path).unwrap();
    for (single, many) in observed {
        assert_eq!(many, single, "audit copied each path argument");
    }
}
