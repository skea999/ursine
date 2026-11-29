//! tracee — runtime detection (SPEC-tracee, `FeralOS` package `tracee`).
//!
//! Read only: a process scan, the newest known log, the `TRACEE_ARGS` line
//! of the init config (parsed, never sourced) and a bounded log tail.

use std::time::UNIX_EPOCH;

use serde_json::Value;
use ursine_api::tracee::{TraceeEvent, TraceeEvents, TraceeStatus};
use ursine_api::{Action, ApiError, LogCursor};

use crate::modules::logs;
use crate::modules::ModuleCtx;

/// The binary the `FeralOS` wrapper runs, exactly as `exec` names it (argv[0]).
const BINARY: &str = "/usr/libexec/tracee/tracee";
/// Log files Tracee writes under the two init layouts (stdout is the log).
const LOG_CANDIDATES: [&str; 2] = ["/var/log/dinit/tracee.log", "/var/log/tracee.log"];
/// Config files that may carry `TRACEE_ARGS`, first one with the line wins.
const CONFIG_FILES: [&str; 2] = ["/etc/dinit.d/config/tracee.conf", "/etc/conf.d/tracee"];
/// A config file larger than this is not read (it is shell text, not data).
const CONFIG_CAP: u64 = 64 * 1024;
/// Filter text limit (`contains`), in bytes.
const CONTAINS_CAP: usize = 128;

/// Route a tracee action (file and `/proc` reads run off the executor).
pub async fn handle(action: &Action, _ctx: &ModuleCtx<'_>) -> Result<Value, ApiError> {
    match action {
        Action::TraceeStatus => {
            let status = crate::tooling::blocking("tracee", || Ok(status())).await?;
            serde_json::to_value(status)
                .map_err(|e| ApiError::internal(format!("encode tracee status: {e}")))
        }
        Action::TraceeEvents {
            limit,
            detections_only,
            contains,
        } => {
            let limit = effective_limit(*limit);
            let detections_only = *detections_only;
            let needle = validate_contains(contains.as_deref())?;
            let events = crate::tooling::blocking("tracee", move || {
                events(limit, detections_only, needle.as_deref())
            })
            .await?;
            serde_json::to_value(events)
                .map_err(|e| ApiError::internal(format!("encode tracee events: {e}")))
        }
        _ => Err(ApiError::invalid(format!(
            "action {} is not valid for module tracee",
            crate::modules::action_name(action)
        ))),
    }
}

/// `limit` default 100, clamped to 1..=1000.
fn effective_limit(limit: Option<u32>) -> u32 {
    limit
        .unwrap_or_else(ursine_api::tracee::default_tracee_limit)
        .clamp(1, ursine_api::tracee::max_tracee_limit())
}

/// `contains` is a printable-ASCII substring (no control bytes), at most
/// [`CONTAINS_CAP`] bytes. Empty means no filter.
fn validate_contains(value: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if value.len() > CONTAINS_CAP || !value.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return Err(ApiError::invalid(
            "contains must be printable ASCII, at most 128 bytes",
        ));
    }
    Ok(Some(value.to_owned()))
}

/// Service state: process, newest log, configured arguments.
fn status() -> TraceeStatus {
    let pid = running_pid();
    let log = newest_log();
    TraceeStatus {
        running: pid.is_some(),
        pid,
        log: log.as_ref().map(|(path, _)| path.clone()),
        log_modified_millis: log.map(|(_, millis)| millis),
        args: configured_args(),
    }
}

/// Latest events from the newest log. A missing log is an empty page, not
/// an error: the service has not written anything yet.
fn events(
    limit: u32,
    detections_only: bool,
    needle: Option<&str>,
) -> Result<TraceeEvents, ApiError> {
    let Some((path, _)) = newest_log() else {
        return Ok(TraceeEvents {
            events: Vec::new(),
            truncated: false,
        });
    };
    // Every candidate lives under /var/log: the logs reader's own bounded
    // tail (byte cap, complete lines) does the reading.
    let rel = path.strip_prefix("/var/log/").unwrap_or(&path);
    let chunk = logs::read_chunk(rel, ursine_api::max_log_lines(), LogCursor::End)?;
    Ok(events_from_text(
        &chunk.content,
        chunk.has_before,
        limit,
        detections_only,
        needle,
    ))
}

/// Pure core of `tracee_events`: parse, filter, keep the newest `limit`.
fn events_from_text(
    text: &str,
    truncated: bool,
    limit: u32,
    detections_only: bool,
    needle: Option<&str>,
) -> TraceeEvents {
    let needle = needle.map(str::to_ascii_lowercase);
    let mut kept: Vec<TraceeEvent> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_event)
        .filter(|(_, detection)| !detections_only || *detection)
        .filter(|(event, _)| {
            needle
                .as_deref()
                .is_none_or(|n| event.raw.to_ascii_lowercase().contains(n))
        })
        .map(|(event, _)| event)
        .collect();
    let skip = kept
        .len()
        .saturating_sub(usize::try_from(limit).unwrap_or(usize::MAX));
    kept.drain(..skip);
    TraceeEvents {
        events: kept,
        truncated,
    }
}

/// One log line. The `bool` is true when the line carries signature
/// metadata (a detection). A line that is not a JSON object keeps only `raw`.
pub(crate) fn parse_event(line: &str) -> (TraceeEvent, bool) {
    let mut event = TraceeEvent {
        timestamp_millis: None,
        event_name: String::new(),
        process_name: None,
        pid: None,
        container: None,
        severity: None,
        description: None,
        raw: line.to_owned(),
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(line) else {
        return (event, false);
    };
    let text = |value: Option<&Value>| {
        value
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    // Tracee writes epoch nanoseconds (BootToEpochNS in its pipeline).
    event.timestamp_millis = map
        .get("timestamp")
        .and_then(Value::as_u64)
        .map(|ns| ns / 1_000_000);
    event.event_name = text(map.get("eventName")).unwrap_or_default();
    event.process_name = text(map.get("processName"));
    event.pid = map
        .get("processId")
        .and_then(Value::as_u64)
        .and_then(|pid| u32::try_from(pid).ok());
    event.container = text(map.get("containerId")).or_else(|| {
        text(
            map.get("container")
                .and_then(|container| container.get("name")),
        )
    });
    let metadata = map.get("metadata").filter(|value| value.is_object());
    if let Some(metadata) = metadata {
        event.description = text(metadata.get("Description"));
        event.severity = metadata
            .get("Properties")
            .and_then(|props| props.get("Severity"))
            .and_then(Value::as_u64);
    }
    let detection = metadata.is_some();
    (event, detection)
}

/// Newest existing log among [`LOG_CANDIDATES`]: path and mtime in ms.
fn newest_log() -> Option<(String, u64)> {
    let found: Vec<(&str, u64)> = LOG_CANDIDATES
        .iter()
        .filter_map(|path| {
            let meta = std::fs::metadata(path)
                .ok()
                .filter(std::fs::Metadata::is_file)?;
            let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
            Some((*path, u64::try_from(modified.as_millis()).ok()?))
        })
        .collect();
    newest(&found).map(|(path, millis)| (path.to_owned(), millis))
}

/// The candidate with the largest mtime; on a tie the first one wins.
fn newest<'a>(candidates: &[(&'a str, u64)]) -> Option<(&'a str, u64)> {
    candidates
        .iter()
        .copied()
        .fold(None, |best, candidate| match best {
            Some(current) if current.1 >= candidate.1 => Some(current),
            _ => Some(candidate),
        })
}

/// PID of the running Tracee: a `/proc` entry whose argv[0] is exactly
/// [`BINARY`] (the wrapper execs that path; a substring match would count
/// an editor that has the path open).
fn running_pid() -> Option<u32> {
    let entries = std::fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let cmdline = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        // argv[0] is chosen by the process itself; the `exe` link is set by
        // the kernel, so both must name the binary before it counts.
        let exe_is_tracee = std::fs::read_link(entry.path().join("exe"))
            .is_ok_and(|exe| exe == std::path::Path::new(BINARY));
        if is_tracee_argv(&cmdline) && exe_is_tracee {
            return Some(pid);
        }
    }
    None
}

/// True when a NUL-separated `cmdline` starts with the exact binary path.
fn is_tracee_argv(cmdline: &[u8]) -> bool {
    cmdline.split(|byte| *byte == 0).next() == Some(BINARY.as_bytes())
}

/// The `TRACEE_ARGS` value from the first config file that sets it.
fn configured_args() -> String {
    for path in CONFIG_FILES {
        let small = std::fs::metadata(path).is_ok_and(|meta| meta.len() <= CONFIG_CAP);
        if !small {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        if let Some(value) = assignment_value(&text, "TRACEE_ARGS") {
            return value;
        }
    }
    String::new()
}

/// Value of the last `KEY=...` line (shell semantics: the last one wins),
/// quotes removed. Read as text only: `$(...)` stays literal, nothing runs.
fn assignment_value(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    text.lines()
        .rev()
        .find_map(|line| line.trim_start().strip_prefix(prefix.as_str()))
        .map(unquote)
}

/// Strip one matching pair of surrounding quotes.
fn unquote(raw: &str) -> String {
    let value = raw.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    value.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shape of Tracee v0.24.1 JSON output: the `Event` struct of
    /// `types/trace/trace.go` plus a detection whose metadata comes from
    /// `pkg/events/findings/findings.go`. Built from source, not captured.
    const DETECTION_LINE: &str = r#"{"timestamp":1763900000123456789,"threadStartTime":1763899999000000000,"processorId":2,"processId":4242,"cgroupId":4026531835,"threadId":4242,"parentProcessId":1,"hostProcessId":4242,"hostThreadId":4242,"hostParentProcessId":1,"userId":0,"mountNamespace":4026531840,"pidNamespace":4026531836,"processName":"sh","executable":{"path":"/bin/sh"},"hostName":"feral-box","containerId":"","eventId":"6000","eventName":"ptrace_code_injection","argsNum":0,"returnValue":0,"syscall":"","stackAddresses":[],"contextFlags":{"containerStarted":false,"isCompat":false},"threadEntityId":1,"processEntityId":1,"parentEntityId":1,"args":[],"metadata":{"Version":"1","Description":"Possible code injection into another process was detected.","Tags":["defense-evasion"],"Properties":{"Severity":3,"Category":"defense-evasion","signatureID":"TRC-103","signatureName":"Code injection detected using ptrace"}}}"#;
    const PLAIN_LINE: &str = r#"{"timestamp":1763900001000000000,"processId":77,"processName":"cat","containerId":"abc123def456","eventId":"1005","eventName":"openat","argsNum":0,"returnValue":3,"syscall":"openat","args":[]}"#;
    const NOT_JSON_LINE: &str = "tracee: loaded 42 signatures";

    #[test]
    fn detection_line_yields_every_field() {
        let (event, detection) = parse_event(DETECTION_LINE);
        assert!(detection, "metadata object marks a detection");
        assert_eq!(event.timestamp_millis, Some(1_763_900_000_123));
        assert_eq!(event.event_name, "ptrace_code_injection");
        assert_eq!(event.process_name.as_deref(), Some("sh"));
        assert_eq!(event.pid, Some(4242));
        assert_eq!(event.container, None, "empty containerId is no container");
        assert_eq!(event.severity, Some(3));
        assert_eq!(
            event.description.as_deref(),
            Some("Possible code injection into another process was detected.")
        );
        assert_eq!(event.raw, DETECTION_LINE);
    }

    #[test]
    fn plain_event_is_not_a_detection_and_keeps_its_container() {
        let (event, detection) = parse_event(PLAIN_LINE);
        assert!(!detection);
        assert_eq!(event.container.as_deref(), Some("abc123def456"));
        assert_eq!(event.severity, None);
        assert_eq!(event.description, None);
    }

    #[test]
    fn non_json_line_keeps_only_raw() {
        let (event, detection) = parse_event(NOT_JSON_LINE);
        assert!(!detection);
        assert_eq!(event.event_name, "");
        assert_eq!(event.pid, None);
        assert_eq!(event.timestamp_millis, None);
        assert_eq!(event.raw, NOT_JSON_LINE);
    }

    #[test]
    fn detections_only_drops_plain_events_and_plain_text() {
        let text = [DETECTION_LINE, PLAIN_LINE, NOT_JSON_LINE].join("\n");
        let detections = events_from_text(&text, false, 100, true, None);
        assert_eq!(detections.events.len(), 1);
        assert_eq!(detections.events[0].event_name, "ptrace_code_injection");
        let all = events_from_text(&text, false, 100, false, None);
        assert_eq!(all.events.len(), 3);
    }

    #[test]
    fn limit_keeps_the_newest_events_in_order() {
        let text = [PLAIN_LINE, DETECTION_LINE, PLAIN_LINE].join("\n");
        let page = events_from_text(&text, true, 2, false, None);
        assert_eq!(page.events.len(), 2);
        assert_eq!(page.events[0].raw, DETECTION_LINE, "oldest kept first");
        assert_eq!(page.events[1].raw, PLAIN_LINE, "newest last");
        assert!(page.truncated, "truncated flag passes through");
    }

    #[test]
    fn contains_is_case_insensitive_over_the_raw_line() {
        let text = [DETECTION_LINE, PLAIN_LINE].join("\n");
        let hits = events_from_text(&text, false, 100, false, Some("PTRACE"));
        assert_eq!(hits.events.len(), 1);
        assert_eq!(hits.events[0].event_name, "ptrace_code_injection");
    }

    #[test]
    fn effective_limit_defaults_and_clamps() {
        assert_eq!(effective_limit(None), 100);
        assert_eq!(effective_limit(Some(0)), 1);
        assert_eq!(effective_limit(Some(5000)), 1000);
        assert_eq!(effective_limit(Some(25)), 25);
    }

    #[test]
    fn contains_rejects_control_bytes_and_long_text() {
        assert_eq!(validate_contains(None).unwrap(), None);
        assert_eq!(validate_contains(Some("")).unwrap(), None);
        assert_eq!(
            validate_contains(Some("\"eventName\":\"x\""))
                .unwrap()
                .as_deref(),
            Some("\"eventName\":\"x\"")
        );
        assert!(validate_contains(Some("a\nb")).is_err());
        assert!(validate_contains(Some("é")).is_err());
        assert!(validate_contains(Some(&"x".repeat(129))).is_err());
        assert!(validate_contains(Some(&"x".repeat(128))).is_ok());
    }

    #[test]
    fn newest_log_takes_the_largest_mtime_and_first_on_tie() {
        let found = [("/var/log/tracee.log", 5), ("/var/log/dinit/tracee.log", 9)];
        assert_eq!(newest(&found), Some(("/var/log/dinit/tracee.log", 9)));
        let tie = [("/var/log/dinit/tracee.log", 7), ("/var/log/tracee.log", 7)];
        assert_eq!(newest(&tie), Some(("/var/log/dinit/tracee.log", 7)));
        assert_eq!(newest(&[]), None);
    }

    #[test]
    fn running_process_must_be_exactly_the_binary() {
        assert!(is_tracee_argv(
            b"/usr/libexec/tracee/tracee\0--output\0json\0"
        ));
        assert!(!is_tracee_argv(b"/usr/libexec/tracee/tracee-rules\0"));
        assert!(!is_tracee_argv(b"tracee\0--output\0json\0"));
        assert!(!is_tracee_argv(b"/bin/vi\0/usr/libexec/tracee/tracee\0"));
        assert!(!is_tracee_argv(b""));
    }

    #[test]
    fn args_are_read_as_text_last_assignment_wins() {
        let conf = "# TRACEE_ARGS=\"ignored\"\nTRACEE_ARGS=\"--capture network\"\nTRACEE_ARGS_EXTRA=\"no\"\nTRACEE_ARGS=\"--output json\"\n";
        assert_eq!(
            assignment_value(conf, "TRACEE_ARGS").as_deref(),
            Some("--output json")
        );
        assert_eq!(
            assignment_value("TRACEE_ARGS=$(touch /tmp/x)\n", "TRACEE_ARGS").as_deref(),
            Some("$(touch /tmp/x)"),
            "command substitution stays literal text"
        );
        assert_eq!(
            assignment_value("TRACEE_ARGS=''\n", "TRACEE_ARGS").as_deref(),
            Some("")
        );
        assert_eq!(assignment_value("# nothing\n", "TRACEE_ARGS"), None);
    }
}
