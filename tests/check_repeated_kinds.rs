use receipt::{
    claims::Claim,
    rules::KINDS,
    transcript::{Outcome, Run, Session, Step},
    Checker, Config, Finding,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local! {
    static COUNTS: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    let _ = COUNTS.try_with(|c| {
        if let Some((requests, bytes)) = c.get() {
            c.set(Some((requests + 1, bytes + size)));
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

fn run(command: &str, outcome: Outcome, failures: &[&'static str]) -> Step {
    Step::Run(Run {
        id: String::new(),
        command: command.into(),
        outcome,
        output_failures: failures.to_vec(),
    })
}
fn claim(kind: &'static str, i: usize) -> Claim {
    Claim {
        kind,
        text: format!("synthetic claim {i} ☀ 测试"),
    }
}
fn exact(a: &[Finding], b: &[Finding]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.claim, b.claim);
        assert_eq!(a.verdict, b.verdict);
        assert_eq!(a.detail, b.detail);
        assert_eq!(a.blocks, b.blocks);
        assert_eq!(a.relayed, b.relayed);
    }
}
fn compare(checker: &Checker, session: &Session, claims: &[Claim]) {
    let single: Vec<_> = claims
        .iter()
        .flat_map(|c| checker.check(std::slice::from_ref(c), session))
        .collect();
    exact(&checker.check(claims, session), &single);
}
#[test]
fn repeated_kinds_keep_claim_order_verdicts_and_details() {
    for config in [
        Config::default(),
        toml::from_str(
            "disable=['build','format']\nstale='warn'\n[evidence]\ntest=['custom-test']",
        )
        .unwrap(),
    ] {
        let checker = Checker::new(&config).unwrap();
        let kinds: Vec<_> = KINDS
            .iter()
            .filter(|k| !config.disable.iter().any(|n| n == k.name))
            .map(|k| k.name)
            .collect();
        let claims: Vec<_> = (0..kinds.len() * 4)
            .map(|i| claim(kinds[(i * 5 + i / kinds.len()) % kinds.len()], i))
            .collect();
        for outcome in [
            Outcome::Ok,
            Outcome::Failed(Some(2)),
            Outcome::Failed(None),
            Outcome::NoResult,
            Outcome::Pending,
            Outcome::NotRun,
        ] {
            for flags in 0..16 {
                let mut steps = vec![
                    run(
                        "cargo test; cargo check; cargo clippy; git commit -m demo",
                        outcome.clone(),
                        if flags & 1 != 0 {
                            &["test", "lint"]
                        } else {
                            &[]
                        },
                    ),
                    run(
                        "cargo build; cargo fmt --check; git push",
                        outcome.clone(),
                        &[],
                    ),
                    run("gh pr create; custom-test", outcome.clone(), &[]),
                    Step::Edit {
                        doc_only: flags & 2 != 0,
                    },
                ];
                if flags & 4 != 0 {
                    steps.push(run("local-verification-script", Outcome::Ok, &[]));
                }
                let session = Session {
                    steps,
                    agent_reports: flags & 8 != 0,
                    ..Default::default()
                };
                compare(&checker, &session, &claims);
                compare(&checker, &session, &claims[..1]);
                compare(&checker, &Session::default(), &claims);
                compare(&checker, &session, &[]);
            }
        }
    }
}

#[test]
fn repeated_claims_do_not_reparse_the_same_session_evidence() {
    let checker = Checker::new(&Config::default()).unwrap();
    let mut steps = vec![run("cargo test; cargo build", Outcome::Ok, &[])];
    steps.extend((0..32).map(|i| {
        run(
            &format!("echo fixture-{i}; git status; ls"),
            Outcome::Ok,
            &[],
        )
    }));
    let session = Session {
        steps,
        ..Default::default()
    };
    let claims: Vec<_> = (0..1024)
        .map(|i| claim(if i % 2 == 0 { "test" } else { "build" }, i))
        .collect();
    let single: Vec<_> = claims
        .iter()
        .flat_map(|c| checker.check(std::slice::from_ref(c), &session))
        .collect();
    let _ = checker.check(&claims, &session);
    COUNTS.with(|c| c.set(Some((0, 0))));
    let actual = checker.check(&claims, &session);
    let (requests, bytes) = COUNTS.with(|c| c.replace(None).unwrap());
    exact(&actual, &single);
    eprintln!("1024 repeated claims: {requests} allocation/reallocation requests, {bytes} cumulative requested bytes");
    assert!(
        requests < 8 * claims.len(),
        "session evidence was allocated repeatedly: {requests}"
    );
}
