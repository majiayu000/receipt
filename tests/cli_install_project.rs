use std::process::Command;

#[test]
fn install_reports_missing_project_before_option_without_writing() {
    let dir = std::env::temp_dir().join(format!("receipt-project-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(args)
            .current_dir(&dir)
            .env("HOME", &dir)
            .env("CLAUDE_CONFIG_DIR", dir.join("claude"))
            .env("CODEX_HOME", dir.join("codex"))
            .output()
            .unwrap()
    };
    // Keep the baseline dry run too, so the regression cannot write settings.
    let results = ["--dry-run", "--codex", "--project"]
        .map(|option| run(&["install", "--dry-run", "--project", option]));
    let literal = run(&["install", "--dry-run", "--project", "./--dry-run"]);
    let ordinary = run(&["install", "--codex", "--project", "project", "--dry-run"]);
    assert_eq!(dir.read_dir().unwrap().count(), 0);
    std::fs::remove_dir(&dir).unwrap();
    for result in results {
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("--project needs a directory"));
    }
    assert!(literal.status.success(), "{literal:?}");
    assert!(String::from_utf8_lossy(&literal.stdout).contains(
        std::path::Path::new("./--dry-run")
            .join(".claude/settings.json")
            .to_str()
            .unwrap()
    ));
    assert!(ordinary.status.success(), "{ordinary:?}");
    assert!(String::from_utf8_lossy(&ordinary.stdout).contains(
        std::path::Path::new("project")
            .join(".codex/hooks.json")
            .to_str()
            .unwrap()
    ));
}
