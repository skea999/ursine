//! Login protection screen (SPEC-fail2ban): the fail2ban server state, one
//! card per jail with its banned addresses (Unban per address), a ban form
//! and the Ursine-owned settings form. Every change shows its confirmation
//! first.

use crate::prelude::*;
use ursine_api::{Fail2banJail, Fail2banSettings, Fail2banStatus};

use crate::package_ui::{text_row, ConfirmVm};

/// Where the settings are written (shown in the confirmation).
const SETTINGS_FILE: &str = "/etc/fail2ban/jail.d/90-ursine.conf";

/// The settings a save sends. `None` keeps the saved value; an empty
/// `ignoreip` list removes Ursine's list, so the package's own list applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsPatch {
    pub bantime: Option<String>,
    pub findtime: Option<String>,
    pub maxretry: Option<u32>,
    pub ignoreip: Option<Vec<String>>,
}

/// A confirmed change (drives the confirmation text and the daemon call).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail2banOp {
    Ban { jail: String, ip: String },
    Unban { jail: String, ip: String },
    Save(SettingsPatch),
}

impl Fail2banOp {
    /// The sentence the confirmation shows.
    pub fn confirm_text(&self) -> String {
        match self {
            Self::Ban { jail, ip } => format!(
                "Ban {ip} in jail {jail}? Traffic from that address is dropped until the ban ends or is lifted."
            ),
            Self::Unban { jail, ip } => format!("Lift the ban on {ip} in jail {jail}?"),
            Self::Save(patch) => format!(
                "Write {SETTINGS_FILE}? The file is config-tested first; if fail2ban rejects it, \
                the previous file is restored. A running server reloads the new values. \
                Ban time: {}. Find time: {}. Max retries: {}. Ignored: {}.",
                shown(patch.bantime.as_deref()),
                shown(patch.findtime.as_deref()),
                patch
                    .maxretry
                    .map_or_else(|| "kept".to_string(), |value| value.to_string()),
                patch
                    .ignoreip
                    .as_ref()
                    .map_or_else(|| "kept".to_string(), |list| list.join(", ")),
            ),
        }
    }
}

fn shown(value: Option<&str>) -> &str {
    value.unwrap_or("kept")
}

/// The form inputs, for [`Message::Fail2banInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail2banField {
    Bantime,
    Findtime,
    Maxretry,
    Ignoreip,
    BanJail,
    BanIp,
}

#[derive(Debug, Default)]
pub struct Fail2banState {
    pub busy: bool,
    pub action_busy: bool,
    pub loaded: bool,
    pub status: Option<Fail2banStatus>,
    pub bantime_input: String,
    pub findtime_input: String,
    pub maxretry_input: String,
    /// Addresses or networks separated by spaces or commas.
    pub ignoreip_input: String,
    pub ban_jail_input: String,
    pub ban_ip_input: String,
    /// Change waiting for confirmation.
    pub pending: Option<Fail2banOp>,
    pub error: Option<String>,
    pub message: Option<String>,
}

impl Fail2banState {
    /// Full reload: the settings inputs take the saved values again.
    pub fn apply_loaded(&mut self, status: Fail2banStatus, settings: &Fail2banSettings) {
        self.status = Some(status);
        self.loaded = true;
        self.bantime_input = settings.bantime.clone().unwrap_or_default();
        self.findtime_input = settings.findtime.clone().unwrap_or_default();
        self.maxretry_input = settings
            .maxretry
            .map_or_else(String::new, |value| value.to_string());
        self.ignoreip_input = settings.ignoreip.join(" ");
        self.pending = None;
        self.action_busy = false;
        self.busy = false;
    }

    pub fn input(&mut self, field: Fail2banField, value: String) {
        match field {
            Fail2banField::Bantime => self.bantime_input = value,
            Fail2banField::Findtime => self.findtime_input = value,
            Fail2banField::Maxretry => self.maxretry_input = value,
            Fail2banField::Ignoreip => self.ignoreip_input = value,
            Fail2banField::BanJail => self.ban_jail_input = value,
            Fail2banField::BanIp => self.ban_ip_input = value,
        }
    }

    /// The save the form describes, or `None` while the max retries field
    /// is not a whole number (the save button stays disabled).
    pub fn save_op(&self) -> Option<Fail2banOp> {
        let maxretry = match self.maxretry_input.trim() {
            "" => None,
            value => Some(value.parse::<u32>().ok()?),
        };
        Some(Fail2banOp::Save(SettingsPatch {
            bantime: non_empty(&self.bantime_input),
            findtime: non_empty(&self.findtime_input),
            maxretry,
            ignoreip: Some(
                self.ignoreip_input
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .filter(|entry| !entry.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
        }))
    }

    pub fn view(&self) -> Element<'_, Message> {
        let idle = !self.busy && !self.action_busy;
        let mut items = vec![ui::header(
            "Login protection",
            idle.then_some(Message::OpenFail2ban),
        )];
        items.extend(ui::status(
            self.error.as_ref(),
            self.message.as_deref(),
            self.busy.then_some("Reading login protection…"),
            self.action_busy.then_some("Applying…"),
        ));
        let Some(status) = &self.status else {
            if !self.busy {
                items.push(text("Login protection state could not be loaded.").into());
            }
            return scrollable(column(items).spacing(16).padding(24)).into();
        };
        if !status.running {
            items.push(
                text("The fail2ban server is not running. Start the fail2ban service from the Services screen to see jails and banned addresses.")
                    .into(),
            );
        } else if status.jails.is_empty() {
            items.push(text("The server runs with no jails.").into());
        }
        for jail in &status.jails {
            items.push(jail_card(jail, idle));
        }
        items.push(self.ban_form(idle));
        items.push(self.settings_form(idle));
        scrollable(column(items).spacing(16).padding(24)).into()
    }

    fn ban_form(&self, idle: bool) -> Element<'_, Message> {
        let ready =
            idle && !self.ban_jail_input.trim().is_empty() && !self.ban_ip_input.trim().is_empty();
        let op = ready.then(|| {
            Message::Fail2banRequest(Fail2banOp::Ban {
                jail: self.ban_jail_input.trim().to_owned(),
                ip: self.ban_ip_input.trim().to_owned(),
            })
        });
        column(vec![
            text::title3("Ban an address").into(),
            text(
                "The jail name must match one listed above. The address is checked before the ban.",
            )
            .into(),
            row(vec![
                text_input("jail", &self.ban_jail_input)
                    .on_input(|value| Message::Fail2banInput(Fail2banField::BanJail, value))
                    .width(Length::Fill)
                    .into(),
                text_input("203.0.113.9", &self.ban_ip_input)
                    .on_input(|value| Message::Fail2banInput(Fail2banField::BanIp, value))
                    .width(Length::Fill)
                    .into(),
                button::suggested("Ban address").on_press_maybe(op).into(),
            ])
            .spacing(8)
            .width(Length::Fill)
            .into(),
        ])
        .spacing(8)
        .into()
    }

    fn settings_form(&self, idle: bool) -> Element<'_, Message> {
        let save = if idle {
            self.save_op().map(Message::Fail2banRequest)
        } else {
            None
        };
        let retry_hint = if self.maxretry_input.trim().is_empty()
            || self.maxretry_input.trim().parse::<u32>().is_ok()
        {
            "Leave a field empty to keep its saved value."
        } else {
            "Max retries must be a whole number from 1 to 100."
        };
        column(vec![
            text::title3("Settings").into(),
            text(format!(
                "Saved in {SETTINGS_FILE}. Values here override the package defaults."
            ))
            .into(),
            labeled(
                "Ban time",
                text_input("1h, 600, -1 for forever", &self.bantime_input)
                    .on_input(|value| Message::Fail2banInput(Fail2banField::Bantime, value))
                    .width(Length::Fixed(280.0)),
            ),
            labeled(
                "Find time",
                text_input("10m", &self.findtime_input)
                    .on_input(|value| Message::Fail2banInput(Fail2banField::Findtime, value))
                    .width(Length::Fixed(280.0)),
            ),
            labeled(
                "Max retries",
                text_input("5", &self.maxretry_input)
                    .on_input(|value| Message::Fail2banInput(Fail2banField::Maxretry, value))
                    .width(Length::Fixed(280.0)),
            ),
            labeled(
                "Ignored addresses",
                text_input("127.0.0.1/8 ::1", &self.ignoreip_input)
                    .on_input(|value| Message::Fail2banInput(Fail2banField::Ignoreip, value))
                    .width(Length::Fill),
            ),
            text(retry_hint).into(),
            text("A saved ignored list replaces the package list; Ursine always keeps 127.0.0.1/8 and ::1 in it.")
                .into(),
            button::suggested("Save settings").on_press_maybe(save).into(),
        ])
        .spacing(8)
        .into()
    }

    /// Pending change as modal data (every confirmation renders in the modal).
    pub(crate) fn pending_confirm(&self) -> Option<ConfirmVm<'_>> {
        let op = self.pending.as_ref()?;
        Some(ConfirmVm {
            title: "Confirm login protection change".to_string(),
            rows: vec![("Consequences".to_string(), text_row(op.confirm_text()))],
            confirm: Message::Fail2banConfirmed,
            cancel: Message::Fail2banCancelled,
            armed: !self.action_busy && !self.busy,
            destructive: false,
        })
    }
}

/// One jail: its counters, the files it watches and one Unban per address.
fn jail_card(jail: &Fail2banJail, idle: bool) -> Element<'_, Message> {
    let mut items: Vec<Element<'_, Message>> = vec![
        text::title3(format!("Jail {}", jail.name)).into(),
        text(format!(
            "Currently failed: {}. Total failed: {}. Currently banned: {}. Total banned: {}.",
            jail.currently_failed, jail.total_failed, jail.currently_banned, jail.total_banned
        ))
        .into(),
        text(format!("Watching: {}", jail.files.join(", "))).into(),
    ];
    if jail.banned.is_empty() {
        items.push(text("No address is banned in this jail.").into());
    }
    for ip in &jail.banned {
        let unban = idle.then(|| {
            Message::Fail2banRequest(Fail2banOp::Unban {
                jail: jail.name.clone(),
                ip: ip.clone(),
            })
        });
        items.push(
            row(vec![
                selectable_text(ip.clone()).width(Length::Fill).into(),
                button::text("Unban").on_press_maybe(unban).into(),
            ])
            .spacing(8)
            .width(Length::Fill)
            .into(),
        );
    }
    column(items).spacing(8).into()
}

/// One settings row: a fixed-width label and its input.
fn labeled<'a>(label: &'a str, input: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row(vec![
        text(label).width(Length::Fixed(160.0)).into(),
        input.into(),
    ])
    .spacing(8)
    .width(Length::Fill)
    .into()
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(running: bool) -> Fail2banStatus {
        Fail2banStatus {
            running,
            jails: vec![Fail2banJail {
                name: "sshd".into(),
                currently_failed: 1,
                total_failed: 4,
                currently_banned: 1,
                total_banned: 2,
                banned: vec!["203.0.113.9".into()],
                files: vec!["/var/log/auth.log".into()],
            }],
        }
    }

    #[test]
    fn save_op_keeps_empty_fields_and_splits_the_ignore_list() {
        let mut state = Fail2banState::default();
        state.apply_loaded(status(true), &Fail2banSettings::default());
        state.bantime_input = "1h".into();
        state.ignoreip_input = "127.0.0.1/8, ::1  203.0.113.0/24".into();
        let Some(Fail2banOp::Save(patch)) = state.save_op() else {
            panic!("save op expected");
        };
        assert_eq!(patch.bantime.as_deref(), Some("1h"));
        assert_eq!(patch.findtime, None);
        assert_eq!(patch.maxretry, None);
        assert_eq!(
            patch.ignoreip,
            Some(vec![
                "127.0.0.1/8".into(),
                "::1".into(),
                "203.0.113.0/24".into()
            ])
        );
    }

    #[test]
    fn save_is_refused_locally_for_a_non_numeric_max_retries() {
        let state = Fail2banState {
            maxretry_input: "five".into(),
            ..Fail2banState::default()
        };
        assert!(state.save_op().is_none());
    }

    #[test]
    fn view_renders_stopped_running_and_confirm_states() {
        let mut state = Fail2banState::default();
        let _ = state.view();
        state.apply_loaded(status(false), &Fail2banSettings::default());
        let _ = state.view();
        state.apply_loaded(status(true), &Fail2banSettings::default());
        let _ = state.view();
        state.pending = Some(Fail2banOp::Unban {
            jail: "sshd".into(),
            ip: "203.0.113.9".into(),
        });
        assert!(state.pending_confirm().is_some());
        let _ = state.view();
    }
}
