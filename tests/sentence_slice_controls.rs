use receipt::claims::sentences;

#[test]
fn sentence_boundaries_keep_existing_unicode_and_counter_rules() {
    for (report, expected) in [
        (
            "  alpha。β！🐱？ gamma! delta?  ",
            vec!["alpha。", "β！", "🐱？", "gamma!", "delta?"],
        ),
        (
            " v1.2 foo.rs. next\r\n\tlast ",
            vec!["v1.2 foo.rs.", "next", "last"],
        ),
        (
            "12 passed; 0 failed； 1 ignored. build succeeds.",
            vec!["12 passed; 0 failed； 1 ignored.", "build succeeds."],
        ),
        (
            "12 passed; 2 failed uploads. Next.",
            vec!["12 passed;", "2 failed uploads.", "Next."],
        ),
        ("  ;；!?\r\n ", vec![";", "；", "!", "?"]),
        ("只留\x60中文\x60。\n\n下一行", vec!["只留中文。", "下一行"]),
        (
            "quoted \"tests pass!\" ignored. Build succeeds.",
            vec!["quoted   ignored.", "Build succeeds."],
        ),
        ("~~~text\nTests pass!\n~~~\nCommitted.", vec!["Committed."]),
    ] {
        assert_eq!(sentences(report), expected, "{report}");
    }
}
