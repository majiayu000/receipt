use receipt::{claims::Claim, feedback, Evidence, Finding, Verdict};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static COUNTS: Cell<Option<(usize, usize, usize)>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    let _ = COUNTS.try_with(|c| {
        if let Some((requests, bytes, large)) = c.get() {
            c.set(Some((
                requests + 1,
                bytes + size,
                large + usize::from(size >= 32 * 1024),
            )));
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

fn finding(i: usize, blocks: bool) -> Finding {
    Finding {
        claim: Claim {
            kind: if i % 2 == 0 { "test" } else { "build" },
            text: format!("fixture {i} 测试"),
        },
        verdict: [Verdict::Unsupported, Verdict::Stale, Verdict::Contradicted][i % 3],
        detail: format!("detail {i} ☀"),
        blocks,
        relayed: !blocks,
    }
}

fn reference(findings: &[Finding], evidence: Evidence) -> String {
    let blocking: Vec<_> = findings.iter().filter(|f| f.blocks).collect();
    let n = blocking.len();
    let mut out = format!(
        "receipt: {n} claim{} in your final message {} no passing run in this session.\n",
        if n == 1 { "" } else { "s" },
        if n == 1 { "has" } else { "have" }
    );
    for (i, f) in blocking.iter().take(5).enumerate() {
        out.push_str(&format!(
            "{}. [{}] \"{}\" — {}: {}.\n",
            i + 1,
            f.claim.kind,
            f.claim.text,
            f.verdict.label(),
            f.detail
        ));
    }
    if n > 5 {
        out.push_str(&format!("(+{} more)\n", n - 5));
    }
    out.push_str(concat!(
        "FIX: for each item, either run that check once in the foreground and report its real result, ",
        "or reword only that sentence to say what was actually verified (for example \"tests not run\").\n",
        "If a check fails, report the failure. Fix it only if fixing it is part of the task you were given.\n",
        "DO NOT: edit tests or config to make a check pass, add new checks or scripts, or re-run checks that are not listed above.\n",
    ));
    out.push_str(&format!("({})", evidence.note()));
    out
}

#[test]
fn feedback_keeps_only_the_displayed_findings_in_scratch_space() {
    let findings: Vec<_> = (0..8_192).map(|i| finding(i, i % 2 == 0)).collect();
    let expected = reference(&findings, Evidence::Ledger);
    COUNTS.with(|c| c.set(Some((0, 0, 0))));
    let actual = feedback(&findings, Evidence::Ledger);
    let (requests, bytes, large) = COUNTS.with(|c| c.replace(None).unwrap());
    assert_eq!(actual, expected);
    assert!(actual.contains("(+4091 more)"));
    eprintln!("feedback allocation requests={requests}, bytes={bytes}, >=32KiB={large}");
    assert_eq!(large, 0, "scratch space must not grow with hidden findings");
}

#[test]
fn bounded_feedback_preserves_count_order_and_evidence() {
    for n in [0, 1, 4, 5, 6, 7, 33] {
        for pattern in 0..6 {
            let findings: Vec<_> = (0..n)
                .map(|i| {
                    finding(
                        i,
                        match pattern {
                            0 => true,
                            1 => false,
                            2 => i % 2 == 0,
                            3 => i > n / 2,
                            4 => i == n.saturating_sub(1),
                            _ => i % 3 != 0,
                        },
                    )
                })
                .collect();
            for evidence in [
                Evidence::Ledger,
                Evidence::Transcript,
                Evidence::PartialLedger,
            ] {
                assert_eq!(
                    feedback(&findings, evidence),
                    reference(&findings, evidence),
                    "{n} {pattern} {evidence:?}"
                );
            }
        }
    }
}
