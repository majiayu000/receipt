use std::process::Command;

#[test]
fn attached_audit_show_limit_matches_separate_value() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/honest.jsonl");
    let audit = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .arg("audit")
            .args(args)
            .output()
            .unwrap()
    };
    let separate = audit(&["--show", "0", path]);
    assert!(separate.status.success(), "{separate:?}");
    let attached = audit(&["--show=0", path]);
    assert!(attached.status.success(), "{attached:?}");
    assert_eq!(attached.stdout, separate.stdout);
    assert_eq!(attached.stderr, separate.stderr);
    for invalid in ["", "-1", "many"] {
        let got = audit(&[&format!("--show={invalid}"), path]);
        assert_eq!(got.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&got.stderr).contains("--show expects a non-negative integer")
        );
    }
}
