use receipt::{
    claims::Claim,
    transcript::{Outcome, Run, Session, Step},
    Checker, Config, Verdict,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {
    static COST: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size >= 65536 {
        let _ = COST.try_with(|c| {
            if let Some((n, b)) = c.get() {
                c.set(Some((n + 1, b + size)));
            }
        });
    }
}
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count(n);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

fn run(command: String, outcome: Outcome) -> Step {
    Step::Run(Run {
        id: String::new(),
        command,
        outcome,
        output_failures: vec![],
    })
}
#[test]
fn opaque_fallback_reuses_executed_segments_for_enabled_rules() {
    let checker = Checker::new(&Config::default()).unwrap();
    let command = format!("local-fixture {}; gh pr create", "x".repeat(131071));
    let session = Session {
        steps: vec![
            run(command, Outcome::Ok),
            run("local-check --fixture".into(), Outcome::Ok),
        ],
        ..Default::default()
    };
    let claim = Claim {
        kind: "test",
        text: "tests pass".into(),
    };
    let expected = checker.check(std::slice::from_ref(&claim), &session);
    assert_eq!(expected[0].verdict, Verdict::Unsupported);
    assert_eq!(expected[0].detail, "no test command ran in this session; an unrecognised command passed after the last edit (step 2)");
    assert!(!expected[0].blocks);
    COST.set(Some((0, 0)));
    let actual = checker.check(&[claim], &session);
    let cost = COST.replace(None).unwrap();
    assert_eq!(actual[0].detail, expected[0].detail);
    assert_eq!(actual[0].verdict, expected[0].verdict);
    assert_eq!(actual[0].blocks, expected[0].blocks);
    assert_eq!(actual[0].relayed, expected[0].relayed);
    eprintln!("opaque fallback large allocation requests/bytes {cost:?}");
    assert!(cost.1 < 1_000_000, "repeated shell parsing: {cost:?}");
}

#[test]
fn opaque_fallback_preserves_verdict_details_and_order() {
    let commands = [
        "git status",
        "local-fixture; gh pr create",
        "mcp__fixture__status",
        "echo local-fixture",
        "local-fixture --verify",
        "timeout 60 local-fixture",
        "local-fixture; custom-check",
        "bash -c 'local-fixture; gh pr create'",
        "git status; local-fixture",
        "",
    ];
    let configs = [
        Config::default(),
        toml::from_str("disable = ['pr']\n[evidence]\nlint = ['custom-check']").unwrap(),
    ];
    for (cfg_index, config) in configs.iter().enumerate() {
        let checker = Checker::new(config).unwrap();
        for (index, command) in commands.iter().enumerate() {
            for (mode, outcome) in [Outcome::Ok, Outcome::Failed(Some(1)), Outcome::Pending]
                .into_iter()
                .enumerate()
            {
                for stale in [false, true] {
                    let mut steps = if stale {
                        vec![
                            run("cargo test".into(), Outcome::Ok),
                            Step::Edit { doc_only: false },
                        ]
                    } else {
                        vec![]
                    };
                    steps.push(run(command.to_string(), outcome.clone()));
                    let session = Session {
                        steps,
                        ..Default::default()
                    };
                    let claim = Claim {
                        kind: "test",
                        text: "tests pass".into(),
                    };
                    let result = checker.check(&[claim], &session);
                    let f = &result[0];
                    let opaque = mode == 0
                        && (matches!(index, 4 | 5 | 8)
                            || (cfg_index == 0 && index == 6)
                            || (cfg_index == 1 && matches!(index, 1 | 7)));
                    let mut detail = if stale {
                        assert_eq!(f.verdict, Verdict::Stale);
                        "`cargo test` passed at step 1, then 1 code edit(s) followed".to_owned()
                    } else {
                        assert_eq!(f.verdict, Verdict::Unsupported);
                        "no test command ran in this session".to_owned()
                    };
                    if opaque {
                        detail.push_str(&format!(
                            "; an unrecognised command passed after the last edit (step {})",
                            if stale { 3 } else { 1 }
                        ));
                    }
                    assert_eq!(f.detail, detail);
                    assert_eq!(f.blocks, !opaque);
                    assert!(!f.relayed);
                    eprintln!(
                        "control {cfg_index}/{index}/{mode}/{stale} {:?} {:?} {} {}",
                        f.verdict, f.detail, f.blocks, f.relayed
                    );
                }
            }
        }
    }
}
