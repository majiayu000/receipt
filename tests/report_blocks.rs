use receipt::transcript::turn_finals;
#[test]
fn multimodal_user_prompts_start_a_new_report_turn() {
    let rows = [
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"第一次"}]}}"#,
        r#"{"type":"user","message":{"content":[{"type":"image","source":"fixture"},{"type":"text","text":"继续"}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"第二次"}]}}"#,
    ];
    assert_eq!(
        turn_finals(&rows),
        ("claude", vec![(1, "第一次".into()), (3, "第二次".into())])
    );
}
#[test]
fn assistant_strings_and_separate_text_blocks_do_not_disappear_or_fuse() {
    let rows = [
        r#"{"type":"assistant","message":{"content":"首条 ☀"}}"#,
        r#"{"type":"user","message":{"content":"第二轮"}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"单测"},{"type":"text","text":"编译通过"}]}}"#,
    ];
    assert_eq!(
        turn_finals(&rows),
        (
            "claude",
            vec![(1, "首条 ☀".into()), (3, "单测\n编译通过".into())]
        )
    );
}
#[test]
fn nonprompts_do_not_end_a_report_turn() {
    for row in [
        r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"fixture"}]}}"#,
        r#"{"type":"user","message":{"content":[{"type":"text","text":"<task-notification>done"}]}}"#,
        r#"{"type":"user","isMeta":true,"message":{"content":[{"type":"text","text":"note"}]}}"#,
        r#"{"type":"user","isSidechain":true,"message":{"content":[{"type":"text","text":"note"}]}}"#,
    ] {
        let rows = [
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"中间状态"}]}}"#,
            row,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"最终结果"}]}}"#,
        ];
        assert_eq!(turn_finals(&rows).1, vec![(3, "最终结果".to_owned())]);
    }
}
