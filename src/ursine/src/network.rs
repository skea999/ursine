//! Network screen: `NetworkManager` devices and Wi-Fi.

use crate::prelude::*;
use ursine_api::{NetworkProfile, NetworkView};

use crate::package_ui::{text_row, ConfirmVm};

/// Indices of [`Message::NetworkIpv4Field`].
pub const IPV4_FIELD_ADDRESSES: u8 = 0;
pub const IPV4_FIELD_GATEWAY: u8 = 1;
pub const IPV4_FIELD_DNS: u8 = 2;

/// Open IPv4 editor for one connection profile.
pub struct Ipv4Form {
    pub connection: String,
    /// false = DHCP, true = static.
    pub static_ip: bool,
    pub addresses: String,
    pub gateway: String,
    pub dns: String,
    /// Apply confirmation (an active connection reconnects).
    pub confirm: bool,
}

#[derive(Default)]
pub struct NetworkState {
    pub view: Option<NetworkView>,
    pub busy: bool,
    pub action_busy: bool,
    pub error: Option<String>,
    pub message: Option<String>,
    pub ssid: String,
    pub password: String,
    pub ipv4: Option<Ipv4Form>,
    /// Connection waiting for the forget confirmation.
    pub pending_forget: Option<String>,
}

impl NetworkState {
    pub fn apply(&mut self, view: NetworkView) {
        self.view = Some(view);
        self.error = None;
    }

    /// Open the editor prefilled from the device's connection settings.
    /// Returns `false` when the settings could not be read — the editor
    /// never guesses a method that could wipe a manual profile.
    pub fn open_ipv4(&mut self, connection: String) -> bool {
        let Some(settings) = self.view.as_ref().and_then(|view| {
            view.devices
                .iter()
                .find(|device| device.connection.as_deref() == Some(connection.as_str()))
                .and_then(|device| device.ipv4_settings.clone())
        }) else {
            self.error = Some(format!("Could not read IPv4 settings for {connection}."));
            return false;
        };
        self.ipv4 = Some(Ipv4Form {
            connection,
            static_ip: settings.method == "manual",
            addresses: settings.addresses.join(", "),
            gateway: settings.gateway.unwrap_or_default(),
            dns: settings.dns.join(" "),
            confirm: false,
        });
        true
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut items = vec![ui::header(
            "Network",
            (!self.busy && !self.action_busy).then_some(Message::RefreshNetwork),
        )];
        items.extend(ui::status(
            self.error.as_ref(),
            self.message.as_deref(),
            self.busy.then_some("Reading NetworkManager…"),
            self.action_busy.then_some("Applying network change…"),
        ));

        if let Some(view) = &self.view {
            items.push(
                settings::section()
                    .title("Wi-Fi")
                    .add(settings::item(
                        "Radio",
                        toggler(view.wifi_enabled).on_toggle(Message::WifiEnabled),
                    ))
                    .add(settings::item(
                        "Connect",
                        column(vec![
                            text_input("SSID", self.ssid.clone())
                                .on_input(Message::WifiSsidChanged)
                                .into(),
                            text_input("password", self.password.clone())
                                .password()
                                .on_input(Message::WifiPasswordChanged)
                                .into(),
                            button::text("Connect")
                                .on_press_maybe(
                                    (!self.action_busy && !self.ssid.trim().is_empty())
                                        .then_some(Message::WifiConnect),
                                )
                                .into(),
                        ])
                        .spacing(6),
                    ))
                    .into(),
            );

            let mut wifi = settings::section().title("Visible networks");
            if view.wifi.is_empty() {
                wifi = wifi.add(settings::item("Result", text("No Wi-Fi networks.")));
            }
            for network in &view.wifi {
                let ssid = network.ssid.clone();
                wifi = wifi.add(settings::item(
                    format!(
                        "{} · {}% · {}{}",
                        network.ssid,
                        network.signal,
                        network.security,
                        if network.active { " · active" } else { "" }
                    ),
                    button::text("Use").on_press(Message::WifiSsidChanged(ssid)),
                ));
            }
            items.push(wifi.into());

            let mut vpns = settings::section().title("VPN");
            let vpn_profiles: Vec<_> = view
                .profiles
                .iter()
                .filter(|profile| profile.kind == "vpn" || profile.kind == "wireguard")
                .collect();
            if vpn_profiles.is_empty() {
                vpns = vpns.add(settings::item("Result", text("No VPN connections.")));
            }
            for profile in vpn_profiles {
                let name = profile.name.clone();
                vpns = vpns.add(settings::item(
                    format!(
                        "{}{}",
                        profile.name,
                        if profile.active { " · active" } else { "" }
                    ),
                    button::text(if profile.active {
                        "Disconnect"
                    } else {
                        "Connect"
                    })
                    .on_press_maybe(
                        (!self.action_busy)
                            .then_some(Message::NetworkConnectionToggled(name, !profile.active)),
                    ),
                ));
            }
            items.push(vpns.into());

            if !view.profiles.is_empty() {
                let mut saved = settings::section().title("Saved connections");
                for profile in &view.profiles {
                    let name = profile.name.clone();
                    saved = saved.add(settings::item(
                        profile_label(profile),
                        button::destructive("Forget…").on_press_maybe(
                            (!self.action_busy).then_some(Message::NetworkForgetRequested(name)),
                        ),
                    ));
                }
                items.push(saved.into());
            }

            if let Some(form) = &self.ipv4 {
                let mut section = settings::section()
                    .title(format!("IPv4 — {}", form.connection))
                    .add(settings::item(
                        "Method",
                        dropdown(
                            vec!["DHCP (automatic)", "Static"],
                            Some(usize::from(form.static_ip)),
                            Message::NetworkIpv4MethodChanged,
                        ),
                    ));
                if form.static_ip {
                    section = section
                        .add(settings::item(
                            "Addresses (CIDR, comma-separated)",
                            text_input("192.168.1.5/24", form.addresses.clone()).on_input(
                                |value| Message::NetworkIpv4Field(IPV4_FIELD_ADDRESSES, value),
                            ),
                        ))
                        .add(settings::item(
                            "Gateway",
                            text_input("192.168.1.1", form.gateway.clone()).on_input(|value| {
                                Message::NetworkIpv4Field(IPV4_FIELD_GATEWAY, value)
                            }),
                        ))
                        .add(settings::item(
                            "DNS (space-separated)",
                            text_input("192.168.1.1 1.1.1.1", form.dns.clone())
                                .on_input(|value| Message::NetworkIpv4Field(IPV4_FIELD_DNS, value)),
                        ));
                }
                let actions = row(vec![
                    button::text("Apply…")
                        .on_press_maybe((!self.action_busy).then_some(Message::NetworkIpv4Apply))
                        .into(),
                    button::text("Cancel")
                        .on_press_maybe(
                            (!self.action_busy).then_some(Message::NetworkIpv4Cancelled),
                        )
                        .into(),
                ])
                .spacing(8);
                items.push(section.add(settings::item("Actions", actions)).into());
            }

            let mut devices = settings::section().title("Devices");
            for device in &view.devices {
                let name = device.device.clone();
                let mut actions = column(vec![text(format!(
                    "IP: {}{}",
                    if device.ip4.is_empty() {
                        "none".to_string()
                    } else {
                        device.ip4.join(", ")
                    },
                    if device.dns.is_empty() {
                        String::new()
                    } else {
                        format!(" · DNS {}", device.dns.join(", "))
                    }
                ))
                .into()])
                .spacing(4);
                let mut buttons = row(vec![button::text(if device.state.contains("connected") {
                    "Disconnect"
                } else {
                    "Connect"
                })
                .on_press(if device.state.contains("connected") {
                    Message::DisconnectNetwork(name.clone())
                } else {
                    Message::ConnectNetwork(name.clone())
                })
                .into()])
                .spacing(8);
                if let Some(connection) = device.connection.clone() {
                    let ipv4_button: Element<'_, Message> = button::text("IPv4…")
                        .on_press_maybe(
                            (!self.action_busy).then_some(Message::NetworkIpv4Edit(connection)),
                        )
                        .into();
                    buttons = buttons.push(ipv4_button);
                }
                actions = actions.push(buttons);
                devices = devices.add(settings::item(
                    format!(
                        "{} · {}{}{}{}",
                        device.device,
                        device.state,
                        device
                            .connection
                            .as_ref()
                            .map(|connection| format!(" · {connection}"))
                            .unwrap_or_default(),
                        device
                            .ip4
                            .first()
                            .map(|address| format!(" · {address}"))
                            .unwrap_or_default(),
                        device
                            .gateway
                            .as_ref()
                            .map(|gateway| format!(" · gw {gateway}"))
                            .unwrap_or_default()
                    ),
                    actions,
                ));
            }
            items.push(devices.into());
        }

        scrollable(column(items).spacing(16).padding(24)).into()
    }
}

impl NetworkState {
    /// Pending forget/IPv4-apply confirmations as modal data.
    pub(crate) fn pending_confirm(&self) -> Option<ConfirmVm<'_>> {
        if let Some(pending) = &self.pending_forget {
            return Some(ConfirmVm {
                title: "Confirm forget".to_string(),
                rows: vec![(
                    "Consequences".to_string(),
                    text_row(format!(
                        "Forget {pending}? The saved profile (including its Wi-Fi password) is deleted."
                    )),
                )],
                confirm: Message::NetworkForgetConfirmed,
                cancel: Message::NetworkForgetCancelled,
                armed: !self.action_busy,
                destructive: true,
            });
        }
        let form = self.ipv4.as_ref()?;
        if !form.confirm {
            return None;
        }
        Some(ConfirmVm {
            title: "Confirm apply".to_string(),
            rows: vec![(
                "Consequences".to_string(),
                text_row("Apply now? An active connection reconnects."),
            )],
            confirm: Message::NetworkIpv4Apply,
            cancel: Message::NetworkIpv4Cancelled,
            armed: !self.action_busy,
            destructive: true,
        })
    }
}

/// One saved-connection row: `name · kind`, then the Wi-Fi network the
/// profile joins when that differs from its name, then `active` when up.
fn profile_label(profile: &NetworkProfile) -> String {
    let joins = profile
        .ssid
        .as_deref()
        .filter(|ssid| *ssid != profile.name)
        .map(|ssid| format!(" · joins {ssid}"))
        .unwrap_or_default();
    let active = if profile.active { " · active" } else { "" };
    format!("{} · {}{joins}{active}", profile.name, profile.kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ursine_api::{NetworkDevice, NetworkIpv4Settings, NetworkView};

    #[test]
    fn profile_label_names_the_wifi_network_when_it_differs() {
        let profile = |name: &str, ssid: Option<&str>, active: bool| NetworkProfile {
            name: name.into(),
            kind: "802-11-wireless".into(),
            active,
            ssid: ssid.map(str::to_string),
        };
        assert_eq!(
            profile_label(&profile("Home", Some("Vodafone-A3F2"), true)),
            "Home · 802-11-wireless · joins Vodafone-A3F2 · active"
        );
        assert_eq!(
            profile_label(&profile("Vodafone-A3F2", Some("Vodafone-A3F2"), false)),
            "Vodafone-A3F2 · 802-11-wireless"
        );
        assert_eq!(
            profile_label(&profile("Home", None, false)),
            "Home · 802-11-wireless"
        );
    }

    fn view_with_settings() -> NetworkView {
        NetworkView {
            wifi_enabled: true,
            devices: vec![NetworkDevice {
                device: "eth0".into(),
                kind: "ethernet".into(),
                state: "connected".into(),
                connection: Some("Home Wi-Fi".into()),
                ip4: vec!["192.168.1.10/24".into()],
                gateway: None,
                dns: vec![],
                ipv4_settings: Some(NetworkIpv4Settings {
                    method: "manual".into(),
                    addresses: vec!["192.168.1.10/24".into()],
                    gateway: Some("192.168.1.1".into()),
                    dns: vec!["1.1.1.1".into()],
                }),
            }],
            wifi: vec![],
            profiles: vec![],
        }
    }

    #[test]
    fn ipv4_editor_prefills_known_settings() {
        let mut state = NetworkState {
            view: Some(view_with_settings()),
            ..NetworkState::default()
        };
        assert!(state.open_ipv4("Home Wi-Fi".into()));
        let form = state.ipv4.as_ref().unwrap();
        assert!(form.static_ip);
        assert_eq!(form.addresses, "192.168.1.10/24");
        assert_eq!(form.gateway, "192.168.1.1");
        assert_eq!(form.dns, "1.1.1.1");
    }

    #[test]
    fn ipv4_editor_never_guesses_missing_settings() {
        let mut state = NetworkState {
            view: Some(view_with_settings()),
            ..NetworkState::default()
        };
        // Unknown profile: refuse instead of defaulting to DHCP.
        assert!(!state.open_ipv4("Other".into()));
        assert!(state.ipv4.is_none());
        assert!(state.error.as_deref().unwrap_or_default().contains("Other"));
        // No view at all: same refusal.
        let mut empty = NetworkState::default();
        assert!(!empty.open_ipv4("Home Wi-Fi".into()));
        assert!(empty.ipv4.is_none());
    }
}
