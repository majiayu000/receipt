use std::{fs, process::Command};

#[test]
fn audit_ignores_blank_user_text_as_a_turn_boundary() {
    let home = std::env::temp_dir().join(format!("receipt-blank-turns-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let path = home.join("synthetic.jsonl");
    fs::write(
        &path,
        concat!(
            "{\"type\":\"assistant\",\"message\":{\"content\":\"First note.\"}}\n",
            "{\"type\":\"user\",\"message\":{\"content\":\"  \\t\"}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":\"Second note.\"}}\n",
            "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"  \"}]}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":\"Third note.\"}}\n",
            "{\"type\":\"user\",\"message\":{\"content\":\"A real prompt.\"}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":\"Last note.\"}}\n",
        ),
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_receipt"))
        .arg("audit")
        .arg(path)
        .current_dir(&home)
        .env("HOME", &home)
        .output()
        .unwrap();
    fs::remove_dir_all(&home).unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(
        String::from_utf8_lossy(&result.stdout).contains("stops: 2, with claims: 0"),
        "{result:?}"
    );
}
