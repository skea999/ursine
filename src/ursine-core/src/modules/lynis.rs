//! lynis — security conformance report (SPEC-lynis).
//!
//! Read-only parse of the report lynis writes to `/var/log/lynis-report.dat`
//! (`key=value` lines; array keys end in `[]`), plus `lynis audit system`
//! as a background job. The audit rewrites the report and its log and
//! changes no system setting, so it needs no confirmation.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde_json::json;
use ursine_api::{Action, ApiError, LynisFinding, LynisReport};

use super::ModuleCtx;
use crate::modules::packages_nix::exec;

/// Where apk installs the binary. The capability probe uses the same list,
/// so a PATH-only hit cannot green the capability while the job fails.
pub const LYNIS_CANDIDATES: [&str; 4] = [
    "/usr/bin/lynis",
    "/usr/sbin/lynis",
    "/usr/local/bin/lynis",
    "/bin/lynis",
];
const REPORT_PATH: &str = "/var/log/lynis-report.dat";
/// The report is small text (about 23 KiB on a stock system); anything past
/// this cap is refused rather than parsed partially.
const REPORT_CAP: u64 = 4 * 1024 * 1024;
// shortcut: 1000 rows per list, extra rows dropped silently, raise it when a real report reaches the cap.
const MAX_FINDINGS: usize = 1000;
/// A quick audit takes about half a minute on a stock system; the ceiling
/// only stops a hung run, it is not a target.
const AUDIT_TIMEOUT: Duration = Duration::from_mins(15);

pub fn handle(action: &Action, ctx: &ModuleCtx<'_>) -> Result<serde_json::Value, ApiError> {
    match action {
        Action::LynisReport => Ok(json!(read_report(Path::new(REPORT_PATH))?)),
        Action::LynisAudit => start_audit(ctx),
        _ => Err(ApiError::invalid("action is not valid for module lynis")),
    }
}

/// Start `lynis audit system --quick` as a job; its terminal output streams
/// into the job log like every package job.
fn start_audit(ctx: &ModuleCtx<'_>) -> Result<serde_json::Value, ApiError> {
    let program = LYNIS_CANDIDATES
        .iter()
        .copied()
        .find(|path| Path::new(path).is_file())
        .ok_or_else(|| ApiError::unavailable("lynis is not installed", "apk add lynis"))?;
    let started = ctx.jobs.start(
        ursine_api::ModuleId::Lynis,
        "lynis_audit",
        ctx.principal,
        None,
        move |sink| async move {
            exec::run_root_program_log(
                program,
                &["audit", "system", "--quick", "--no-colors", "--cronjob"],
                AUDIT_TIMEOUT,
                sink,
            )
            .await
        },
    )?;
    Ok(json!(started))
}

/// Read and parse the report. A missing file is an answer (`exists: false`),
/// not an error: the daemon has not run an audit yet.
fn read_report(path: &Path) -> Result<LynisReport, ApiError> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(LynisReport::default()),
        Err(e) => return Err(ApiError::internal(format!("read {}: {e}", path.display()))),
    };
    let mut bytes = Vec::new();
    file.take(REPORT_CAP + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| ApiError::internal(format!("read {}: {e}", path.display())))?;
    if bytes.len() as u64 > REPORT_CAP {
        return Err(ApiError::internal(format!(
            "{} is larger than 4 MiB",
            path.display()
        )));
    }
    Ok(parse_report(&String::from_utf8_lossy(&bytes)))
}

/// Pure parse of the report text. Unknown keys are ignored, so a newer lynis
/// that adds keys still parses.
fn parse_report(text: &str) -> LynisReport {
    let mut report = LynisReport {
        exists: true,
        ..LynisReport::default()
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "lynis_version" => report.lynis_version = non_empty(value),
            "hardening_index" => report.hardening_index = value.trim().parse().ok(),
            "lynis_tests_done" => report.tests_performed = value.trim().parse().ok(),
            "report_datetime_end" => report.report_finished = non_empty(value),
            "warning[]" => push_finding(&mut report.warnings, value),
            "suggestion[]" => push_finding(&mut report.suggestions, value),
            _ => {}
        }
    }
    report
}

/// One `TEST-ID|text|details|solution|` row. Lynis prints `-` or nothing for
/// an empty detail field; both become `None`. A row without an ID or text
/// is malformed and skipped.
fn push_finding(rows: &mut Vec<LynisFinding>, value: &str) {
    if rows.len() >= MAX_FINDINGS {
        return;
    }
    let mut fields = value.split('|');
    let test_id = fields.next().unwrap_or("").trim();
    let text = fields.next().unwrap_or("").trim();
    if test_id.is_empty() || text.is_empty() {
        return;
    }
    rows.push(LynisFinding {
        test_id: test_id.to_string(),
        text: text.to_string(),
        details: optional_field(fields.next()),
        solution: optional_field(fields.next()),
    });
}

fn optional_field(field: Option<&str>) -> Option<String> {
    let value = field?.trim();
    (!value.is_empty() && value != "-").then(|| value.to_string())
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)] // tests use the host temp dir
    use super::*;

    /// Real lynis 3.1.6 output (see tests/fixtures/lynis-report.dat).
    const CAPTURED: &str = include_str!("../../../../tests/fixtures/lynis-report.dat");

    #[test]
    fn captured_report_yields_index_version_and_findings() {
        let report = parse_report(CAPTURED);
        assert!(report.exists);
        assert_eq!(report.hardening_index, Some(65));
        assert_eq!(report.tests_performed, Some(220));
        assert_eq!(report.lynis_version.as_deref(), Some("3.1.6"));
        assert_eq!(
            report.report_finished.as_deref(),
            Some("2026-11-29 17:50:26")
        );
        assert_eq!(report.warnings.len(), 2);
        assert_eq!(report.suggestions.len(), 24);
        assert_eq!(report.warnings[0].test_id, "AUTH-9308");
        assert_eq!(report.warnings[0].text, "No password set for single mode");
    }

    #[test]
    fn dash_and_empty_detail_fields_become_absent() {
        let report = parse_report(CAPTURED);
        let kernel = report
            .suggestions
            .iter()
            .find(|f| f.test_id == "KRNL-6000")
            .expect("KRNL-6000 is in the fixture");
        assert_eq!(kernel.details, None, "empty field is absent");
        assert!(kernel
            .solution
            .as_deref()
            .unwrap()
            .starts_with("Change sysctl"));
        let warning = &report.warnings[0];
        assert_eq!(warning.details, None, "`-` is absent");
        assert_eq!(warning.solution, None, "`-` is absent");
    }

    #[test]
    fn rows_without_id_or_text_are_skipped() {
        let report = parse_report(
            "warning[]=|no id|-|-|\nwarning[]=TEST-1000|||\nwarning[]=TEST-1001|kept|-|-|\n",
        );
        assert_eq!(report.warnings.len(), 1);
        assert_eq!(report.warnings[0].test_id, "TEST-1001");
    }

    #[test]
    fn out_of_range_hardening_index_is_absent() {
        let report = parse_report("hardening_index=300\n");
        assert_eq!(report.hardening_index, None);
        assert!(report.exists);
    }

    #[test]
    fn finding_rows_are_capped() {
        let mut text = String::new();
        for n in 0..MAX_FINDINGS + 5 {
            text.push_str(&format!("suggestion[]=TEST-{n}|text|-|-|\n"));
        }
        assert_eq!(parse_report(&text).suggestions.len(), MAX_FINDINGS);
    }

    #[test]
    fn missing_report_file_is_not_an_error() {
        let path =
            std::env::temp_dir().join(format!("ursine-lynis-missing-{}", std::process::id()));
        let report = read_report(&path).expect("a missing file is an answer");
        assert_eq!(report, LynisReport::default());
        assert!(!report.exists);
    }

    #[test]
    fn oversized_report_is_refused() {
        let dir = std::env::temp_dir().join(format!("ursine-lynis-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lynis-report.dat");
        // A sparse file: the length is what the reader checks, no 4 MiB buffer needed.
        std::fs::File::create(&path)
            .unwrap()
            .set_len(REPORT_CAP + 1)
            .unwrap();
        let result = read_report(&path);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(result.is_err(), "a report over the cap must not be parsed");
    }
}
