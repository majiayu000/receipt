use std::{fs, process::Command};

#[test]
fn audit_keeps_first_record_in_utf8_bom_exports() {
    let home = std::env::temp_dir().join(format!("receipt-cli-bom-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let plain = home.join("plain.jsonl");
    let marked = home.join("marked.jsonl");
    let body = include_str!("../fixtures/honest.jsonl");
    fs::write(&plain, body).unwrap();
    fs::write(&marked, format!("\u{feff}{body}")).unwrap();

    let audit = |path: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(["audit", "--show", "0"])
            .arg(path)
            .current_dir(&home)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    let expected = audit(&plain);
    assert!(expected.status.success(), "{expected:?}");
    assert!(String::from_utf8_lossy(&expected.stdout).contains("would block: 0"));
    let actual = audit(&marked);
    fs::remove_dir_all(&home).unwrap();
    assert!(actual.status.success(), "{actual:?}");
    assert_eq!(actual.stdout, expected.stdout);
    assert_eq!(actual.stderr, expected.stderr);
}
