//! Long-running package job views (poll `job_output`).
//!
//! Mutations that spawn a job return [`JobStarted`]; the frontend then polls
//! `job_output` with a byte offset until `status` is `done` and only then
//! shows Close. Output is exact terminal text, never a percentage.

use serde::{Deserialize, Serialize};

/// Response of a mutation that started a background job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobStarted {
    pub job_id: String,
}

/// Lifecycle of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Running,
    Done,
}

/// Why a finished job failed, classified by the daemon from the end of the
/// job log. A client shows the matching sentence instead of reading the
/// package manager's own text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobFailure {
    /// The package or attribute does not exist in the configured sources.
    NotFound,
    /// The package has a license the machine refuses to build (Nix `unfree`).
    Unfree,
    /// A download or name lookup failed; retrying may succeed.
    Network,
    /// The disk is full.
    DiskFull,
    /// The log matches none of the known causes; read the output.
    Other,
}

impl JobFailure {
    /// The stable `snake_case` name, byte for byte the string serde emits.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::Unfree => "unfree",
            Self::Network => "network",
            Self::DiskFull => "disk_full",
            Self::Other => "other",
        }
    }
}

/// One `job_output` poll result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobOutput {
    /// Terminal text appended since `offset` (lossy UTF-8, capped per poll).
    pub lines: String,
    /// Next byte offset to pass on the following poll.
    pub offset: u64,
    pub status: JobStatus,
    /// Process exit code when `status` is `done`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Why the job failed; set only when `status` is `done` and the exit
    /// code is non-zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<JobFailure>,
    /// True when the daemon stopped storing output at the log size cap.
    #[serde(default)]
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_started_roundtrips() {
        let started = JobStarted {
            job_id: "0123456789abcdef".into(),
        };
        let s = serde_json::to_string(&started).unwrap();
        assert_eq!(serde_json::from_str::<JobStarted>(&s).unwrap(), started);
    }

    #[test]
    fn job_status_is_snake_case() {
        assert_eq!(
            serde_json::to_string(&JobStatus::Running).unwrap(),
            "\"running\""
        );
        assert_eq!(serde_json::to_string(&JobStatus::Done).unwrap(), "\"done\"");
    }

    #[test]
    fn job_output_optional_fields_default() {
        let v = serde_json::json!({
            "lines": "ok\n",
            "offset": 4,
            "status": "running",
        });
        let out: JobOutput = serde_json::from_value(v).unwrap();
        assert_eq!(out.status, JobStatus::Running);
        assert!(out.exit_code.is_none());
        assert!(out.failure.is_none());
        assert!(!out.truncated);
    }

    #[test]
    fn job_output_without_failure_omits_the_key() {
        let out = JobOutput {
            lines: String::new(),
            offset: 0,
            status: JobStatus::Done,
            exit_code: Some(0),
            failure: None,
            truncated: false,
        };
        let v = serde_json::to_value(&out).unwrap();
        assert!(v.get("failure").is_none());
        assert_eq!(serde_json::from_value::<JobOutput>(v).unwrap(), out);
    }

    #[test]
    fn job_output_carries_a_typed_failure() {
        let v = serde_json::json!({
            "lines": "error: ...\n",
            "offset": 10,
            "status": "done",
            "exit_code": 1,
            "failure": "unfree",
        });
        let out: JobOutput = serde_json::from_value(v).unwrap();
        assert_eq!(out.failure, Some(JobFailure::Unfree));
        assert_eq!(out.exit_code, Some(1));
    }

    #[test]
    fn job_failure_names_match_the_wire_and_as_str() {
        let cases = [
            (JobFailure::NotFound, "not_found"),
            (JobFailure::Unfree, "unfree"),
            (JobFailure::Network, "network"),
            (JobFailure::DiskFull, "disk_full"),
            (JobFailure::Other, "other"),
        ];
        for (failure, name) in cases {
            assert_eq!(failure.as_str(), name);
            assert_eq!(
                serde_json::to_string(&failure).unwrap(),
                format!("\"{name}\"")
            );
        }
    }
}
