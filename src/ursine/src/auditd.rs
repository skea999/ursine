//! System audit screen (SPEC-auditd): kernel audit status, the loaded
//! rules, a search over the audit logs and the `aureport` summaries.
//! Read-only: nothing here changes the audit configuration.

use crate::prelude::*;
use cosmic::widget::text::monotext;
use ursine_api::{AuditdCount, AuditdReport, AuditdSearch, AuditdStatus};

/// The time-window dropdown: label and the `ausearch` keyword (`None` = any
/// time). Free dates are not offered; the daemon accepts keywords only.
pub const SINCE_CHOICES: [(&str, Option<&str>); 8] = [
    ("Any time", None),
    ("Recent", Some("recent")),
    ("This hour", Some("this-hour")),
    ("Today", Some("today")),
    ("Yesterday", Some("yesterday")),
    ("This week", Some("this-week")),
    ("This month", Some("this-month")),
    ("Since boot", Some("boot")),
];

#[derive(Debug, Default)]
pub struct AuditdState {
    pub status: Option<AuditdStatus>,
    pub report: Option<AuditdReport>,
    /// The status and report read is in flight.
    pub busy: bool,
    /// A search is in flight.
    pub searching: bool,
    pub error: Option<String>,
    pub message: Option<String>,
    pub key_input: String,
    pub type_input: String,
    pub since_index: usize,
    pub failed_only: bool,
    /// Last search result; `None` until the first search.
    pub events: Option<AuditdSearch>,
}

/// Human line for the enabled flag of `auditctl -s`.
pub fn enabled_label(status: &AuditdStatus) -> &'static str {
    match status.enabled {
        0 => "Audit system: disabled",
        1 => "Audit system: enabled",
        _ => "Audit system: enabled and locked until the next reboot",
    }
}

/// The search form values as the daemon takes them (blank means no filter).
pub fn query_from(
    key: &str,
    message_type: &str,
    since_index: usize,
) -> (Option<String>, Option<String>, Option<String>) {
    let blank = |text: &str| {
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let since = SINCE_CHOICES
        .get(since_index)
        .and_then(|(_, keyword)| keyword.map(str::to_owned));
    (blank(key), blank(message_type), since)
}

impl AuditdState {
    /// Store a fresh status and report.
    pub fn apply_overview(&mut self, status: AuditdStatus, report: AuditdReport) {
        self.status = Some(status);
        self.report = Some(report);
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut items = vec![ui::header(
            "System audit",
            (!self.busy).then_some(Message::OpenAuditd),
        )];
        items.extend(ui::status(
            self.error.as_ref(),
            self.message.as_deref(),
            self.busy.then_some("Reading the audit state…"),
            None,
        ));

        if let Some(status) = &self.status {
            items.push(text::title3("Status").into());
            items.push(text(enabled_label(status)).into());
            items.push(
                text(format!(
                    "Lost events: {}   Backlog: {} of {}   Failure mode: {}",
                    status.lost,
                    status.backlog,
                    status.backlog_limit,
                    match status.failure {
                        0 => "silent",
                        1 => "kernel log",
                        _ => "panic",
                    }
                ))
                .into(),
            );
            items.push(text::title3("Loaded rules").into());
            if status.rules.is_empty() {
                items.push(text("No audit rules are loaded.").into());
            } else {
                items.push(monotext(status.rules.join("\n")).into());
            }
        }

        items.push(text::title3("Search the audit log").into());
        items.push(
            row(vec![
                text_input("key, e.g. identity", &self.key_input)
                    .on_input(Message::AuditKeyChanged)
                    .width(Length::Fill)
                    .into(),
                text_input("type, e.g. USER_LOGIN", &self.type_input)
                    .on_input(Message::AuditTypeChanged)
                    .width(Length::Fill)
                    .into(),
            ])
            .spacing(8)
            .into(),
        );
        let since_labels: Vec<String> = SINCE_CHOICES
            .iter()
            .map(|(label, _)| (*label).to_owned())
            .collect();
        items.push(
            row(vec![
                dropdown(
                    since_labels,
                    Some(self.since_index),
                    Message::AuditSinceSelected,
                )
                .into(),
                toggler(self.failed_only)
                    .on_toggle(Message::AuditFailedToggled)
                    .into(),
                text("Failed events only").into(),
                button::text("Search")
                    .on_press_maybe((!self.searching).then_some(Message::AuditSearchRun))
                    .into(),
            ])
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .into(),
        );
        if self.searching {
            items.push(text("Searching…").into());
        }
        if let Some(search) = &self.events {
            if search.events.is_empty() {
                items.push(text("No matching events.").into());
            } else {
                let mut lines = search.events.join("\n");
                if search.truncated {
                    lines.push_str("\n(older matches were left out; narrow the search)");
                }
                items.push(
                    scrollable(
                        container(monotext(lines))
                            .padding(8)
                            .class(cosmic::theme::Container::Background),
                    )
                    .height(Length::Fixed(260.0))
                    .into(),
                );
            }
        }

        if let Some(report) = &self.report {
            items.push(text::title3("Summary").into());
            items.extend(count_rows(&report.summary, "No events in the audit logs."));
            items.push(text::title3("Failed authentications by account").into());
            items.extend(count_rows(
                &report.failed_auth,
                "No failed authentications.",
            ));
            items.push(text::title3("Executables with events").into());
            items.extend(count_rows(&report.executables, "No executables recorded."));
        }
        scrollable(column(items).spacing(12).padding(24)).into()
    }
}

/// One `count  name` line per row, or the empty-table text.
fn count_rows<'a>(rows: &[AuditdCount], empty: &str) -> Vec<Element<'a, Message>> {
    if rows.is_empty() {
        return vec![text(empty.to_owned()).into()];
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|count| format!("{:>8}  {}", count.value, count.name))
        .collect();
    vec![monotext(lines.join("\n")).into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_flag_reads_as_plain_words() {
        let mut status = AuditdStatus {
            enabled: 0,
            immutable: false,
            pid: 0,
            backlog: 0,
            backlog_limit: 8192,
            lost: 0,
            failure: 1,
            rules: Vec::new(),
        };
        assert_eq!(enabled_label(&status), "Audit system: disabled");
        status.enabled = 2;
        assert!(enabled_label(&status).contains("locked"));
    }

    #[test]
    fn blank_fields_are_no_filter_and_since_maps_to_keywords() {
        assert_eq!(query_from("  ", "", 0), (None, None, None));
        assert_eq!(
            query_from("identity", "USER_LOGIN", 2),
            (
                Some("identity".to_owned()),
                Some("USER_LOGIN".to_owned()),
                Some("this-hour".to_owned())
            )
        );
    }

    #[test]
    fn view_renders_every_state_without_panicking() {
        let mut state = AuditdState::default();
        let _ = state.view();
        state.apply_overview(
            AuditdStatus {
                enabled: 2,
                immutable: true,
                pid: 1,
                backlog: 0,
                backlog_limit: 8192,
                lost: 3,
                failure: 1,
                rules: vec!["-w /etc/shadow -p wa -k identity".to_owned()],
            },
            AuditdReport {
                summary: vec![AuditdCount {
                    name: "Number of logins".to_owned(),
                    value: 1,
                }],
                failed_auth: Vec::new(),
                executables: Vec::new(),
            },
        );
        state.events = Some(AuditdSearch {
            events: vec!["At 22:15:00 11/14/23 system".to_owned()],
            truncated: true,
        });
        state.error = Some("boom".to_owned());
        let _ = state.view();
    }
}
