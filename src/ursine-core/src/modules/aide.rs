//! aide — file integrity through the `aide` CLI (SPEC-aide).
//!
//! The baseline database is the trusted reference, so this module never
//! writes it directly: `aide --update` and `aide --init` write a NEW file
//! (`database_out`) and the module swaps it in only after aide reports a
//! written database. The check runs as a job and never touches the baseline.
//! Paths come from `/etc/aide.conf` and are confined to `/var/lib/aide`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;
use ursine_api::{Action, AideLastCheck, AideOutcome, AideStatus, ApiError, ErrorCode};

use super::ModuleCtx;
use crate::jobs::JobSink;
use crate::modules::packages_nix::exec;

const CONFIG: &str = "/etc/aide.conf";
const STATE_DIR: &str = "/var/lib/aide";
const REPORT_LOG: &str = "/var/log/aide/aide.log";
const DEFAULT_DATABASE_IN: &str = "/var/lib/aide/aide.db";
const DEFAULT_DATABASE_OUT: &str = "/var/lib/aide/aide.db.new";
/// shortcut: one hour caps a full-tree check; upgrade when large trees need longer.
const TIMEOUT: Duration = Duration::from_hours(1);
const MAX_CONFIG_BYTES: u64 = 64 * 1024;
/// Only the newest report matters; aide rewrites the log on every run.
const MAX_REPORT_BYTES: u64 = 256 * 1024;
/// Copies of the replaced baseline kept as `aide.db.ursine-backup`.
const BASELINE_COPIES: usize = 1;

const AIDE: [&str; 4] = ["/usr/bin/aide", "/usr/sbin/aide", "/bin/aide", "/sbin/aide"];

pub async fn handle(action: &Action, ctx: &ModuleCtx<'_>) -> Result<serde_json::Value, ApiError> {
    match action {
        Action::AideStatus => Ok(json!(status().await?)),
        Action::AideCheck => {
            let program = tool()?;
            let args = vec!["-c".to_string(), CONFIG.to_string(), "--check".to_string()];
            let started = ctx.jobs.start(
                ursine_api::ModuleId::Aide,
                "aide_check",
                ctx.principal,
                None,
                move |sink: Arc<JobSink>| async move { run_check(program, args, sink).await },
            )?;
            Ok(json!(started))
        }
        Action::AideUpdate => {
            let program = tool()?;
            let paths = read_paths()?;
            let args = vec!["-c".to_string(), CONFIG.to_string(), "--update".to_string()];
            let started = ctx.jobs.start(
                ursine_api::ModuleId::Aide,
                "aide_update",
                ctx.principal,
                None,
                move |sink: Arc<JobSink>| async move {
                    let code = exec_logged(program, &args, sink.clone()).await?;
                    finish_replace(
                        Path::new(&paths.live),
                        Path::new(&paths.new),
                        code,
                        BASELINE_COPIES,
                    )?;
                    sink.append_line("baseline replaced: the current files are the new reference");
                    Ok(0)
                },
            )?;
            Ok(json!(started))
        }
        Action::AideInit => {
            let program = tool()?;
            let paths = read_paths()?;
            if Path::new(&paths.live).exists() {
                return Err(
                    ApiError::new(ErrorCode::Conflict, "a baseline already exists").with_fix(
                        "use aide_update to accept the current files as the new baseline",
                    ),
                );
            }
            let args = vec!["-c".to_string(), CONFIG.to_string(), "--init".to_string()];
            let started = ctx.jobs.start(
                ursine_api::ModuleId::Aide,
                "aide_init",
                ctx.principal,
                None,
                move |sink: Arc<JobSink>| async move {
                    let code = exec_logged(program, &args, sink.clone()).await?;
                    // Init has no changes to report: anything but 0 is a failure.
                    if code != 0 {
                        return Err(ApiError::internal(format!(
                            "aide --init exited with code {code}; no baseline was written"
                        )));
                    }
                    finish_replace(
                        Path::new(&paths.live),
                        Path::new(&paths.new),
                        0,
                        BASELINE_COPIES,
                    )?;
                    sink.append_line("baseline created from the current files");
                    Ok(0)
                },
            )?;
            Ok(json!(started))
        }
        _ => Err(ApiError::invalid("not an aide action")),
    }
}

/// Run `aide --check` as a job. A completed check is a success whether or
/// not it found changes (the changes are the result, not a failure); only an
/// aide error (exit 8 or higher, or a kill) fails the job.
async fn run_check(
    program: &'static str,
    args: Vec<String>,
    sink: Arc<JobSink>,
) -> Result<i32, ApiError> {
    let code = exec_logged(program, &args, sink.clone()).await?;
    match classify_exit(code) {
        AideOutcome::Clean => {
            sink.append_line("result: no differences from the baseline");
            Ok(0)
        }
        AideOutcome::Changes => {
            sink.append_line("result: differences from the baseline, see the report above");
            Ok(0)
        }
        _ => Ok(code),
    }
}

/// Run aide with the job log as its terminal and return its exit code.
async fn exec_logged(
    program: &'static str,
    args: &[String],
    sink: Arc<JobSink>,
) -> Result<i32, ApiError> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    exec::run_root_program_log(program, &refs, TIMEOUT, sink).await
}

/// What an aide exit code means (`man aide`, EXIT STATUS): 0 is clean, bits
/// 1, 2 and 4 (new, removed, changed) add up to 1..=7, and 8 or higher is an
/// error (14..=25 are the named errors; 8..=13 are undefined and treated
/// the same). A killed process (negative code) is an error too.
pub(crate) fn classify_exit(code: i32) -> AideOutcome {
    match code {
        0 => AideOutcome::Clean,
        1..=7 => AideOutcome::Changes,
        _ => AideOutcome::Error,
    }
}

/// Swap a freshly written baseline in. Only exit codes that mean "database
/// written" (0..=7) qualify; the live baseline is kept as one rotated copy
/// before the rename, and the rename itself is atomic within `/var/lib/aide`.
pub(crate) fn finish_replace(
    live: &Path,
    new: &Path,
    code: i32,
    copies: usize,
) -> Result<(), ApiError> {
    if classify_exit(code) == AideOutcome::Error {
        return Err(ApiError::internal(format!(
            "aide exited with code {code}; the baseline was not replaced"
        )));
    }
    if !new.is_file() {
        return Err(ApiError::internal(format!(
            "aide wrote no new database at {}",
            new.display()
        )));
    }
    crate::backup_configs::rotate(live, copies, None)?;
    std::fs::rename(new, live).map_err(|e| {
        ApiError::internal(format!(
            "replace {} with {}: {e}",
            live.display(),
            new.display()
        ))
    })
}

/// Database paths from `/etc/aide.conf`, falling back to the `FeralOS`
/// defaults when the key is absent.
struct Paths {
    live: String,
    new: String,
}

fn read_paths() -> Result<Paths, ApiError> {
    let conf = read_config()?;
    let live = parse_database_path(&conf, "database_in")?;
    let new = parse_database_path(&conf, "database_out")?;
    if live == new {
        return Err(ApiError::invalid(
            "database_in and database_out must name different files",
        ));
    }
    Ok(Paths { live, new })
}

fn read_config() -> Result<String, ApiError> {
    match std::fs::metadata(CONFIG) {
        Ok(meta) if meta.len() > MAX_CONFIG_BYTES => {
            Err(ApiError::invalid(format!("{CONFIG} is larger than 64 KiB")))
        }
        Ok(_) => std::fs::read_to_string(CONFIG)
            .map_err(|e| ApiError::internal(format!("read {CONFIG}: {e}"))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(ApiError::internal(format!("stat {CONFIG}: {e}"))),
    }
}

/// One `key=file:/path` value from the config (last non-comment line wins,
/// as aide itself reads it), validated; the default when the key is absent.
pub(crate) fn parse_database_path(conf: &str, key: &str) -> Result<String, ApiError> {
    let value = conf
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .filter(|(name, _)| name.trim() == key)
        .map(|(_, value)| value.trim())
        .next_back();
    let Some(value) = value else {
        return Ok(if key == "database_out" {
            DEFAULT_DATABASE_OUT
        } else {
            DEFAULT_DATABASE_IN
        }
        .to_string());
    };
    let path = value.strip_prefix("file:").ok_or_else(|| {
        ApiError::invalid(format!(
            "{key} must be a file: URL, e.g. file:/var/lib/aide/aide.db"
        ))
    })?;
    let inside = Path::new(path).starts_with(STATE_DIR)
        && path.len() > STATE_DIR.len()
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)));
    if !inside || path.len() > 255 || path.chars().any(char::is_control) {
        return Err(ApiError::invalid(format!(
            "{key} must be a file under {STATE_DIR}"
        )));
    }
    Ok(path.to_string())
}

async fn status() -> Result<AideStatus, ApiError> {
    let program = tool()?;
    let paths = read_paths()?;
    let version = exec::run_root_program_tolerant(program, &["--version"], TIMEOUT, None)
        .await
        .ok()
        .and_then(|out| parse_version(&out.stdout));
    crate::tooling::blocking("aide status", move || {
        let meta = std::fs::metadata(&paths.live).ok();
        let last_check = read_report_tail().map(|(text, finished)| {
            let check = parse_report(&text).unwrap_or(AideLastCheck {
                finished_millis: None,
                outcome: AideOutcome::Unknown,
                added: 0,
                removed: 0,
                changed: 0,
            });
            AideLastCheck {
                finished_millis: finished,
                ..check
            }
        });
        Ok(AideStatus {
            config: CONFIG.to_string(),
            database: paths.live,
            database_exists: meta.is_some(),
            database_modified_millis: meta.and_then(|m| millis(m.modified().ok())),
            last_check,
            version,
        })
    })
    .await
}

/// The report log (bounded tail) and its modification time.
fn read_report_tail() -> Option<(String, Option<i64>)> {
    let mut file = File::open(REPORT_LOG).ok()?;
    let meta = file.metadata().ok()?;
    file.seek(SeekFrom::Start(meta.len().saturating_sub(MAX_REPORT_BYTES)))
        .ok()?;
    let mut buf = Vec::new();
    file.take(MAX_REPORT_BYTES).read_to_end(&mut buf).ok()?;
    Some((
        String::from_utf8_lossy(&buf).into_owned(),
        millis(meta.modified().ok()),
    ))
}

fn millis(time: Option<SystemTime>) -> Option<i64> {
    time?
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
}

/// The newest report in the text: the summary counts of a changed run, or
/// the clean line. `None` when no result line exists.
pub(crate) fn parse_report(text: &str) -> Option<AideLastCheck> {
    let changes = text.contains("AIDE found differences");
    if !changes && !text.contains("AIDE found NO differences") {
        return None;
    }
    // Only the summary rows carry a number; the section headers do not.
    let count = |label: &str| {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(label)?.trim().parse::<u64>().ok())
            .unwrap_or(0)
    };
    Some(AideLastCheck {
        finished_millis: None,
        outcome: if changes {
            AideOutcome::Changes
        } else {
            AideOutcome::Clean
        },
        added: count("Added entries:"),
        removed: count("Removed entries:"),
        changed: count("Changed entries:"),
    })
}

/// First line of `aide --version`, e.g. `AIDE 0.19.5`.
pub(crate) fn parse_version(text: &str) -> Option<String> {
    text.lines()
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
}

fn tool() -> Result<&'static str, ApiError> {
    crate::tooling::resolve(&AIDE, "aide", "apk add aide")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)] // tests use the host temp dir, as apparmor does

    use super::*;
    use ursine_api::AideOutcome;

    const CHECK_CLEAN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/aide/check-clean.txt"
    ));
    const CHECK_CHANGES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/aide/check-changes.txt"
    ));
    const REPORT_CHANGES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/aide/report-changes.log"
    ));
    const VERSION: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/aide/version.txt"
    ));

    #[test]
    fn exit_codes_follow_the_aide_man_page() {
        assert_eq!(classify_exit(0), AideOutcome::Clean);
        for bits in 1..=7 {
            assert_eq!(classify_exit(bits), AideOutcome::Changes, "code {bits}");
        }
        // 8..13 are undefined and 14..25 are generic errors: neither may
        // read as a clean or changed baseline.
        for code in [8, 14, 17, 18, 25, -1] {
            assert_eq!(classify_exit(code), AideOutcome::Error, "code {code}");
        }
    }

    #[test]
    fn clean_report_is_zero_counts() {
        let report = parse_report(CHECK_CLEAN).expect("clean report parses");
        assert_eq!(report.outcome, AideOutcome::Clean);
        assert_eq!((report.added, report.removed, report.changed), (0, 0, 0));
    }

    #[test]
    fn changes_report_counts_the_summary_lines() {
        let report = parse_report(CHECK_CHANGES).expect("changes report parses");
        assert_eq!(report.outcome, AideOutcome::Changes);
        assert_eq!((report.added, report.removed, report.changed), (1, 1, 1));
    }

    #[test]
    fn saved_report_log_parses_like_stdout() {
        let report = parse_report(REPORT_CHANGES).expect("log parses");
        assert_eq!(report.outcome, AideOutcome::Changes);
        assert_eq!((report.added, report.removed, report.changed), (1, 1, 1));
    }

    #[test]
    fn unrecognised_text_is_not_a_report() {
        assert!(parse_report("").is_none());
        assert!(parse_report("ERROR: /etc/aide.conf:1: unexpected character").is_none());
    }

    #[test]
    fn version_is_the_first_line() {
        assert_eq!(parse_version(VERSION).as_deref(), Some("AIDE 0.19.5"));
        assert!(parse_version("").is_none());
    }

    #[test]
    fn database_path_defaults_when_the_key_is_absent() {
        let path = parse_database_path("report_url=stdout\n", "database_in").unwrap();
        assert_eq!(path, "/var/lib/aide/aide.db");
        let out = parse_database_path("", "database_out").unwrap();
        assert_eq!(out, "/var/lib/aide/aide.db.new");
    }

    #[test]
    fn database_path_is_read_from_the_config_and_stripped_of_file_colon() {
        let conf = "# FeralOS\ndatabase_in = file:/var/lib/aide/custom.db\n";
        assert_eq!(
            parse_database_path(conf, "database_in").unwrap(),
            "/var/lib/aide/custom.db"
        );
    }

    #[test]
    fn database_path_outside_the_state_dir_is_refused() {
        for bad in [
            "database_in=file:/etc/shadow\n",
            "database_in=file:/var/lib/aidefoo/x.db\n",
            "database_in=file:/var/lib/aide/../../etc/shadow\n",
            "database_in=file:relative.db\n",
            "database_in=/var/lib/aide/aide.db\n",
        ] {
            let err = parse_database_path(bad, "database_in").unwrap_err();
            assert_eq!(err.code, ErrorCode::Invalid, "{bad}");
        }
    }

    #[test]
    fn finishing_an_update_replaces_only_on_a_written_database() {
        let dir = std::env::temp_dir().join(format!("ursine-aide-finish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let live = dir.join("aide.db");
        let new = dir.join("aide.db.new");
        std::fs::write(&live, "old baseline").unwrap();
        std::fs::write(&new, "new baseline").unwrap();

        // Exit 18 (IO error): the new file is not trusted, the live one stays.
        assert!(finish_replace(&live, &new, 18, 1).is_err());
        assert_eq!(std::fs::read_to_string(&live).unwrap(), "old baseline");
        assert!(new.exists());

        // Exit 7 (changes reported, database written): swap and keep one slot.
        finish_replace(&live, &new, 7, 1).unwrap();
        assert_eq!(std::fs::read_to_string(&live).unwrap(), "new baseline");
        assert!(!new.exists());
        let slot = crate::backup_configs::slot_path(&live, 0);
        assert_eq!(std::fs::read_to_string(slot).unwrap(), "old baseline");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
