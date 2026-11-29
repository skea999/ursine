//! Runtime detection payloads (SPEC-tracee): the service state and the
//! latest events from the Tracee log, one JSON object per line.

use serde::{Deserialize, Serialize};

/// Events returned by `tracee_events` when the request names no limit.
pub fn default_tracee_limit() -> u32 {
    100
}

/// Hard clamp for `tracee_events` (the reader never returns more).
pub fn max_tracee_limit() -> u32 {
    1000
}

/// Detections only unless the request asks for every event.
pub fn default_detections_only() -> bool {
    true
}

/// State of the Tracee service as seen from the process table and the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceeStatus {
    /// A process runs the Tracee binary.
    pub running: bool,
    /// Process id of the running Tracee, when running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// Absolute path of the log Tracee writes (the newest of the known
    /// init layouts), when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// Modification time of `log`, Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_modified_millis: Option<u64>,
    /// `TRACEE_ARGS` as written in the init config (read only, never run).
    pub args: String,
}

/// One line of the Tracee log. Fields come from Tracee's JSON output;
/// a line that is not a JSON object keeps only `raw`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceeEvent {
    /// Event time, Unix milliseconds (Tracee writes nanoseconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_millis: Option<u64>,
    /// `eventName` (empty for a line that is not an event).
    pub event_name: String,
    /// `processName` of the process that caused the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_name: Option<String>,
    /// `processId` of that process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// Container id or name, when the event came from a container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// `metadata.Properties.Severity` of a detection (Tracee's number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<u64>,
    /// `metadata.Description` of a detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The log line exactly as written.
    pub raw: String,
}

/// A page of events, newest last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceeEvents {
    pub events: Vec<TraceeEvent>,
    /// The scanned window does not reach the start of the log: older
    /// events exist and were not read.
    pub truncated: bool,
}
