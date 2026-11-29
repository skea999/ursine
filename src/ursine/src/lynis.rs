//! Security report screen (SPEC-lynis): the last lynis report with its
//! hardening index, warnings and suggestions, plus "Run audit now". The
//! audit runs as a daemon job, so its terminal output shows in the shared
//! job dialog and the report reloads when the job finishes.

use crate::prelude::*;
use ursine_api::{LynisFinding, LynisReport};

#[derive(Debug, Default)]
pub struct LynisState {
    /// The report is being read.
    pub busy: bool,
    /// An audit job was requested or is running (its output is the job dialog).
    pub action_busy: bool,
    /// Last loaded report (`None` until the first read finishes).
    pub report: Option<LynisReport>,
    pub error: Option<String>,
    pub message: Option<String>,
}

impl LynisState {
    pub fn view(&self) -> Element<'_, Message> {
        let idle = !self.busy && !self.action_busy;
        let mut items = vec![ui::header(
            "Security report",
            idle.then_some(Message::OpenLynis),
        )];
        items.extend(ui::status(
            self.error.as_ref(),
            self.message.as_deref(),
            self.busy.then_some("Reading the report…"),
            None,
        ));
        items.push(
            button::suggested("Run audit now")
                .on_press_maybe(idle.then_some(Message::LynisAuditRequested))
                .into(),
        );

        match &self.report {
            None => {}
            Some(report) if !report.exists => {
                items.push(text("No report yet. Run an audit to create one.").into());
            }
            Some(report) => report_items(report, &mut items),
        }
        scrollable(column(items).spacing(16).padding(24)).into()
    }
}

/// The index, the run details, then the two finding lists.
fn report_items<'a>(report: &'a LynisReport, items: &mut Vec<Element<'a, Message>>) {
    let index = report
        .hardening_index
        .map_or_else(|| "—".to_string(), |index| index.to_string());
    items.push(text::title1(index).into());
    items.push(text("Hardening index (0 to 100)").into());

    let mut details = Vec::new();
    if let Some(version) = &report.lynis_version {
        details.push(format!("Lynis {version}"));
    }
    if let Some(tests) = report.tests_performed {
        details.push(format!("{tests} tests"));
    }
    if let Some(finished) = &report.report_finished {
        details.push(format!("finished {finished} (local time)"));
    }
    if !details.is_empty() {
        items.push(text(details.join(" · ")).into());
    }

    items.push(text::title3(format!("Warnings ({})", report.warnings.len())).into());
    items.push(finding_list(&report.warnings));
    items.push(text::title3(format!("Suggestions ({})", report.suggestions.len())).into());
    items.push(finding_list(&report.suggestions));
}

/// One test per block: ID and text, then the detail and the fix when lynis
/// printed them.
fn finding_list(findings: &[LynisFinding]) -> Element<'_, Message> {
    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    for finding in findings {
        rows.push(selectable_text(format!("{}  {}", finding.test_id, finding.text)).into());
        if let Some(details) = &finding.details {
            rows.push(selectable_text(format!("Details: {details}")).into());
        }
        if let Some(solution) = &finding.solution {
            rows.push(selectable_text(format!("Solution: {solution}")).into());
        }
    }
    if rows.is_empty() {
        return text("None.").into();
    }
    column(rows).spacing(4).into()
}
