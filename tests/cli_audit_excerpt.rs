use std::{fs, process::Command};

#[test]
fn audit_displays_the_first_hundred_unicode_scalars_without_changing_totals() {
    let home = std::env::temp_dir().join(format!("receipt-audit-text-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let path = home.join("synthetic.jsonl");
    let short = "Tests pass ✓".to_owned();
    let long = format!("Tests pass {}", "🧪é界".repeat(50));
    let data = [
        serde_json::json!({"type":"assistant","message":{"content":short}}),
        serde_json::json!({"type":"user","message":{"content":"Continue."}}),
        serde_json::json!({"type":"assistant","message":{"content":long}}),
    ];
    let raw = data.map(|record| format!("{record}\n")).concat();
    fs::write(&path, raw).unwrap();
    let run = |show| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(["audit", "--show", show])
            .arg(&path)
            .current_dir(&home)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .output()
            .unwrap()
    };
    let shown = run("2");
    let hidden = run("0");
    fs::remove_dir_all(home).unwrap();
    assert!(shown.status.success() && hidden.status.success());
    assert_eq!(shown.stderr, hidden.stderr);
    let shown = String::from_utf8(shown.stdout).unwrap();
    let hidden = String::from_utf8(hidden.stdout).unwrap();
    assert!(shown.contains(&format!("{}:1", path.display())));
    assert!(shown.contains(&format!("{}:3", path.display())));
    assert!(shown.contains(&format!("\"{short}\" —")));
    let prefix: String = long.chars().take(100).collect();
    assert!(shown.contains(&format!("\"{prefix}\" —")), "{shown}");
    assert!(hidden.contains("stops: 2, with claims: 2, would block: 2"));
    assert!(shown.ends_with(&hidden));
}
