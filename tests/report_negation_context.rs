use receipt::{Checker, Config};

#[test]
fn negation_context_preserves_word_and_unicode_boundaries() {
    let checker = Checker::new(&Config::default()).unwrap();
    for (prefix, expected) in [
        ("", true),
        ("not ", false),
        ("not a b c ", false),
        ("not a b c d ", true),
        ("not\ta\u{2003}b\u{00a0}c ", false),
        ("not\ta\u{2003}b\u{00a0}c d ", true),
        ("failed\tto ", false),
        ("failed\u{2003}to a b c ", true),
        ("未甲乙丙丁戊 ", false),
        ("未甲乙丙丁戊己 ", true),
        ("没🚀甲乙丙丁 ", false),
        ("没🚀甲乙丙丁戊 ", true),
        ("没有报错 ", true),
    ] {
        let report = format!("{prefix}committed.");
        let actual = checker.claims(&report);
        assert_eq!(
            actual.iter().any(|c| c.kind == "commit"),
            expected,
            "{report}"
        );
    }
}
