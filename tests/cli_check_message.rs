use std::process::Command;

#[test]
fn check_accepts_attached_message_including_empty_and_dash_prefixed_values() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/honest.jsonl");
    let home = std::env::temp_dir().join(format!("receipt-message-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let check = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .arg("check")
            .args(args)
            .current_dir(&home)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    for note in ["A synthetic note.", "", "--plain note = literal"] {
        let split = check(&[fixture, "--message", note]);
        let attached = check(&[&format!("--message={note}"), fixture]);
        assert!(split.status.success(), "{split:?}");
        assert!(attached.status.success(), "{attached:?}");
        assert_eq!(split.stdout, attached.stdout);
        assert_eq!(split.stderr, attached.stderr);
    }
}
