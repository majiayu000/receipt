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
