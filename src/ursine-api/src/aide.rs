//! aide payloads (SPEC-aide): file integrity baseline status.

use serde::{Deserialize, Serialize};

/// What the last `aide --check` or `--update` reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AideOutcome {
    /// No differences between the baseline and the filesystem.
    Clean,
    /// Files were added, removed or changed since the baseline.
    Changes,
    /// aide failed (exit code 8 or higher, or the process was killed).
    Error,
    /// The report log has no recognisable result line.
    Unknown,
}

/// The last report found in the aide report log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AideLastCheck {
    /// Modification time of the report log, milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_millis: Option<i64>,
    pub outcome: AideOutcome,
    pub added: u64,
    pub removed: u64,
    pub changed: u64,
}

/// Everything the File integrity screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AideStatus {
    /// Configuration file read by the module (`/etc/aide.conf`).
    pub config: String,
    /// Baseline database the checks compare against.
    pub database: String,
    pub database_exists: bool,
    /// Modification time of the baseline, milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database_modified_millis: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_check: Option<AideLastCheck>,
    /// First line of `aide --version` (`AIDE 0.19.5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}
