//! Settings screen: live capability facts and manual module switches.

use crate::prelude::*;
use ursine_api::{CapabilityReport, ModuleId, TriState};

use crate::client::ConfigSnapshot;

#[derive(Default)]
pub struct SettingsState {
    pub config: Option<ConfigSnapshot>,
    pub config_busy: bool,
    pub error: Option<String>,
}

struct ModuleSwitch {
    module: ModuleId,
    title: &'static str,
}

const MODULE_SWITCHES: &[ModuleSwitch] = &[
    ModuleSwitch {
        module: ModuleId::PackagesNix,
        title: "Packages (Nix)",
    },
    ModuleSwitch {
        module: ModuleId::PackagesApk,
        title: "Packages (APK)",
    },
    ModuleSwitch {
        module: ModuleId::PackagesFlatpak,
        title: "Flatpak applications",
    },
    ModuleSwitch {
        module: ModuleId::Printers,
        title: "Printers",
    },
    ModuleSwitch {
        module: ModuleId::Scanners,
        title: "Scanners",
    },
    ModuleSwitch {
        module: ModuleId::Firewall,
        title: "Firewall",
    },
    ModuleSwitch {
        module: ModuleId::Services,
        title: "Services",
    },
    ModuleSwitch {
        module: ModuleId::Disks,
        title: "Disks",
    },
    ModuleSwitch {
        module: ModuleId::Bluetooth,
        title: "Bluetooth",
    },
    ModuleSwitch {
        module: ModuleId::Network,
        title: "Network",
    },
    ModuleSwitch {
        module: ModuleId::Snapshots,
        title: "Snapshots",
    },
    ModuleSwitch {
        module: ModuleId::Users,
        title: "Users",
    },
    ModuleSwitch {
        module: ModuleId::Niri,
        title: "Niri desktop",
    },
    ModuleSwitch {
        module: ModuleId::Theming,
        title: "Theming",
    },
    ModuleSwitch {
        module: ModuleId::Crontab,
        title: "Crontab",
    },
    ModuleSwitch {
        module: ModuleId::Booster,
        title: "Booster (initramfs)",
    },
    ModuleSwitch {
        module: ModuleId::Apparmor,
        title: "AppArmor",
    },
    ModuleSwitch {
        module: ModuleId::Tracee,
        title: "Runtime detection",
    },
    ModuleSwitch {
        module: ModuleId::Auditd,
        title: "System audit",
    },
    ModuleSwitch {
        module: ModuleId::Fail2ban,
        title: "Login protection",
    },
    ModuleSwitch {
        module: ModuleId::Aide,
        title: "File integrity",
    },
    ModuleSwitch {
        module: ModuleId::Lynis,
        title: "Security report",
    },
];

impl SettingsState {
    pub fn view<'a>(
        &'a self,
        caps: &'a [CapabilityReport],
        caps_busy: bool,
        caps_error: Option<&'a str>,
    ) -> Element<'a, Message> {
        let mut items = vec![ui::header_with("Settings", Vec::new())];

        if let Some(error) = caps_error {
            items.push(selectable_text(error).into());
        }
        if let Some(error) = &self.error {
            items.push(selectable_text(error.clone()).into());
            if self.config.is_none() && !self.config_busy {
                items.push(button::text("Retry").on_press(Message::OpenSettings).into());
            }
        }

        let refresh = button::standard(if caps_busy {
            "Refreshing…"
        } else {
            "Refresh capabilities"
        })
        .on_press_maybe((!caps_busy).then_some(Message::RefreshCapabilities));
        items.push(refresh.into());

        let mut capabilities = settings::section().title("Detected capabilities");
        for report in caps {
            capabilities = capabilities.add(settings::item(
                report.capability.as_str(),
                capability_detail(report),
            ));
        }
        items.push(capabilities.into());
        if caps.is_empty() {
            items.push(
                text(if caps_busy {
                    "Detecting capabilities…"
                } else {
                    "No capabilities reported"
                })
                .into(),
            );
        }

        let mut modules = settings::section().title("Module mode");
        modules = modules.add(settings::item(
            "Mode",
            text("Auto detects. Manual on forces use; manual off disables. Missing system dependencies still make a module unavailable."),
        ));
        if let Some(config) = &self.config {
            let mut path_row: Vec<Element<'_, Message>> = vec![text(config.path.clone()).into()];
            match config.exists {
                Some(true) => path_row.push(text("present").into()),
                Some(false) => path_row.push(
                    button::text("Create if missing")
                        .on_press_maybe((!self.config_busy).then_some(Message::InitConfig))
                        .into(),
                ),
                // Old daemon: do not offer Create for a file that may exist.
                None => path_row.push(text("status unavailable").into()),
            }
            modules = modules.add(settings::item(
                "Configuration file",
                row(path_row).spacing(8),
            ));
        }
        for switch in MODULE_SWITCHES {
            modules = modules.add(settings::item(
                switch.title,
                self.switch_control(switch.module),
            ));
        }
        items.push(modules.into());

        if self.config_busy {
            items.push(text("Saving module mode…").into());
        }

        scrollable(column(items).spacing(16).padding(24)).into()
    }

    /// Segmented buttons (Auto / On / Off): the active state is the
    /// suggested button and cannot be pressed again.
    fn switch_control(&self, module: ModuleId) -> Element<'_, Message> {
        let Some(config) = &self.config else {
            return text(if self.config_busy {
                "loading…"
            } else {
                "unavailable"
            })
            .into();
        };
        let current = module_switch(config, module);
        let mut buttons: Vec<Element<'_, Message>> = Vec::with_capacity(3);
        for (label, value) in [
            ("Auto", TriState::Auto),
            ("On", TriState::On),
            ("Off", TriState::Off),
        ] {
            let active = current == value;
            let button = if active {
                button::suggested(label)
            } else {
                button::text(label).on_press(Message::SetModuleSwitch(module, value))
            };
            buttons.push(button.into());
        }
        row(buttons).spacing(4).into()
    }
}

fn module_switch(config: &ConfigSnapshot, module: ModuleId) -> TriState {
    match module {
        ModuleId::PackagesNix => config.modules.packages_nix,
        ModuleId::PackagesApk => config.modules.packages_apk,
        ModuleId::PackagesFlatpak => config.modules.packages_flatpak,
        ModuleId::Printers => config.modules.printers,
        ModuleId::Scanners => config.modules.scanners,
        ModuleId::Firewall => config.modules.firewall,
        ModuleId::Services => config.modules.services,
        ModuleId::Disks => config.modules.disks,
        ModuleId::Bluetooth => config.modules.bluetooth,
        ModuleId::Network => config.modules.network,
        ModuleId::Snapshots => config.modules.snapshots,
        ModuleId::Users => config.modules.users,
        ModuleId::Niri => config.modules.niri,
        ModuleId::Theming => config.modules.theming,
        ModuleId::Crontab => config.modules.crontab,
        ModuleId::Booster => config.modules.booster,
        ModuleId::Apparmor => config.modules.apparmor,
        ModuleId::Tracee => config.modules.tracee,
        ModuleId::Auditd => config.modules.auditd,
        ModuleId::Fail2ban => config.modules.fail2ban,
        ModuleId::Aide => config.modules.aide,
        ModuleId::Lynis => config.modules.lynis,
        // Log viewer: read-only, always auto (no switch).
        ModuleId::Logs | ModuleId::System | ModuleId::Config | ModuleId::Capabilities => {
            TriState::Auto
        }
    }
}

fn capability_detail(report: &CapabilityReport) -> Element<'_, Message> {
    if report.available {
        return text("available").into();
    }

    let mut lines = vec![text(
        report
            .reason
            .clone()
            .unwrap_or_else(|| "unavailable".to_string()),
    )
    .into()];
    if let Some(fix) = &report.fix {
        lines.push(text(format!("fix: {fix}")).into());
    }
    column(lines).spacing(2).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ursine_api::ModulesConfig;

    #[test]
    fn module_switch_reads_the_current_snapshot() {
        let config = ConfigSnapshot {
            modules: ModulesConfig {
                packages_nix: TriState::Off,
                ..Default::default()
            },
            updates: ursine_api::UpdatesAuto::default(),
            path: "/etc/ursine/config.toml".into(),
            exists: Some(true),
        };
        assert_eq!(module_switch(&config, ModuleId::PackagesNix), TriState::Off);
        assert_eq!(module_switch(&config, ModuleId::Snapshots), TriState::Auto);
    }
}
