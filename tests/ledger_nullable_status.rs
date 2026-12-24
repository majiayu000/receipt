use receipt::ledger::{self, Recorded};
use serde_json::json;

#[test]
fn nullable_response_fields_do_not_invent_background_or_success() {
    let dir = std::env::temp_dir().join(format!("receipt-status-{}", std::process::id()));
    std::env::set_var("RECEIPT_STATE_DIR", &dir);
    let cases = [
        (
            json!({"backgroundTaskId": null, "exit_code": 0, "stdout": "PASS final"}),
            "ok",
            Some(0),
        ),
        (
            json!({"backgroundTaskId": null, "exitCode": 3, "stdout": ""}),
            "failed",
            Some(3),
        ),
        (json!({"stdout": null}), "unknown", None),
        (
            json!({"stdout": null, "output": "Exit code 7"}),
            "failed",
            Some(7),
        ),
        (
            json!({"stdout": "", "backgroundTaskId": null}),
            "ok",
            Some(0),
        ),
        (
            json!({"stdout": "", "backgroundTaskId": "task-id", "exit_code": 0}),
            "pending",
            None,
        ),
        (json!({"stdout": null, "exit_code": 0}), "ok", Some(0)),
        (
            json!({"stdout": "", "interrupted": true, "backgroundTaskId": null}),
            "failed",
            None,
        ),
    ];
    for (response, _, _) in &cases {
        ledger::record(&json!({
            "session_id": "synthetic",
            "tool_name": "Bash",
            "tool_input": {"command": "cargo test"},
            "tool_response": response
        }))
        .unwrap();
    }
    let recorded = ledger::load("synthetic").unwrap().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(recorded.len(), cases.len());
    let mut errors = Vec::new();
    for (i, (entry, (_, expected, expected_exit))) in recorded.iter().zip(cases).enumerate() {
        let Recorded::Run { outcome, exit, .. } = &entry.step else {
            panic!("not a run")
        };
        if (outcome.as_str(), *exit) != (expected, expected_exit) {
            errors.push(format!(
                "case {i}: ({outcome}, {exit:?}) != ({expected}, {expected_exit:?})"
            ));
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}
