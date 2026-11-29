//! Runtime detection screen (SPEC-tracee): service state, the latest
//! detections (or every event), a filter box. Read only.

use crate::prelude::*;
use ursine_api::tracee::{TraceeEvent, TraceeStatus};

/// Events requested per load; the daemon clamps the same value.
pub const PAGE_EVENTS: u32 = 100;

#[derive(Debug, Default)]
pub struct TraceeState {
    pub status: Option<TraceeStatus>,
    pub events: Vec<TraceeEvent>,
    /// The daemon scanned only the tail of the log.
    pub truncated: bool,
    /// Every event instead of signature detections only.
    pub show_all: bool,
    /// Text in the filter box, and the filter the list was loaded with.
    pub filter_input: String,
    pub filter: String,
    pub busy: bool,
    pub error: Option<String>,
}

/// Words for how long ago an event happened (`now` and `then` in Unix ms).
pub fn when(then: Option<u64>, now: u64) -> String {
    let Some(then) = then else {
        return "time unknown".to_string();
    };
    let secs = now.saturating_sub(then) / 1000;
    let (count, unit) = match secs {
        0..=59 => return "just now".to_string(),
        60..=3599 => (secs / 60, "minute"),
        3600..=86_399 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

/// One list row: when, severity, event name, process and its description.
pub fn event_row(event: &TraceeEvent, now: u64) -> String {
    let mut parts = vec![when(event.timestamp_millis, now)];
    if let Some(severity) = event.severity {
        parts.push(format!("severity {severity}"));
    }
    if !event.event_name.is_empty() {
        parts.push(event.event_name.clone());
    }
    if let Some(process) = &event.process_name {
        match event.pid {
            Some(pid) => parts.push(format!("process {process} ({pid})")),
            None => parts.push(format!("process {process}")),
        }
    }
    if let Some(container) = &event.container {
        parts.push(format!("container {container}"));
    }
    let mut line = parts.join(" · ");
    if let Some(description) = &event.description {
        line.push('\n');
        line.push_str(description);
    }
    line
}

impl TraceeState {
    pub fn view(&self) -> Element<'_, Message> {
        let mut items = vec![ui::header(
            "Runtime detection",
            (!self.busy).then_some(Message::OpenTracee),
        )];
        items.extend(ui::status(
            self.error.as_ref(),
            None,
            self.busy.then_some("Reading…"),
            None,
        ));

        items.push(self.service_card());

        items.push(
            row(vec![
                toggler(self.show_all)
                    .on_toggle(Message::TraceeShowAllToggled)
                    .into(),
                text(if self.show_all {
                    "Showing every event"
                } else {
                    "Showing detections only"
                })
                .into(),
            ])
            .spacing(8)
            .align_y(cosmic::iced::Alignment::Center)
            .into(),
        );

        items.push(
            row(vec![
                text_input("Filter the log text", &self.filter_input)
                    .on_input(Message::TraceeFilterChanged)
                    .on_submit(|_| Message::TraceeFilterApply)
                    .width(Length::Fill)
                    .into(),
                button::text("Apply filter")
                    .on_press_maybe((!self.busy).then_some(Message::TraceeFilterApply))
                    .into(),
            ])
            .spacing(8)
            .into(),
        );

        items.push(self.event_list());
        scrollable(column(items).spacing(16).padding(24)).into()
    }

    /// Running state, process, log file and the configured arguments.
    fn service_card(&self) -> Element<'_, Message> {
        let Some(status) = &self.status else {
            return text("Reading the service state…").into();
        };
        let state = match status.pid {
            Some(pid) if status.running => format!("Running (process {pid})"),
            _ => "Not running".to_string(),
        };
        let log = match (&status.log, status.log_modified_millis) {
            (Some(path), Some(millis)) => {
                format!(
                    "Log: {path}, last written {}",
                    when(Some(millis), now_millis())
                )
            }
            (Some(path), None) => format!("Log: {path}"),
            _ => "No log file yet.".to_string(),
        };
        let args = format!(
            "TRACEE_ARGS=\"{}\" (read only; changing it is not offered yet)",
            status.args
        );
        column(vec![
            text(state).size(18).into(),
            text(log).into(),
            text(args).into(),
        ])
        .spacing(4)
        .into()
    }

    fn event_list(&self) -> Element<'_, Message> {
        if self.status.is_none() && self.events.is_empty() {
            return text("").into();
        }
        if self.events.is_empty() {
            let note = if self.show_all {
                "No events in the scanned part of the log."
            } else {
                "No detections in the scanned part of the log."
            };
            return text(note).into();
        }
        let now = now_millis();
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        if self.truncated {
            items.push(
                text("Only the newest part of the log is shown; older events were not read.")
                    .into(),
            );
        }
        // Newest first on screen; the daemon returns oldest first.
        for event in self.events.iter().rev() {
            items.push(
                container(text(event_row(event, now)))
                    .class(cosmic::theme::Container::Background)
                    .padding(8)
                    .width(Length::Fill)
                    .into(),
            );
        }
        scrollable(column(items).spacing(6))
            .height(Length::Fixed(420.0))
            .width(Length::Fill)
            .into()
    }
}

/// Wall clock in Unix milliseconds for the relative times.
fn now_millis() -> u64 {
    crate::packages::now_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event() -> TraceeEvent {
        TraceeEvent {
            timestamp_millis: Some(1_000_000),
            event_name: "ptrace_code_injection".into(),
            process_name: Some("sh".into()),
            pid: Some(4242),
            container: None,
            severity: Some(3),
            description: Some("Possible code injection.".into()),
            raw: String::new(),
        }
    }

    #[test]
    fn relative_times_are_plain_words() {
        assert_eq!(when(None, 5), "time unknown");
        assert_eq!(when(Some(1_000_000), 1_000_000 + 30_000), "just now");
        assert_eq!(when(Some(0), 60_000), "1 minute ago");
        assert_eq!(when(Some(0), 7_200_000), "2 hours ago");
        assert_eq!(when(Some(0), 2 * 86_400_000), "2 days ago");
    }

    #[test]
    fn row_names_severity_event_process_and_description() {
        let row = event_row(&event(), 1_000_000 + 120_000);
        assert_eq!(
            row,
            "2 minutes ago · severity 3 · ptrace_code_injection · process sh (4242)\nPossible code injection."
        );
    }

    #[test]
    fn row_without_metadata_keeps_only_what_the_line_has() {
        let plain = TraceeEvent {
            timestamp_millis: None,
            event_name: String::new(),
            process_name: None,
            pid: None,
            container: Some("abc".into()),
            severity: None,
            description: None,
            raw: "tracee: started".into(),
        };
        assert_eq!(event_row(&plain, 0), "time unknown · container abc");
    }

    #[test]
    fn view_renders_every_state() {
        let mut state = TraceeState::default();
        let _ = state.view();
        state.status = Some(TraceeStatus {
            running: true,
            pid: Some(4242),
            log: Some("/var/log/dinit/tracee.log".into()),
            log_modified_millis: Some(1),
            args: "--output json".into(),
        });
        let _ = state.view();
        state.events = vec![event()];
        state.truncated = true;
        let _ = state.view();
        state.events.clear();
        state.show_all = true;
        let _ = state.view();
        state.error = Some("read failed".into());
        let _ = state.view();
    }
}
