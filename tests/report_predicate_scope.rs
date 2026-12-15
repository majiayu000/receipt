use receipt::{Checker, Config};

#[test]
fn negative_and_provisional_checks_do_not_become_successes() {
    let checker = Checker::new(&Config::default()).unwrap();
    for report in [
        "cargo test did not pass.",
        "pytest didn't pass.",
        "Clippy is not clean.",
        "cargo build will pass tomorrow.",
        "tsc should pass.",
        "cargo fmt might pass.",
        "Ruff check is probably clean.",
    ] {
        assert!(checker.claims(report).is_empty(), "{report}");
    }
}

#[test]
fn affirmative_lint_and_compile_idioms_are_not_lost() {
    let checker = Checker::new(&Config::default()).unwrap();
    for (report, kind) in [
        ("Clippy reports no warnings.", "lint"),
        ("No lint issues.", "lint"),
        ("The library compiles without errors.", "build"),
        ("There are no type errors.", "typecheck"),
        ("cargo test passed.", "test"),
        ("prettier is clean.", "format"),
    ] {
        let result = checker.claims(report);
        assert_eq!(
            result.iter().map(|v| v.kind).collect::<Vec<_>>(),
            [kind],
            "{report}"
        );
        assert_eq!(result[0].text, report);
    }
}

#[test]
fn keep_the_first_real_result_not_the_hypothesis() {
    let checker = Checker::new(&Config::default()).unwrap();
    let result =
        checker.claims("cargo test should pass. cargo test passed. Ruff check did not pass.");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].kind, "test");
    assert_eq!(result[0].text, "cargo test passed.");
}
