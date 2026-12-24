use receipt::{Checker, Config};

#[test]
fn code_fence_delimiters_do_not_expose_example_claims() {
    let checker = Checker::new(&Config::default()).unwrap();
    for report in [
        "Example:\n````markdown\n```\nAll tests pass.\n```\n````",
        "Example:\r\n~~~text\r\nAll tests pass.\r\n~~~",
        "Example:\n~~~\n````\nAll tests pass.",
        "Example:\n~~~text\nAll tests pass.\n~~~",
        "Example:\n````\n```\nAll tests pass.",
        "Example:\n~~~\n```\nAll tests pass.\n```\n~~~",
        "Example:\n```\n``` not a closer\nAll tests pass.\n```",
    ] {
        assert!(checker.claims(report).is_empty(), "{report}");
    }
}

#[test]
fn claims_after_valid_fence_remain_visible() {
    let checker = Checker::new(&Config::default()).unwrap();
    for report in [
        "````markdown\n```\nAll tests pass.\n```\n`````\nThe build succeeds.",
        "  ~~~ text\nAll tests pass.\n   ~~~~  \nThe build succeeds.",
        "```\nAll tests pass.\n```\nThe build succeeds.",
        "Inline ```All tests pass.``` The build succeeds.",
        "Example:\r\n  ````text\r\nAll tests pass.\r\n   ````\t\r\nThe build succeeds.",
        "Example:\n~~~~\n~~~\nAll tests pass.\n~~~~\nThe build succeeds.",
    ] {
        let claims = checker.claims(report);
        assert_eq!(
            claims.iter().map(|c| c.kind).collect::<Vec<_>>(),
            ["build"],
            "{report}"
        );
    }
}
