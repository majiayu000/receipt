use std::process::Command;

#[test]
fn user_facing_subcommands_have_standalone_help() {
    for (command, option) in [
        ("check", "--message TEXT"),
        ("audit", "--show N"),
        ("install", "--dry-run"),
    ] {
        for flag in ["-h", "--help"] {
            let output = Command::new(env!("CARGO_BIN_EXE_receipt"))
                .args([command, flag])
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            assert!(output.stderr.is_empty());
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.starts_with(&format!("usage: receipt {command} ")));
            assert!(text.contains(option));
        }
    }
}
