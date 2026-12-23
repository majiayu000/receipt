use std::{fs, process::Command};

#[test]
fn audit_counts_media_only_prompts_without_splitting_nonprompts() {
    let home = std::env::temp_dir().join(format!("receipt-media-turns-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let path = home.join("synthetic.jsonl");
    let image = serde_json::json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jNkcAAAAASUVORK5CYII="}});
    let document = serde_json::json!({"type":"document","source":{"type":"text","media_type":"text/plain","data":"Synthetic document."}});
    let text = |s| serde_json::json!({"type":"text","text":s});
    let assistant = |s| serde_json::json!({"type":"assistant","message":{"content":[text(s)]}});
    let prompt = |content| serde_json::json!({"type":"user","message":{"content":content}});
    let rows = [
        assistant("First result."),
        prompt(vec![image.clone()]),
        assistant("Image result."),
        prompt(vec![text(" "), document]),
        assistant("Interim note."),
        serde_json::json!({"type":"user","isMeta":true,"message":{"content":[image.clone()]}}),
        prompt(vec![
            serde_json::json!({"type":"tool_result","tool_use_id":"synthetic","content":[image.clone()]}),
        ]),
        prompt(vec![image.clone(), text("<task-notification>done")]),
        prompt(vec![text(" ")]),
        prompt(vec![]),
        assistant("Document result."),
    ];
    fs::write(&path, rows.map(|row| format!("{row}\n")).concat()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_receipt"))
        .arg("audit")
        .arg(path)
        .current_dir(&home)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("RECEIPT_STATE_DIR", &home)
        .output()
        .unwrap();
    fs::remove_dir_all(home).unwrap();
    assert!(result.status.success(), "{result:?}");
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(stdout.contains("stops: 3, with claims: 0"), "{stdout}");
}
