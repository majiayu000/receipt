use receipt::{
    ledger::{self, Entry, Recorded},
    transcript::{Markers, Outcome, Run, Session, Step},
    Checker, Config,
};
fn run(id: &str, command: &str, outcome: Outcome, failures: &[&'static str]) -> Step {
    Step::Run(Run {
        id: id.into(),
        command: command.into(),
        outcome,
        output_failures: failures.to_vec(),
    })
}
fn entry(id: &str, cmd: &str, outcome: &str, agent: Option<&str>) -> Entry {
    Entry {
        ts: 0,
        tool_use_id: id.into(),
        agent_id: agent.map(str::to_owned),
        step: Recorded::Run {
            command: cmd.into(),
            outcome: outcome.into(),
            exit: Some(12),
            summary: vec!["test result: FAILED. 1 failed".into()],
        },
    }
}
#[test]
fn repeated_fallbacks_keep_latest_id_and_command_semantics() {
    let checker = Checker::new(&Config::default()).unwrap();
    let markers: &Markers = &checker.markers;
    let mut transcript = Session {
        steps: vec![
            run("duplicate", "cargo build", Outcome::Ok, &["build"]),
            run(
                "duplicate",
                "cargo test",
                Outcome::Failed(Some(7)),
                &["lint"],
            ),
            run("placeholder", "cargo test", Outcome::Pending, &[]),
            run("", "cargo test", Outcome::Ok, &["lint"]),
            run("noreply", "git status", Outcome::NoResult, &[]),
            run("denied", "cargo build", Outcome::NotRun, &[]),
            run("", "", Outcome::Failed(None), &["build"]),
        ],
        last_text: "final response".into(),
        agent_reports: true,
    };
    // Make searching the oldest matching ID and absent ID expensive enough
    // that the indexed and scan paths both execute in the batch.
    for i in 0..512 {
        transcript.steps.push(if i % 5 == 0 {
            Step::Edit { doc_only: true }
        } else {
            run("recent", "unrelated fixture", Outcome::Ok, &[])
        });
    }
    let e = [
        entry("duplicate", "cargo test", "unknown", Some("a")),
        entry("missing", "cargo test", "pending", Some("a")),
        entry("", "cargo test", "unknown", None),
        entry("placeholder", "cargo test", "unknown", Some("a")),
        entry("noreply", "cargo test", "pending", None),
        entry("denied", "cargo build", "unknown", Some("a")),
        entry("", "", "unknown", None),
        entry("missing", "missing", "unknown", Some("a")),
        entry("duplicate", "cargo test", "ok", Some("a")),
        entry("duplicate", "cargo test", "failed", None),
        Entry {
            ts: 0,
            tool_use_id: String::new(),
            agent_id: Some("a".into()),
            step: Recorded::Edit { doc_only: false },
        },
    ];
    let entries: Vec<_> = (0..128).flat_map(|_| e.clone()).collect();
    for agent in [None, Some("a"), Some("absent")] {
        // Independent singleton-path reference (does not build an index).
        let expected: Vec<_> = entries
            .iter()
            .flat_map(|entry| {
                ledger::session(std::slice::from_ref(entry), agent, &transcript, markers).steps
            })
            .collect();
        let actual = ledger::session(&entries, agent, &transcript, markers);
        assert_eq!(format!("{:?}", actual.steps), format!("{expected:?}"));
        assert_eq!(actual.last_text, transcript.last_text);
        assert!(actual.agent_reports);
    }
    let got = ledger::session(&e, None, &transcript, markers);
    let outcomes: Vec<_> = got
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Run(r) => Some(r.outcome.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        outcomes,
        vec![
            Outcome::Failed(Some(7)),
            Outcome::Ok,
            Outcome::Ok,
            Outcome::NoResult,
            Outcome::Pending,
            Outcome::NotRun,
            Outcome::Failed(None),
            Outcome::NoResult,
            Outcome::Ok,
            Outcome::Failed(Some(12))
        ]
    );
}
