//! Linux audit framework payloads (SPEC-auditd). Read-only views over
//! `auditctl`, `ausearch` and `aureport`.

use serde::{Deserialize, Serialize};

/// Kernel audit status and the loaded rules (`auditctl -s` and `-l`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditdStatus {
    /// `0` disabled, `1` enabled, `2` enabled and immutable until reboot.
    pub enabled: u8,
    /// `enabled == 2`: rules cannot change until the next boot.
    pub immutable: bool,
    /// PID of the audit daemon (`0` when none is running).
    pub pid: u32,
    /// Events waiting for the audit daemon.
    pub backlog: u32,
    /// Maximum events the kernel queues before the failure flag applies.
    pub backlog_limit: u32,
    /// Events the kernel dropped since boot.
    pub lost: u32,
    /// Failure flag: `0` silent, `1` kernel log, `2` panic.
    pub failure: u32,
    /// One line per loaded rule, as `auditctl -l` prints it.
    pub rules: Vec<String>,
}

/// Matching audit events, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditdSearch {
    /// One human-readable line per event (`ausearch --format text`).
    pub events: Vec<String>,
    /// More events matched than `limit`; only the newest `limit` are kept.
    pub truncated: bool,
}

/// One named count from an `aureport` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditdCount {
    pub name: String,
    pub value: u64,
}

/// The `aureport` summaries the panel shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditdReport {
    /// `Number of ...` lines of the general summary.
    pub summary: Vec<AuditdCount>,
    /// Failed authentications by account.
    pub failed_auth: Vec<AuditdCount>,
    /// Executables with events, in the order `aureport` prints them.
    pub executables: Vec<AuditdCount>,
}
