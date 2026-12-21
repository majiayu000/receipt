use std::process::Command;

#[test]
fn check_identifies_unknown_long_options_without_losing_literal_paths() {
    let check = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .arg("check")
            .args(args)
            .output()
            .unwrap()
    };
    let option = "--receipt-unknown-check-flag.jsonl";
    for (args, diagnostic) in [
        (vec![option], "unknown check option"),
        (vec!["--", option], "read transcript"),
    ] {
        let out = check(&args);
        assert_eq!(out.status.code(), Some(1));
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert!(
            stderr.contains(diagnostic) && stderr.contains(option),
            "{stderr}"
        );
    }
}
