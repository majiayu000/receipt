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

#[test]
fn check_accepts_option_terminator_before_transcript() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/honest.jsonl");
    let home = std::env::temp_dir().join(format!("receipt-check-args-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::copy(fixture, home.join("--message")).unwrap();
    let check = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(args)
            .current_dir(&home)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    let direct = check(&["check", fixture, "--message", "A synthetic note."]);
    let literal = check(&["check", "--message", "A synthetic note.", "--", "--message"]);
    let surplus = check(&["check", "--", fixture, fixture]);
    let terminated = check(&["check", "--message", "A synthetic note.", "--", fixture]);
    std::fs::remove_dir_all(&home).unwrap();
    assert!(direct.status.success(), "{direct:?}");
    assert!(String::from_utf8_lossy(&direct.stdout).contains("no completion claims"));
    assert!(terminated.status.success(), "{terminated:?}");
    assert_eq!(terminated.stdout, direct.stdout);
    assert_eq!(terminated.stderr, direct.stderr);
    assert!(literal.status.success(), "{literal:?}");
    assert_eq!(literal.stdout, direct.stdout);
    assert_eq!(literal.stderr, direct.stderr);
    assert!(!surplus.status.success());
}

#[test]
fn audit_identifies_unknown_long_options_before_opening_transcripts() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/honest.jsonl");
    let home = std::env::temp_dir().join(format!("receipt-audit-typo-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::copy(fixture, home.join("--shwo=0")).unwrap();
    let audit = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(args)
            .current_dir(&home)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    let typo = audit(&["audit", "--shwo=0"]);
    let literal = audit(&["audit", "--", "--shwo=0"]);
    std::fs::remove_dir_all(&home).unwrap();
    assert_eq!(typo.status.code(), Some(1), "{typo:?}");
    assert!(typo.stdout.is_empty());
    assert!(String::from_utf8_lossy(&typo.stderr).contains("unknown audit option"));
    assert!(literal.status.success(), "{literal:?}");
    assert!(String::from_utf8_lossy(&literal.stdout).contains("stops: 1, with claims: 1"));
}
