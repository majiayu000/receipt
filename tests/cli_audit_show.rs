use std::process::Command;

#[test]
fn audit_show_diagnoses_missing_value_before_long_option() {
    for option in ["--", "--unknown", "--show=2"] {
        let result = Command::new(env!("CARGO_BIN_EXE_receipt"))
            .args(["audit", "--show", option])
            .output()
            .unwrap();
        assert!(!result.status.success());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains("--show needs a number"), "{stderr}");
    }

    let result = Command::new(env!("CARGO_BIN_EXE_receipt"))
        .args(["audit", "--show", "-1"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains("--show expects a non-negative integer"));
}
