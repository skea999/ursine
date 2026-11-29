//! `lynis` payloads (SPEC-lynis): the parsed security conformance report.

use serde::{Deserialize, Serialize};

/// One warning or suggestion from the report (`warning[]` / `suggestion[]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LynisFinding {
    /// Lynis test identifier, e.g. `AUTH-9308`.
    pub test_id: String,
    pub text: String,
    /// Extra detail lynis printed for the test (absent when it printed `-`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// What to change to fix the finding (absent when it printed `-`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solution: Option<String>,
}

/// The last lynis report at `/var/log/lynis-report.dat`. A missing file is
/// `exists: false` with every other field empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LynisReport {
    /// The report file was found and read.
    pub exists: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lynis_version: Option<String>,
    /// Hardening index, 0 to 100 (`hardening_index`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardening_index: Option<u8>,
    /// Number of tests lynis ran (`lynis_tests_done`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests_performed: Option<u32>,
    /// When the run ended, exactly as lynis wrote it (local time, no zone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_finished: Option<String>,
    pub warnings: Vec<LynisFinding>,
    pub suggestions: Vec<LynisFinding>,
}
