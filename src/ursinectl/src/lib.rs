//! `ursinectl` — the root CLI.
//!
//! In-process host of `ursine-core`: builds the same `Daemon` the system
//! service uses and drives `Daemon::handle` directly, so every gate,
//! validation and audit line is identical to the GUI path. Works inside a
//! `FeralOS` chroot (no dinit, no socket): every path is absolute and resolves
//! against the chroot root. Hard root gate — the CLI never runs as non-root.

#![allow(clippy::print_stdout, clippy::print_stderr)] // CLI output is the interface

pub mod cli;
pub mod daemon;
pub mod root;

use std::io::Write;

use ursine_api::{Action, ModuleId, Request, RequestBody, ResponseBody, SessionToken};
use ursine_core::dispatch::Daemon;

/// Exit code: usage error, root gate, missing confirmation.
pub const EXIT_USAGE: u8 = 2;

/// Issue an in-process session token for the root principal.
///
/// Root is superuser: the principal carries `wheel` unconditionally so
/// config actions are not hostage to `/etc/group` wording on minimal chroot
/// installs. This grants nothing the euid-0 gate has not already granted.
///
/// `read_only` is the `--read-only` flag: the token then carries the same
/// scope a remote client asks for in the handshake, so the daemon's refusal
/// for mutating actions applies to the in-process path too. The client id is
/// fixed here because `ursinectl` never sends an `auth` envelope — it issues
/// its token directly — and the audit log should still say which program ran
/// the action.
pub fn issue_token(daemon: &Daemon, read_only: bool) -> SessionToken {
    let principal = ursine_api::Principal::local("root", vec!["wheel".to_string()]);
    let (token, _expires) =
        daemon
            .sessions
            .issue(principal, read_only, Some("ursinectl".to_string()));
    token
}

/// Root peer identity for in-process calls (euid 0 was verified by the gate).
pub fn root_peer() -> ursine_core::auth::PeerInfo {
    ursine_core::auth::PeerInfo {
        uid: 0,
        user: "root".to_string(),
    }
}

/// One authenticated in-process call through the shared dispatch path.
pub async fn call(
    daemon: &Daemon,
    token: &SessionToken,
    peer: &ursine_core::auth::PeerInfo,
    module: ModuleId,
    action: Action,
    as_user: Option<String>,
) -> Result<serde_json::Value, ursine_api::ApiError> {
    let req = Request {
        v: ursine_api::PROTOCOL_VERSION,
        id: Some(1),
        token: Some(token.clone()),
        body: RequestBody::Call {
            module,
            action,
            as_user,
        },
    };
    match daemon.handle(req, peer).await.body {
        ResponseBody::Ok { result } => Ok(result),
        ResponseBody::Err { error } => Err(error),
        ResponseBody::AuthOk { .. } => Err(ursine_api::ApiError::internal(
            "unexpected auth response for an in-process call",
        )),
    }
}

/// Stream a package-mutation job to `out` (terminal text, never a bar).
///
/// Polls `job_output` through the same dispatch path until the job is
/// closed, then returns the job exit code (`1` when the worker died without
/// a status). The daemon's own registry is untouched: `ursinectl` keeps its
/// jobs under `/run/ursinectl/jobs`.
pub async fn stream_job(
    daemon: &Daemon,
    token: &SessionToken,
    peer: &ursine_core::auth::PeerInfo,
    job_id: &str,
    out: &mut impl Write,
) -> Result<i32, ursine_api::ApiError> {
    let mut offset = 0u64;
    loop {
        let result = call(
            daemon,
            token,
            peer,
            ModuleId::System,
            Action::JobOutput {
                job_id: job_id.to_string(),
                offset,
            },
            None,
        )
        .await?;
        let poll: ursine_api::JobOutput = serde_json::from_value(result)
            .map_err(|e| ursine_api::ApiError::internal(format!("decode job output: {e}")))?;
        if !poll.lines.is_empty() {
            out.write_all(poll.lines.as_bytes())
                .map_err(|e| ursine_api::ApiError::internal(format!("write output: {e}")))?;
            let _ = out.flush();
        }
        offset = poll.offset;
        match poll.status {
            ursine_api::JobStatus::Running => {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            }
            ursine_api::JobStatus::Done => {
                if poll.truncated {
                    eprintln!("note: job output truncated at the log size cap");
                }
                let code = poll.exit_code.unwrap_or(1);
                if code != 0 {
                    if let Some(failure) = poll.failure {
                        eprintln!("job failed: {}", failure.as_str());
                    }
                }
                return Ok(code);
            }
        }
    }
}

/// Human error block for stderr: `error[<code>]: <message>` plus the `fix`.
///
/// The wire code sits in the brackets so a shell script can branch on it the
/// same way it would read `code` from the JSON form. The `fix` line appears
/// only when the daemon sent one.
pub fn error_human(error: &ursine_api::ApiError) -> String {
    let mut text = format!("error[{}]: {}\n", error.code.as_str(), error.message);
    if let Some(fix) = &error.fix {
        text.push_str(&format!("fix: {fix}\n"));
    }
    text
}

/// `--json` error object: the wire `ApiError` on one line, for stderr.
///
/// `--json` selects the shape, not the stream: stdout carries only results, so
/// a script reads the failed call's `code`, `message` and `fix` from stderr as
/// one JSON document.
pub fn error_json(error: &ursine_api::ApiError) -> String {
    serde_json::to_string(error).unwrap_or_else(|_| {
        // Encoding a plain struct cannot fail in practice; a panic here would
        // hide the failure the caller is about to report.
        "{\"code\":\"internal\",\"message\":\"the error could not be encoded\"}".to_string()
    })
}

/// Process exit code for a call that succeeded at the API level.
///
/// Returns `1` when the response reports `valid: false` (`niri validate`
/// rejected the config), else `0`. Only an explicit boolean `false` counts —
/// any other response keeps the success exit code.
pub fn response_exit_code(value: &serde_json::Value) -> u8 {
    u8::from(value.get("valid").and_then(serde_json::Value::as_bool) == Some(false))
}

#[cfg(test)]
mod tests {
    use super::{error_human, error_json, response_exit_code};
    use serde_json::json;
    use ursine_api::ApiError;

    #[test]
    fn valid_false_exits_one() {
        assert_eq!(response_exit_code(&json!({"valid": false})), 1);
        assert_eq!(
            response_exit_code(&json!({
                "valid": false, "errors": [{"message": "unexpected node"}]
            })),
            1
        );
    }

    #[test]
    fn valid_true_and_absent_exit_zero() {
        assert_eq!(response_exit_code(&json!({"valid": true})), 0);
        assert_eq!(response_exit_code(&json!({"exists": true})), 0);
        assert_eq!(response_exit_code(&json!({"valid": "false"})), 0);
    }

    #[test]
    fn error_forms_carry_the_wire_code() {
        let error = ApiError::internal("apk exited 1").with_fix("rerun the action");
        assert_eq!(
            error_human(&error),
            "error[internal]: apk exited 1\nfix: rerun the action\n"
        );
        // No fix: one line, no trailing empty `fix:`.
        assert_eq!(
            error_human(&ApiError::internal("apk exited 1")),
            "error[internal]: apk exited 1\n"
        );
        let json: serde_json::Value = serde_json::from_str(&error_json(&error)).unwrap();
        assert_eq!(json["code"], "internal");
        assert_eq!(json["message"], "apk exited 1");
        assert_eq!(json["fix"], "rerun the action");
    }
}
