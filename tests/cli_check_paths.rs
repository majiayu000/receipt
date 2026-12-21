use std::process::Command;

#[test]
fn check_identifies_an_extra_transcript_path() {
    for args in [
        ["check", "first.jsonl", "extra.jsonl", "--"],
        ["check", "--", "first.jsonl", "extra.jsonl"],
        ["check", "first.jsonl", "--", "extra.jsonl"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&out.stderr)
                .contains("check expects one transcript path; unexpected \"extra.jsonl\""),
            "{out:?}"
        );
    }
}
