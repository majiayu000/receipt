use super::audit;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static TARGET: Cell<usize> = const { Cell::new(0) };
    static COPIES: Cell<usize> = const { Cell::new(0) };
    static COUNT_REALLOCS: Cell<bool> = const { Cell::new(false) };
    static COUNTS: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static REALLOCS: Cell<usize> = const { Cell::new(0) };
}

struct Measure;
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNTS.try_with(|c| {
            if let Some((requests, bytes)) = c.get() {
                c.set(Some((requests + 1, bytes + layout.size())));
            }
        });
        if TARGET
            .try_with(|target| target.get() == layout.size())
            .unwrap_or(false)
        {
            let _ = COPIES.try_with(|copies| copies.set(copies.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if COUNT_REALLOCS.try_with(Cell::get).unwrap_or(false) {
            let _ = REALLOCS.try_with(|count| count.set(count.get() + 1));
        }
        // Match the default GlobalAlloc realloc accounting used by existing tests.
        let new_layout = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        let dst = unsafe { self.alloc(new_layout) };
        if !dst.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(ptr, dst, layout.size().min(size));
                self.dealloc(ptr, layout);
            }
        }
        dst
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

#[test]
fn audit_listing_does_not_grow_display_strings() {
    // Rust's test output capture can grow its own buffer during the measured
    // call. Run the measurement in a fresh test process without that capture.
    const CHILD: &str = "RECEIPT_AUDIT_EXCERPT_MEASURE";
    if std::env::var_os(CHILD).is_none() {
        let home =
            std::env::temp_dir().join(format!("receipt-audit-measure-home-{}", std::process::id()));
        std::fs::create_dir(&home).unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "audit_prefix_test::audit_listing_does_not_grow_display_strings",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .current_dir(&home)
            .output()
            .unwrap();
        std::fs::remove_dir_all(home).unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    let path = std::env::temp_dir().join(format!(
        "receipt-audit-excerpt-{}.jsonl",
        std::process::id()
    ));
    let text = format!("Tests pass {}", "x".repeat(130));
    let record = serde_json::json!({"type":"assistant","message":{"content":text}});
    std::fs::write(&path, format!("{record}\n")).unwrap();
    let measure = |show: &str| {
        let args = [
            "--show".to_owned(),
            show.to_owned(),
            path.to_str().unwrap().to_owned(),
        ];
        REALLOCS.with(|count| count.set(0));
        COUNT_REALLOCS.with(|count| count.set(true));
        let result = audit(&args);
        COUNT_REALLOCS.with(|count| count.set(false));
        assert!(result.unwrap() == std::process::ExitCode::SUCCESS);
        REALLOCS.with(Cell::get)
    };
    // Initialize regex and output internals before measuring either path.
    measure("0");
    measure("1");
    let hidden = measure("0");
    let shown = measure("1");
    std::fs::remove_file(path).unwrap();
    eprintln!("audit display reallocations: hidden={hidden}, shown={shown}");
    assert_eq!(shown, hidden, "audit grew display strings");
}

fn warning_findings(n: usize) -> Vec<receipt::Finding> {
    use receipt::{claims::Claim, Finding, Verdict};
    (0..n)
        .map(|i| Finding {
            claim: Claim {
                kind: ["test", "build", "commit", "lint"][i % 4],
                text: format!("synthetic claim {i}"),
            },
            verdict: [
                Verdict::Supported,
                Verdict::Stale,
                Verdict::Contradicted,
                Verdict::Unsupported,
                Verdict::Supported,
            ][i % 5],
            detail: String::from("fixture detail"),
            blocks: i % 3 != 0,
            relayed: i % 3 == 0,
        })
        .collect()
}

fn expected_warning(findings: &[receipt::Finding], continued: bool) -> String {
    let lead = if continued {
        "still unverified"
    } else {
        "unverified"
    };
    let kinds: Vec<String> = findings
        .iter()
        .filter(|f| f.verdict != receipt::Verdict::Supported)
        .map(|f| format!("{} ({})", f.claim.kind, f.verdict.label()))
        .collect();
    format!("receipt: {lead}: {}", kinds.join(", "))
}

#[test]
fn warning_does_not_allocate_per_missing_finding() {
    let findings = warning_findings(8192);
    for continued in [false, true] {
        let expected = expected_warning(&findings, continued);
        COUNTS.with(|c| c.set(Some((0, 0))));
        let actual = super::warning_text(&findings, continued);
        let (requests, bytes) = COUNTS.with(|c| c.replace(None).unwrap());
        assert_eq!(actual, expected);
        eprintln!(
            "warning: output {} bytes, {requests} requests, {bytes} requested bytes",
            actual.len()
        );
        assert_eq!((requests, bytes), (1, actual.len()));
    }
}

#[test]
fn warning_preserves_all_non_supported_findings_in_order() {
    for n in [0, 1, 2, 3, 5, 6, 21, 1024] {
        let findings = warning_findings(n);
        for continued in [false, true] {
            assert_eq!(
                super::warning_text(&findings, continued),
                expected_warning(&findings, continued)
            );
        }
    }
}

#[test]
fn audit_listing_retains_only_displayed_bytes() {
    let findings: Vec<_> = (0..512)
        .map(|i| receipt::Finding {
            claim: receipt::claims::Claim {
                kind: "test",
                text: format!("{i:04}{}", "🧪é界".repeat(4096)),
            },
            verdict: receipt::Verdict::Unsupported,
            detail: format!("detail {i}"),
            blocks: i % 8 == 0,
            relayed: false,
        })
        .collect();
    let expected: Vec<_> = findings
        .iter()
        .filter(|f| f.blocks)
        .map(|f| {
            (
                f.claim.kind,
                f.claim.text.chars().take(100).collect::<String>(),
                f.verdict,
                f.detail.clone(),
            )
        })
        .collect();
    let retained = super::audit_listing(findings);
    let actual: Vec<_> = retained
        .iter()
        .filter(|f| f.blocks)
        .map(|f| {
            (
                f.claim.kind,
                f.claim.text.chars().take(100).collect::<String>(),
                f.verdict,
                f.detail.clone(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
    let bytes = retained.capacity() * std::mem::size_of::<receipt::Finding>()
        + retained
            .iter()
            .map(|f| f.claim.text.capacity() + f.detail.capacity())
            .sum::<usize>();
    eprintln!(
        "retained audit display rows={} bytes={bytes}",
        retained.len()
    );
    assert_eq!(retained.len(), 64);
    assert!(bytes < 40_000);
}
