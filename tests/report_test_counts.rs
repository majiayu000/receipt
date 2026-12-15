use receipt::{Checker, Config};

#[test]
fn mixed_rust_test_counters_stay_in_one_report() {
    let checker = Checker::new(&Config::default()).unwrap();
    for report in [
        "test result: FAILED. 12 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out.",
        "2 failed; 1 ignored; 12 passed.",
        "4 tests passed; 3 skipped; 1 failed.",
        "4 passed；2 failed。",
    ] {
        assert!(checker.claims(report).is_empty(), "{report}");
    }
}

#[test]
fn only_adjacent_counters_share_a_failure_veto() {
    let checker = Checker::new(&Config::default()).unwrap();
    let success = "12 passed; 0 failed; 1 ignored.";
    let claims = checker.claims(success);
    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].kind, "test");
    assert_eq!(claims[0].text, success);
    for (report, expected) in [
        ("2 failed; 12 passed; the build succeeds.", vec!["build"]),
        ("2 failed; the local tests passed.", vec!["test"]),
        ("Tests pass; 2 failed uploads.", vec!["test"]),
        ("1 failed. 7 passed.", vec!["test"]),
        ("编译通过；单测通过。", vec!["build", "test"]),
    ] {
        assert_eq!(
            checker
                .claims(report)
                .iter()
                .map(|v| v.kind)
                .collect::<Vec<_>>(),
            expected,
            "{report}"
        );
    }
}
