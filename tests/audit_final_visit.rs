use receipt::transcript::{try_visit_turn_finals, turn_finals};

#[test]
fn sequential_report_visits_preserve_host_turn_order_and_final_text() {
    let claude = [
        r#"{"type":"assistant","message":{"content":"first draft"}}"#,
        r#"{"type":"assistant","message":{"content":"Final α"}}"#,
        r#"{"type":"user","message":{"content":"Continue"}}"#,
        "invalid JSON",
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Next"},{"type":"text","text":"界"}]}}"#,
    ];
    let codex = [
        r#"{"type":"session_meta","payload":{}}"#,
        r#"{"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"First"}}"#,
        r#"{"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"Second"}}"#,
    ];
    for (lines, host, expected) in [
        (
            &claude[..],
            "claude",
            vec![(2, "Final α".into()), (5, "Next\n界".into())],
        ),
        (
            &codex[..],
            "codex",
            vec![(2, "First".into()), (3, "Second".into())],
        ),
    ] {
        let mut visited = Vec::new();
        let actual_host = try_visit_turn_finals(lines, |upto, text| {
            visited.push((upto, text));
            Ok::<(), ()>(())
        })
        .unwrap();
        assert_eq!((actual_host, &visited), (host, &expected));
        assert_eq!(turn_finals(lines), (host, expected));
    }
}

#[test]
fn visitor_returns_the_first_callback_error() {
    let lines = [
        r#"{"payload":{"type":"task_complete","last_agent_message":"First"}}"#,
        r#"{"payload":{"type":"task_complete","last_agent_message":"Second"}}"#,
    ];
    let mut count = 0;
    let result = try_visit_turn_finals(&lines, |_, _| {
        count += 1;
        Err("stop visitor")
    });
    assert_eq!(result, Err("stop visitor"));
    assert_eq!(count, 1);
}
