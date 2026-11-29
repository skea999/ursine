//! auditd — read-only views of the Linux audit framework (SPEC-auditd).
//!
//! Three CLIs, all run through the root runners with absolute candidate
//! paths and argv only: `auditctl` for the kernel status and the loaded
//! rules, `ausearch` for events, `aureport` for summary tables. Nothing is
//! written: rule editing is deferred (SPEC-auditd, "Deferred").

use std::time::Duration;

use serde_json::json;
use ursine_api::{Action, ApiError, AuditdCount, AuditdReport, AuditdSearch, AuditdStatus};

use super::ModuleCtx;
use crate::modules::packages_nix::exec;
use crate::tooling;

const AUDITCTL: [&str; 4] = [
    "/usr/sbin/auditctl",
    "/usr/bin/auditctl",
    "/sbin/auditctl",
    "/bin/auditctl",
];
const AUSEARCH: [&str; 4] = [
    "/usr/sbin/ausearch",
    "/usr/bin/ausearch",
    "/sbin/ausearch",
    "/bin/ausearch",
];
const AUREPORT: [&str; 4] = [
    "/usr/sbin/aureport",
    "/usr/bin/aureport",
    "/sbin/aureport",
    "/bin/aureport",
];
const FIX: &str = "apk add audit";
const TIMEOUT: Duration = Duration::from_secs(60);
/// Default and ceiling of the number of events a search returns.
const DEFAULT_LIMIT: u32 = 200;
const MAX_LIMIT: u32 = 1000;
/// The message types `ausearch -m` accepts that the panel offers.
const MESSAGE_TYPES: [&str; 12] = [
    "USER_LOGIN",
    "USER_AUTH",
    "USER_ACCT",
    "USER_CMD",
    "CRED_ACQ",
    "EXECVE",
    "SYSCALL",
    "AVC",
    "CONFIG_CHANGE",
    "ANOM_ABEND",
    "PATH",
    "DAEMON_START",
];
/// The keywords `ausearch -ts` and `aureport -ts` accept without a date.
const SINCE_KEYWORDS: [&str; 7] = [
    "recent",
    "this-hour",
    "today",
    "yesterday",
    "this-week",
    "this-month",
    "boot",
];
/// `ausearch` prints this on stderr with exit 1 when nothing matched.
const NO_MATCHES: &str = "<no matches>";
/// `aureport` prints this in a table with no rows.
const NO_EVENTS: &str = "<no events of interest were found>";

pub async fn handle(action: &Action, _ctx: &ModuleCtx<'_>) -> Result<serde_json::Value, ApiError> {
    match action {
        Action::AuditdStatus => Ok(json!(status().await?)),
        Action::AuditdSearch {
            key,
            message_type,
            since,
            failed_only,
            limit,
        } => {
            let limit = validate_limit(*limit)?;
            let key = key.as_deref().map(validate_key).transpose()?;
            let message_type = message_type
                .as_deref()
                .map(validate_message_type)
                .transpose()?;
            let since = since.as_deref().map(validate_since).transpose()?;
            Ok(json!(
                search(key, message_type, since, *failed_only, limit).await?
            ))
        }
        Action::AuditdReport { since } => {
            let since = since.as_deref().map(validate_since).transpose()?;
            Ok(json!(report(since).await?))
        }
        _ => Err(ApiError::invalid("action is not an auditd action")),
    }
}

/// `auditctl -s` plus `auditctl -l`.
async fn status() -> Result<AuditdStatus, ApiError> {
    let program = tooling::resolve(&AUDITCTL, "auditctl", FIX)?;
    let state = exec::run_root_program_complete(program, &["-s"], TIMEOUT).await?;
    let rules = exec::run_root_program_complete(program, &["-l"], TIMEOUT).await?;
    parse_status(&state.stdout, &rules.stdout)
}

/// `ausearch --input-logs --format text` with the optional filters.
// shortcut: the whole result is read under the 32 MiB complete-output cap
// (an over-large search fails with "narrow the request"), upgrade to a
// streamed read when the audit logs routinely outgrow that cap.
async fn search(
    key: Option<&str>,
    message_type: Option<&str>,
    since: Option<&str>,
    failed_only: bool,
    limit: u32,
) -> Result<AuditdSearch, ApiError> {
    let program = tooling::resolve(&AUSEARCH, "ausearch", FIX)?;
    let mut args = vec!["--input-logs", "--format", "text"];
    if let Some(key) = key {
        args.extend(["-k", key]);
    }
    if let Some(message_type) = message_type {
        args.extend(["-m", message_type]);
    }
    if let Some(since) = since {
        args.extend(["--start", since]);
    }
    if failed_only {
        args.extend(["--success", "no"]);
    }
    let outcome = exec::run_root_program_tolerant_complete(program, &args, TIMEOUT).await?;
    if outcome.code == 1 && outcome.stderr.trim() == NO_MATCHES {
        return Ok(parse_search("", limit));
    }
    if outcome.code != 0 {
        return Err(ApiError::internal(format!(
            "ausearch failed (exit {}): {}",
            outcome.code,
            outcome.stderr.trim()
        )));
    }
    Ok(parse_search(&outcome.stdout, limit))
}

/// Three `aureport` tables: the general summary, failed authentications and
/// executables.
async fn report(since: Option<&str>) -> Result<AuditdReport, ApiError> {
    let program = tooling::resolve(&AUREPORT, "aureport", FIX)?;
    let summary = aureport(program, &["--summary"], since).await?;
    let auth = aureport(program, &["--auth", "--failed", "--summary"], since).await?;
    let executables = aureport(program, &["--executable", "--summary"], since).await?;
    Ok(AuditdReport {
        summary: parse_summary(&summary),
        failed_auth: parse_table(&auth),
        executables: parse_table(&executables),
    })
}

/// One `aureport` call over the input logs, optionally from a keyword.
async fn aureport(program: &str, table: &[&str], since: Option<&str>) -> Result<String, ApiError> {
    let mut args = table.to_vec();
    args.push("--input-logs");
    if let Some(since) = since {
        args.extend(["--start", since]);
    }
    Ok(exec::run_root_program_complete(program, &args, TIMEOUT)
        .await?
        .stdout)
}

/// Parse the `auditctl -s` key/value lines and the `auditctl -l` rule lines.
/// A missing required key is an error, never a silent zero.
fn parse_status(state: &str, rules: &str) -> Result<AuditdStatus, ApiError> {
    let value = |key: &str| -> Option<&str> {
        state.lines().find_map(|line| {
            let (name, rest) = line.split_once(' ')?;
            (name == key).then(|| rest.trim())
        })
    };
    let number = |key: &str| -> Result<u32, ApiError> {
        value(key)
            .and_then(|text| text.parse::<u32>().ok())
            .ok_or_else(|| {
                ApiError::internal(format!("auditctl -s printed no usable `{key}` line"))
            })
    };
    let enabled = u8::try_from(number("enabled")?)
        .ok()
        .filter(|mode| *mode <= 2)
        .ok_or_else(|| ApiError::internal("auditctl -s reported an enabled value above 2"))?;
    Ok(AuditdStatus {
        enabled,
        immutable: enabled == 2,
        pid: number("pid")?,
        backlog: number("backlog")?,
        backlog_limit: number("backlog_limit")?,
        lost: number("lost")?,
        failure: number("failure")?,
        rules: parse_rules(rules),
    })
}

/// One rule per line; `auditctl -l` prints exactly `No rules` when empty.
fn parse_rules(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && *line != "No rules")
        .map(str::to_owned)
        .collect()
}

/// Keep the newest `limit` events (`ausearch` prints oldest first).
fn parse_search(text: &str, limit: u32) -> AuditdSearch {
    let events: Vec<String> = text
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let truncated = events.len() > limit;
    let skip = events.len().saturating_sub(limit);
    AuditdSearch {
        events: events.into_iter().skip(skip).collect(),
        truncated,
    }
}

/// The `Number of <what>: <count>` lines of `aureport --summary`. Other
/// lines (the time range, the title) are not counts and are left out.
fn parse_summary(text: &str) -> Vec<AuditdCount> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (name, count) = line.split_once(": ")?;
            if !name.starts_with("Number of ") {
                return None;
            }
            Some(AuditdCount {
                name: name.to_owned(),
                value: count.trim().parse().ok()?,
            })
        })
        .collect()
}

/// Rows of an `aureport --<table> --summary` table: `<total> <name>`. The
/// header, the rules and the `<no events ...>` marker have no leading count.
fn parse_table(text: &str) -> Vec<AuditdCount> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (total, name) = line.split_once(char::is_whitespace)?;
            let value = total.parse::<u64>().ok()?;
            let name = name.trim();
            (!name.is_empty() && name != NO_EVENTS).then(|| AuditdCount {
                name: name.to_owned(),
                value,
            })
        })
        .collect()
}

/// `key` is a free word the operator typed: letters, digits, `_` and `-`.
fn validate_key(key: &str) -> Result<&str, ApiError> {
    let ok = (1..=64).contains(&key.len())
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        Ok(key)
    } else {
        Err(ApiError::invalid(
            "audit key must be 1 to 64 letters, digits, `_` or `-`",
        ))
    }
}

/// Only the record types the panel offers; anything else is refused.
fn validate_message_type(message_type: &str) -> Result<&str, ApiError> {
    if MESSAGE_TYPES.contains(&message_type) {
        Ok(message_type)
    } else {
        Err(ApiError::invalid(format!(
            "unknown audit message type `{message_type}`; pick one of the listed types"
        )))
    }
}

/// Free dates are not accepted: the keywords keep the argv predictable.
fn validate_since(since: &str) -> Result<&str, ApiError> {
    if SINCE_KEYWORDS.contains(&since) {
        Ok(since)
    } else {
        Err(ApiError::invalid(format!(
            "unknown time window `{since}`; use one of: {}",
            SINCE_KEYWORDS.join(", ")
        )))
    }
}

fn validate_limit(limit: Option<u32>) -> Result<u32, ApiError> {
    match limit.unwrap_or(DEFAULT_LIMIT) {
        1..=MAX_LIMIT => Ok(limit.unwrap_or(DEFAULT_LIMIT)),
        _ => Err(ApiError::invalid(format!(
            "limit must be between 1 and {MAX_LIMIT}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = include_str!("../../../../tests/fixtures/auditd/auditctl-status.txt");
    const STATUS_IMMUTABLE: &str =
        include_str!("../../../../tests/fixtures/auditd/auditctl-status-immutable.txt");
    const RULES: &str = include_str!("../../../../tests/fixtures/auditd/auditctl-rules.txt");
    const NO_RULES: &str = include_str!("../../../../tests/fixtures/auditd/auditctl-no-rules.txt");
    const SEARCH_ALL: &str = include_str!("../../../../tests/fixtures/auditd/ausearch-all.txt");
    const SEARCH_FAILED: &str =
        include_str!("../../../../tests/fixtures/auditd/ausearch-failed.txt");
    const SEARCH_KEY: &str =
        include_str!("../../../../tests/fixtures/auditd/ausearch-key-identity.txt");
    const SUMMARY: &str = include_str!("../../../../tests/fixtures/auditd/aureport-summary.txt");
    const AUTH_FAILED: &str =
        include_str!("../../../../tests/fixtures/auditd/aureport-auth-failed.txt");
    const AUTH_NONE: &str =
        include_str!("../../../../tests/fixtures/auditd/aureport-auth-failed-none.txt");
    const EXECUTABLES: &str =
        include_str!("../../../../tests/fixtures/auditd/aureport-executable.txt");

    #[test]
    fn status_reads_the_captured_key_value_lines() {
        let status = parse_status(STATUS, RULES).unwrap();
        assert_eq!(status.enabled, 1);
        assert!(!status.immutable);
        assert_eq!(status.pid, 1234);
        assert_eq!(status.backlog_limit, 8192);
        assert_eq!(status.failure, 1);
        assert_eq!(
            status.rules,
            vec![
                "-w /etc/shadow -p wa -k identity",
                "-a always,exit -F arch=b64 -S execve -k exec"
            ]
        );
    }

    #[test]
    fn enabled_two_means_immutable_and_lost_counts_are_kept() {
        let status = parse_status(STATUS_IMMUTABLE, NO_RULES).unwrap();
        assert_eq!(status.enabled, 2);
        assert!(status.immutable);
        assert_eq!(status.lost, 3);
        assert!(status.rules.is_empty(), "No rules must give an empty list");
    }

    #[test]
    fn a_missing_required_key_is_an_error_not_a_zero() {
        let without_lost = STATUS.replace("lost 0\n", "");
        assert!(parse_status(&without_lost, NO_RULES).is_err());
        let above_two = STATUS.replace("enabled 1", "enabled 7");
        assert!(parse_status(&above_two, NO_RULES).is_err());
    }

    #[test]
    fn search_keeps_every_event_in_order_under_the_limit() {
        let all = parse_search(SEARCH_ALL, 200);
        assert_eq!(all.events.len(), 7);
        assert!(!all.truncated);
        assert!(all.events[0].contains("unsuccessfully authenticated moze"));
        assert!(all.events[6].contains("ran-command sudo ls"));
    }

    #[test]
    fn search_over_the_limit_keeps_the_newest_and_says_so() {
        let two = parse_search(SEARCH_ALL, 2);
        assert!(two.truncated);
        assert_eq!(two.events.len(), 2);
        assert!(two.events[1].contains("ran-command sudo ls"));
    }

    #[test]
    fn failed_and_keyed_search_fixtures_parse_to_their_lines() {
        assert_eq!(parse_search(SEARCH_FAILED, 200).events.len(), 3);
        let keyed = parse_search(SEARCH_KEY, 200);
        assert_eq!(keyed.events.len(), 2);
        assert!(keyed.events[1].contains("added-audit-rule identity"));
    }

    #[test]
    fn no_matches_text_is_an_empty_search() {
        assert!(parse_search("", 200).events.is_empty());
    }

    #[test]
    fn summary_takes_only_the_number_lines() {
        let summary = parse_summary(SUMMARY);
        let find = |name: &str| {
            summary
                .iter()
                .find(|count| count.name == name)
                .map(|count| count.value)
        };
        assert_eq!(find("Number of logins"), Some(1));
        assert_eq!(find("Number of failed authentications"), Some(1));
        assert_eq!(find("Number of events"), Some(7));
        assert!(summary
            .iter()
            .all(|count| count.name.starts_with("Number of ")));
    }

    #[test]
    fn failed_auth_table_rows_are_counted_per_account() {
        assert_eq!(
            parse_table(AUTH_FAILED),
            vec![AuditdCount {
                name: "moze".to_owned(),
                value: 1
            }]
        );
    }

    #[test]
    fn no_events_marker_gives_an_empty_table() {
        assert!(parse_table(AUTH_NONE).is_empty());
    }

    #[test]
    fn executables_table_keeps_the_path_as_the_name() {
        let rows = parse_table(EXECUTABLES);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].name, "/usr/sbin/sshd");
        assert_eq!(rows[0].value, 2);
    }

    #[test]
    fn keys_are_limited_to_safe_words() {
        assert!(validate_key("identity_1-x").is_ok());
        assert!(validate_key("").is_err());
        assert!(validate_key("a b").is_err());
        assert!(validate_key(&"k".repeat(65)).is_err());
        assert!(
            validate_key("-p").is_ok(),
            "a dash is a legal key character"
        );
        assert!(validate_key("x;rm").is_err());
    }

    #[test]
    fn message_types_and_time_windows_come_from_allow_lists() {
        assert!(validate_message_type("USER_LOGIN").is_ok());
        assert!(validate_message_type("USER_LOGIN ; x").is_err());
        assert!(validate_since("this-hour").is_ok());
        assert!(validate_since("2026-01-01").is_err());
        assert!(validate_since("this-year").is_err());
    }

    #[test]
    fn limit_defaults_and_is_capped() {
        assert_eq!(validate_limit(None).unwrap(), 200);
        assert_eq!(validate_limit(Some(1000)).unwrap(), 1000);
        assert!(validate_limit(Some(0)).is_err());
        assert!(validate_limit(Some(1001)).is_err());
    }
}
