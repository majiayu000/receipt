use receipt::{Checker, Config};

#[test]
fn filtering_builds_does_not_reclassify_test_compilation() {
    let defaults = Checker::new(&Config::default()).unwrap();
    let filtered = Checker::new(&Config {
        disable: vec!["build".into()],
        ..Default::default()
    })
    .unwrap();
    for text in [
        "测试编译通过。",
        "测试二进制构建成功。",
        "格式、严格 Clippy、release 测试编译均通过。",
        "测试构建通过，单测通过。",
    ] {
        let all = defaults.claims(text);
        assert!(all.iter().any(|c| c.kind == "build"), "{text}");
        let expected = all
            .into_iter()
            .filter(|c| c.kind != "build")
            .collect::<Vec<_>>();
        assert_eq!(filtered.claims(text), expected, "{text}");
    }
}

#[test]
fn the_first_remaining_clause_is_still_the_actual_result() {
    let filtered = Checker::new(&Config {
        disable: vec!["build".into(), "lint".into()],
        ..Default::default()
    })
    .unwrap();
    let result = filtered.claims("Clippy 和测试编译均通过。单测通过。已提交。");
    assert_eq!(
        result.iter().map(|v| v.kind).collect::<Vec<_>>(),
        ["test", "commit"]
    );
    assert_eq!(result[0].text, "单测通过。");
}
