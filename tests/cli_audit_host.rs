use std::{fs, process::Command};

#[test]
fn audit_distinguishes_nested_payloads_from_codex_envelopes() {
    let home = std::env::temp_dir().join(format!("receipt-audit-host-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let claude = home.join("claude.jsonl");
    fs::write(&claude, concat!(
        "{\"type\":\"metadata\",\"payload\":null}\n",
        "{\"type\":\"user\",\"message\":{\"content\":\"Prepare a note.\"}}\n",
        "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"id\":\"synthetic\",\"name\":\"mcp__notes__preview\",\"input\":{\"payload\":{\"title\":\"Draft\"}}}]}}\n",
        "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"tool_result\",\"tool_use_id\":\"synthetic\",\"content\":\"Preview\"}]}}\n",
        "{\"type\":\"assistant\",\"message\":{\"content\":\"Here is a draft.\"}}\n",
        "{\"type\":\"metadata\",\"payload\":{\"title\":\"Draft metadata\"}}\n",
        "{\"type\":\"user\",\"message\":{\"content\":\"Shorter, please.\"}}\n",
        "{\"type\":\"assistant\",\"message\":{\"content\":\"A shorter draft.\"}}\n",
    )).unwrap();
    let codex = home.join("codex.jsonl");
    fs::write(&codex, concat!(
        "\n\n\n\n\n\n",
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"synthetic\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\",\"last_agent_message\":\"First draft.\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\",\"last_agent_message\":\"Second draft.\"}}\n",
    )).unwrap();
    let plain = home.join("plain.jsonl");
    fs::write(&plain, fs::read_to_string(&codex).unwrap().trim_start()).unwrap();
    let legacy = home.join("legacy.jsonl");
    fs::write(
        &legacy,
        concat!(
            "{\"payload\":{\"type\":\"task_complete\",\"last_agent_message\":\"First draft.\"}}\n",
            "{\"payload\":{\"type\":\"task_complete\",\"last_agent_message\":\"Second draft.\"}}\n",
        ),
    )
    .unwrap();
    let results = [&claude, &codex, &plain, &legacy].map(|path| {
        Command::new(env!("CARGO_BIN_EXE_receipt"))
            .arg("audit")
            .arg(path)
            .current_dir(&home)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env("RECEIPT_STATE_DIR", &home)
            .output()
            .unwrap()
    });
    fs::remove_dir_all(&home).unwrap();
    let outputs = results.map(|result| {
        assert!(result.status.success(), "{result:?}");
        String::from_utf8(result.stdout).unwrap()
    });
    assert!(
        outputs
            .iter()
            .all(|s| s.contains("stops: 2, with claims: 0")),
        "{outputs:?}"
    );
}
