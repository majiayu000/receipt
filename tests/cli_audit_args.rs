use std::process::Command;

#[test]
fn audit_accepts_option_terminator_before_transcripts() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/honest.jsonl");
    let audit = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(args)
            .output()
            .unwrap()
    };
    let direct = audit(&["audit", "--show", "0", fixture]);
    assert!(direct.status.success(), "{direct:?}");
    assert!(String::from_utf8_lossy(&direct.stdout).contains("stops: 1, with claims: 1"));
    let terminated = audit(&["audit", "--show", "0", "--", fixture]);
    assert!(terminated.status.success(), "{terminated:?}");
    assert_eq!(terminated.stdout, direct.stdout);
    assert_eq!(terminated.stderr, direct.stderr);
}

#[test]
fn audit_identifies_invalid_show_limit() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/honest.jsonl");
    let audit = |value: &str| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(["audit", "--show", value, fixture])
            .output()
            .unwrap()
    };
    for invalid in ["many", "-1", "999999999999999999999999999999999999999999"] {
        let result = audit(invalid);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(&format!(
                "--show expects a non-negative integer, got {invalid:?}"
            )),
            "{result:?}"
        );
    }
    assert!(audit("0").status.success());
}
