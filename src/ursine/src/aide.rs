//! File integrity screen (SPEC-aide): baseline status, check, create and
//! update. Check and update run as jobs whose output shows in the shared
//! terminal dialog.

use crate::prelude::*;
use cosmic::widget::text::monotext;
use ursine_api::{AideOutcome, AideStatus};

use crate::package_ui::{text_row, ConfirmVm};

/// A button press that starts a daemon job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AideOp {
    Check,
    Create,
    Update,
}

impl AideOp {
    /// Label of the tracked job in the terminal dialog.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Check => "File integrity check",
            Self::Create => "Create file integrity baseline",
            Self::Update => "Update file integrity baseline",
        }
    }
}

#[derive(Debug, Default)]
pub struct AideState {
    pub busy: bool,
    /// A job started from this screen is still running.
    pub action_busy: bool,
    pub loaded: bool,
    pub status: Option<AideStatus>,
    /// Baseline replacement waiting for confirmation.
    pub pending_update: bool,
    pub error: Option<String>,
    pub message: Option<String>,
}

impl AideState {
    pub fn apply_status(&mut self, status: AideStatus) {
        self.status = Some(status);
        self.loaded = true;
        self.busy = false;
    }

    /// Pending baseline replacement as modal data (rendered by `Application::dialog`).
    pub(crate) fn pending_confirm(&self) -> Option<ConfirmVm<'_>> {
        self.pending_update.then(|| ConfirmVm {
            title: "Confirm".to_string(),
            rows: vec![(
                "Action".to_string(),
                text_row(
                    "Replace the baseline? Every file as it is now becomes the trusted \
                    reference, so changes made before this point stop being reported. \
                    The old baseline is kept as one backup copy.",
                ),
            )],
            confirm: Message::AideOpConfirmed,
            cancel: Message::AideOpCancelled,
            armed: !self.action_busy,
            destructive: true,
        })
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut items = vec![ui::header(
            "File integrity",
            (!self.busy && !self.action_busy).then_some(Message::OpenAide),
        )];
        items.extend(ui::status(
            self.error.as_ref(),
            self.message.as_deref(),
            None,
            None,
        ));
        if self.busy {
            items.push(text("Reading the file integrity baseline…").into());
            return scrollable(column(items).spacing(16).padding(24)).into();
        }
        let Some(status) = &self.status else {
            items.push(text("File integrity status could not be loaded.").into());
            return scrollable(column(items).spacing(16).padding(24)).into();
        };
        let idle = !self.action_busy;

        items.push(text::title3("Status").into());
        items.push(
            text(if status.database_exists {
                format!("Baseline: {}", status.database)
            } else {
                format!("No baseline yet ({} is missing)", status.database)
            })
            .into(),
        );
        if let Some(millis) = status.database_modified_millis {
            items.push(text(format!("Baseline written: {}", format_millis(millis))).into());
        }
        items.push(
            text(status.version.as_ref().map_or_else(
                || "Tool version unknown".to_string(),
                |version| format!("Tool: {version}"),
            ))
            .into(),
        );
        match &status.last_check {
            None => items.push(text("No check has run yet.").into()),
            Some(check) => {
                items.push(
                    text(format!(
                        "Last check: {}{}",
                        outcome_text(check.outcome),
                        check
                            .finished_millis
                            .map(|millis| format!(" at {}", format_millis(millis)))
                            .unwrap_or_default()
                    ))
                    .into(),
                );
                if check.outcome == AideOutcome::Changes {
                    items.push(
                        text(format!(
                            "Added {}, removed {}, changed {} (details in the check output)",
                            check.added, check.removed, check.changed
                        ))
                        .into(),
                    );
                }
            }
        }

        items.push(text::title3("Actions").into());
        if status.database_exists {
            items.push(
                row(vec![
                    button::standard("Check now")
                        .on_press_maybe(idle.then_some(Message::AideOpRequested(AideOp::Check)))
                        .into(),
                    button::destructive("Update baseline")
                        .on_press_maybe(idle.then_some(Message::AideOpRequested(AideOp::Update)))
                        .into(),
                ])
                .spacing(8)
                .into(),
            );
        } else {
            items.push(
                button::suggested("Create baseline")
                    .on_press_maybe(idle.then_some(Message::AideOpRequested(AideOp::Create)))
                    .into(),
            );
        }
        items.push(
            monotext("Check compares the files with the baseline and changes nothing. Update baseline accepts the current files as the new reference.")
                .into(),
        );
        scrollable(column(items).spacing(16).padding(24)).into()
    }
}

fn outcome_text(outcome: AideOutcome) -> &'static str {
    match outcome {
        AideOutcome::Clean => "no differences",
        AideOutcome::Changes => "differences found",
        AideOutcome::Error => "failed",
        AideOutcome::Unknown => "result not recognised",
    }
}

/// Epoch milliseconds as UTC `YYYY-MM-DD HH:MM` (no timezone database here;
/// the daemon reports UTC and the label says so).
fn format_millis(millis: i64) -> String {
    let secs = millis.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let minute_of_day = secs.rem_euclid(86_400) / 60;
    // Civil-from-days (Howard Hinnant), proleptic Gregorian.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        minute_of_day / 60,
        minute_of_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn millis_render_as_utc_calendar_time() {
        assert_eq!(format_millis(0), "1970-01-01 00:00 UTC");
        // 2026-11-29 00:00:00 UTC is day 20786 after the epoch
        assert_eq!(format_millis(1_795_910_400_000), "2026-11-29 00:00 UTC");
        assert_eq!(format_millis(1_795_927_380_000), "2026-11-29 04:43 UTC");
    }
}
