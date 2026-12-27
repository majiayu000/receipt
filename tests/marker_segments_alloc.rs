use receipt::transcript::{parse_str, runs, Markers, Outcome, Step};
use receipt::{Checker, Config};
use serde_json::json;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {
    static COST: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct Measure;
fn count(size: usize) {
    if size >= 65536 {
        let _ = COST.try_with(|c| {
            if let Some((n, b)) = c.get() {
                c.set(Some((n + 1, b + size)));
            }
        });
    }
}
unsafe impl GlobalAlloc for Measure {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count(n);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;

fn reference(markers: &Markers, command: &str, output: &str) -> Vec<&'static str> {
    if output.is_empty() {
        return vec![];
    }
    markers
        .kinds
        .iter()
        .filter_map(|(name, ev, fail)| {
            (fail.as_ref().is_some_and(|f| f.is_match(output)) && runs(ev, command))
                .then_some(*name)
        })
        .collect()
}

#[test]
fn compound_failure_markers_parse_long_command_once() {
    let checker = Checker::new(&Config::default()).unwrap();
    let markers = &checker.markers;
    let command = format!(
        "cargo test --locked {}; cargo clippy; tsc --noEmit",
        "x".repeat(131071)
    );
    let output = "error[E0308]: types differ\nerror: could not compile";
    let expected = reference(markers, &command, output);
    assert_eq!(expected, ["test", "build", "lint", "typecheck"]);
    let raw = json!({"type":"event_msg","payload":{"type":"item_completed","item":{
        "type":"CommandExecution","command":command,"exit_code":0,"status":"completed","aggregated_output":output
    }}}).to_string();
    // Warm up regexes and shell parsing before measuring. In both cases
    // the command and output are already present before the measurement.
    assert_eq!(markers.output_failures(&command, output), expected);
    let _ = parse_str(&raw, markers).unwrap();
    COST.set(Some((0, 0)));
    let result = markers.output_failures(&command, output);
    let marker_cost = COST.replace(None).unwrap();
    COST.set(Some((0, 0)));
    let parsed = parse_str(&raw, markers).unwrap();
    let parser_cost = COST.replace(None).unwrap();
    assert_eq!(result, expected);
    let [Step::Run(run)] = parsed.steps.as_slice() else {
        panic!("expected one run");
    };
    assert_eq!(run.command, command);
    assert_eq!(run.outcome, Outcome::Ok);
    assert_eq!(run.output_failures, expected);
    eprintln!("marker requests/bytes {marker_cost:?}; transcript requests/bytes {parser_cost:?}");
    assert!(
        marker_cost.1 < 700_000,
        "repeated shell parsing: {marker_cost:?}"
    );
}

#[test]
fn markers_match_original_independent_rule_semantics() {
    let config: Config = toml::from_str(
        r#"disable = ["format"]
[evidence]
test = ["mcp__fixture__status", "project-check"]
lint = ["mcp__fixture__status", "project-check"]"#,
    )
    .unwrap();
    let default = Checker::new(&Config::default()).unwrap();
    let custom = Checker::new(&config).unwrap();
    let commands = [
        "",
        "cargo test",
        "cargo clippy",
        "cargo fmt --check",
        "tsc --noEmit",
        "cargo test; cargo clippy; tsc",
        "python3 -m pytest",
        "mcp__fixture__status",
        "mcp__other__status",
        "project-check",
        "bash -c 'cargo test; cargo clippy'",
        "echo cargo test; cargo build",
        "cat <<EOF\ncargo test\nEOF",
        "bash <<EOF\ncargo test\nEOF",
        "alias cargo=echo; cargo test",
        "/usr/bin/cargo +stable test",
        ".venv/bin/pytest",
        "python3 runner.py cargo test",
        "echo 'cargo test' && go test ./...",
        "cargo test; cargo test",
        "node -e \"console.log('cargo test')\"",
        "git status",
        "git commit -am fixture",
        "cargo clippy && cargo test",
        "printf '%s' 'cargo test'",
        "cargo test # comment",
    ];
    let outputs = [
        "",
        "ok",
        "test result: FAILED",
        "error[E0308]: mismatch",
        "error: could not compile",
        "Found 2 errors",
        "warning generated 1 warning",
        "2 problems",
        "error TS9999",
        "error[E0001]: bad\n--- FAIL\n2 problems",
        "No tests found",
        "Diff in src/main.rs:4",
        "cargo fmt --check",
        "1 passed; 0 failed",
        "0 warnings",
        "é错误",
    ];
    let mut cases = 0;
    for markers in [&default.markers, &custom.markers] {
        for command in commands {
            for output in outputs {
                assert_eq!(
                    markers.output_failures(command, output),
                    reference(markers, command, output),
                    "{command:?}: {output:?}"
                );
                cases += 1;
            }
        }
    }
    eprintln!("{cases} exact marker parity controls");
}
