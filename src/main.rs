//! receipt CLI.
//!
//!   receipt hook                        Stop / SubagentStop hook for Claude Code and Codex (hook JSON on stdin)
//!   receipt check [--message TEXT] [--] <transcript>
//!                                       report claims and verdicts; exit 1 if any claim would block
//!   receipt audit [--show N] [--] <transcript>...
//!                                       replay every stop of past sessions: what would have been blocked
//!   receipt record                      PostToolUse / PostToolUseFailure hook: append the call to the run ledger
//!   receipt install [--codex] [--project DIR] [--dry-run]
//!                                       add the hooks to Claude Code (default) or Codex settings

mod install;

use anyhow::{bail, Context, Result};
use receipt::{feedback, ledger, transcript, Checker, Config, Evidence, Finding, Verdict};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: receipt hook
       receipt record
       receipt check [--message TEXT] [--] <transcript.jsonl>
       receipt audit [--show N] [--] <transcript.jsonl>...
       receipt install [--codex] [--project DIR] [--dry-run]";

const CHECK_HELP: &str = "usage: receipt check [--message TEXT] [--] <transcript.jsonl>
Report the verdict for each completion claim in the final message.
Use --message TEXT (or --message=TEXT) to check a different message against the same transcript.
Use -- before the transcript path to stop parsing options.";

const AUDIT_HELP: &str = "usage: receipt audit [--show N] [--] <transcript.jsonl>...
Summarize all turn-final messages across the supplied transcripts.
Use --show N or --show=N to limit listed examples (default: 20). Totals still include every stop.
Use -- before paths to stop parsing options.";

const INSTALL_HELP: &str = "usage: receipt install [--codex] [--project DIR] [--dry-run]
Add hooks to Claude Code settings, or use --codex for Codex.
Use --project for project settings instead of user settings.
Use --dry-run to preview the changes without writing them.";

fn help(text: &str) -> Result<ExitCode> {
    println!("{text}");
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wants_help = matches!(args.as_slice(), [_, flag] if flag == "-h" || flag == "--help");
    let result = match args.first().map(String::as_str) {
        Some("check") if wants_help => help(CHECK_HELP),
        Some("audit") if wants_help => help(AUDIT_HELP),
        Some("install") if wants_help => help(INSTALL_HELP),
        Some("hook" | "--hook") => hook(),
        Some("record") => record(),
        Some("check") => check(&args[1..]),
        Some("audit") => audit(&args[1..]),
        Some("install") => install::run(&args[1..]),
        Some("-V" | "--version") => {
            println!("receipt {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        Some("-h" | "--help") => help(USAGE),
        _ => Err(anyhow::anyhow!(USAGE)),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            // Exit 1 is a visible, non-blocking hook error on both hosts: never block on our own failure.
            eprintln!("receipt: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn read(path: &str) -> Result<String> {
    let mut raw =
        std::fs::read_to_string(path).with_context(|| format!("read transcript {path}"))?;
    // Some UTF-8 exports include a file marker before the first JSONL record.
    if raw.starts_with('\u{feff}') {
        raw.remove(0);
    }
    Ok(raw)
}

fn hook() -> Result<ExitCode> {
    if std::env::var("RECEIPT_OFF").is_ok_and(|v| v == "1") {
        return Ok(ExitCode::SUCCESS);
    }
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .context("read hook input")?;
    let input: Value = serde_json::from_str(&buf).context("hook input is not JSON")?;
    let str_field = |k: &str| {
        input
            .get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    };

    let cwd = str_field("cwd").map(Path::new);
    let checker = Checker::new(&Config::load(cwd)?)?;
    // SubagentStop: check the subagent against its own transcript.
    let path = str_field("agent_transcript_path")
        .or_else(|| str_field("transcript_path"))
        .context("hook input has no transcript_path")?;

    // The host's own copy of the final message is fresher than the transcript file.
    let claims = str_field("last_assistant_message").map(|message| checker.claims(message));
    if claims.as_ref().is_some_and(Vec::is_empty) {
        return Ok(ExitCode::SUCCESS);
    }
    let raw = read(path)?;
    let (session, evidence) = with_ledger(
        &checker,
        &raw,
        str_field("session_id"),
        str_field("agent_id"),
    )?;
    // Reuse the host message's already detected claims. When it is missing
    // or empty, detect claims directly from the parsed transcript instead.
    let claims = claims.unwrap_or_else(|| checker.claims(&session.last_text));
    let findings = checker.check(&claims, &session);
    if findings.iter().all(|f| f.verdict == Verdict::Supported) {
        return Ok(ExitCode::SUCCESS);
    }

    let already_continued = input.get("stop_hook_active").and_then(Value::as_bool) == Some(true);
    if findings.iter().any(|f| f.blocks) && !already_continued {
        eprintln!("{}", feedback(&findings, evidence));
        return Ok(ExitCode::from(2));
    }
    // Blocked once already this cycle, or only warnings: tell the user, let the agent stop.
    println!(
        "{}",
        json!({ "systemMessage": warning_text(&findings, already_continued) })
    );
    Ok(ExitCode::SUCCESS)
}

// Warning text for the non-blocking Stop hook response.
fn warning_text(findings: &[Finding], already_continued: bool) -> String {
    let prefix = if already_continued {
        "receipt: still unverified: "
    } else {
        "receipt: unverified: "
    };
    let missing = findings.iter().filter(|f| f.verdict != Verdict::Supported);
    // Each item adds " (" and ")" plus a separator, except the first.
    // Allocate just the final message, not an intermediate string per finding.
    let items_len = missing
        .clone()
        .map(|f| f.claim.kind.len() + f.verdict.label().len() + 5)
        .sum::<usize>()
        .saturating_sub(2);
    let mut message = String::with_capacity(prefix.len() + items_len);
    message.push_str(prefix);
    for (i, f) in missing.enumerate() {
        if i > 0 {
            message.push_str(", ");
        }
        message.push_str(f.claim.kind);
        message.push_str(" (");
        message.push_str(f.verdict.label());
        message.push(')');
    }
    message
}

/// PostToolUse / PostToolUseFailure: append the call to the run ledger. Prints nothing.
fn record() -> Result<ExitCode> {
    if std::env::var("RECEIPT_OFF").is_ok_and(|v| v == "1") {
        return Ok(ExitCode::SUCCESS);
    }
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .context("read hook input")?;
    let input: Value = serde_json::from_str(&buf).context("hook input is not JSON")?;
    ledger::record(&input)?;
    Ok(ExitCode::SUCCESS)
}

/// The steps to judge: the run ledger when it covers the whole session, else the transcript.
fn with_ledger(
    checker: &Checker,
    raw: &str,
    session_id: Option<&str>,
    agent_id: Option<&str>,
) -> Result<(transcript::Session, Evidence)> {
    let from_transcript = transcript::parse_str(raw, &checker.markers)?;
    let Some(entries) = session_id.map(ledger::load).transpose()?.flatten() else {
        return Ok((from_transcript, Evidence::Transcript));
    };
    if !ledger::covers(&entries, &from_transcript) {
        return Ok((from_transcript, Evidence::PartialLedger));
    }
    let session = ledger::session(&entries, agent_id, &from_transcript, &checker.markers);
    Ok((session, Evidence::Ledger))
}

fn check(args: &[String]) -> Result<ExitCode> {
    let mut path = None;
    let mut message = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--message" => message = Some(it.next().context("--message needs a value")?.as_str()),
            "--" => {
                if path.is_none() {
                    path = it.next().cloned();
                }
                if let Some(extra) = it.next() {
                    bail!("check expects one transcript path; unexpected {extra:?}");
                }
                break;
            }
            _ if a.starts_with("--message=") => {
                message = Some(&a["--message=".len()..]);
            }
            _ if a.starts_with("--") => bail!(
                "unknown check option {a:?}; use -- before a transcript path that starts with --"
            ),
            _ if path.is_none() => path = Some(a.clone()),
            _ => bail!("check expects one transcript path; unexpected {a:?}"),
        }
    }
    let path = path.context(USAGE)?;
    let checker = Checker::new(&Config::load(std::env::current_dir().ok().as_deref())?)?;
    let raw = read(&path)?;
    // Claude Code names transcripts <session_id>.jsonl; Codex rollouts end in the session id.
    let stem = Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let session_id = stem.get(stem.len().saturating_sub(36)..).unwrap_or(stem);
    let (session, evidence) = with_ledger(&checker, &raw, Some(session_id), None)?;
    let text = message.unwrap_or(&session.last_text);
    let findings = checker.check(&checker.claims(text), &session);
    println!("{}", evidence.note());
    if findings.is_empty() {
        println!("no completion claims in the final message");
        return Ok(ExitCode::SUCCESS);
    }
    for f in &findings {
        println!(
            "{:<13} {:<9} {}\n              claim: \"{}\"",
            f.verdict.label(),
            f.claim.kind,
            f.detail,
            f.claim.text
        );
    }
    Ok(if findings.iter().any(|f| f.blocks) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

// Keep only what the deferred audit report will actually display. This
// does not change the original findings used to calculate verdict totals.
fn audit_listing(findings: Vec<Finding>) -> Vec<Finding> {
    let mut listed = Vec::with_capacity(findings.iter().filter(|f| f.blocks).count());
    for mut f in findings.into_iter().filter(|f| f.blocks) {
        if let Some((end, _)) = f.claim.text.char_indices().nth(100) {
            f.claim.text = f.claim.text[..end].to_owned();
        }
        listed.push(f);
    }
    listed
}

/// Replay every turn-final message of past sessions through the hook logic.
fn audit(args: &[String]) -> Result<ExitCode> {
    let mut show = 20;
    let mut files = vec![];
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        let value = if a == "--show" {
            if it.peek().is_some_and(|value| value.starts_with("--")) {
                bail!("--show needs a number");
            }
            Some(it.next().context("--show needs a number")?.as_str())
        } else {
            a.strip_prefix("--show=")
        };
        if let Some(value) = value {
            show = value
                .parse()
                .with_context(|| format!("--show expects a non-negative integer, got {value:?}"))?;
            continue;
        }
        match a.as_str() {
            "--" => {
                files.extend(it);
                break;
            }
            _ if a.starts_with("--") => bail!(
                "unknown audit option {a:?}; use -- before transcript paths that start with --"
            ),
            _ => files.push(a),
        }
    }
    if files.is_empty() {
        bail!(USAGE);
    }
    let checker = Checker::new(&Config::load(std::env::current_dir().ok().as_deref())?)?;
    let (mut stops, mut with_claims, mut blocked, mut warned, mut relayed) = (0, 0, 0, 0, 0);
    let mut verdicts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut listed = vec![];
    for file in files {
        let raw = read(file)?;
        let lines: Vec<&str> = raw.lines().collect();
        transcript::try_visit_turn_finals(&lines, |upto, text| -> Result<()> {
            stops += 1;
            let claims = checker.claims(&text);
            if claims.is_empty() {
                return Ok(());
            }
            with_claims += 1;
            // Each line is a slice of raw. Borrow the prefix ending at the
            // last selected line rather than copying it for every turn.
            let last = lines[upto - 1];
            let end = last.as_ptr() as usize - raw.as_ptr() as usize + last.len();
            let findings = checker.check_transcript(&claims, &raw[..end])?;
            for f in &findings {
                *verdicts
                    .entry((f.claim.kind, f.verdict.label()))
                    .or_default() += 1;
            }
            if findings.iter().any(|f| f.blocks) {
                blocked += 1;
                if listed.len() < show {
                    listed.push((file, upto, audit_listing(findings)));
                }
            } else if findings.iter().any(|f| f.verdict != Verdict::Supported) {
                warned += 1;
                relayed += usize::from(findings.iter().any(|f| f.relayed));
            }
            Ok(())
        })?;
    }
    for (file, upto, findings) in &listed {
        println!("{file}:{upto}");
        for f in findings.iter().filter(|f| f.blocks) {
            let end = f
                .claim
                .text
                .char_indices()
                .nth(100)
                .map_or(f.claim.text.len(), |(i, _)| i);
            let claim = &f.claim.text[..end];
            println!(
                "  [{}] {} \"{claim}\" — {}",
                f.claim.kind,
                f.verdict.label(),
                f.detail
            );
        }
    }
    println!(
        "stops: {stops}, with claims: {with_claims}, would block: {blocked}, would warn: {warned} ({relayed} relayed)"
    );
    for ((kind, verdict), n) in verdicts {
        println!("  {kind:<9} {verdict:<13} {n}");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod audit_prefix_test;
