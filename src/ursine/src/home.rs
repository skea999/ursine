//! Home screen: the modules this principal may use, and what the machine offers.

use crate::prelude::*;
use ursine_api::{Capability, CapabilityReport, ModuleId, ModulesConfig, TriState};

use crate::client::SystemStatus;

#[derive(Default)]
pub struct HomeState {
    pub user: String,
    pub caps: Vec<CapabilityReport>,
    pub status: Option<SystemStatus>,
    pub busy: bool,
    pub error: Option<String>,
}

/// Module metadata mirrored from the daemon gate. The daemon re-checks the
/// capability before every action, so a stale mirror can only mislabel a row.
struct ModuleEntry {
    title: &'static str,
    module: Option<ModuleId>,
    requires: &'static [Capability],
    /// Requirement is satisfied by any listed capability instead of all.
    any: bool,
    panel: Option<Panel>,
}

#[derive(Clone, Copy)]
enum Panel {
    Packages,
    Booster,
    Apparmor,
    Tracee,
    Auditd,
    Fail2ban,
    Aide,
    Lynis,
    Theming,
    Logs,
    Crontab,
    Snapshots,
    Users,
    Niri,
    Printers,
    Scanners,
    Firewall,
    Services,
    Disks,
    Bluetooth,
    Network,
}

const MODULES: &[ModuleEntry] = &[
    ModuleEntry {
        title: "Package manager",
        module: None,
        requires: &[],
        any: false,
        panel: Some(Panel::Packages),
    },
    ModuleEntry {
        title: "Printers",
        module: Some(ModuleId::Printers),
        requires: &[Capability::Cups],
        any: false,
        panel: Some(Panel::Printers),
    },
    ModuleEntry {
        title: "Scanners",
        module: Some(ModuleId::Scanners),
        requires: &[Capability::Sane],
        any: false,
        panel: Some(Panel::Scanners),
    },
    ModuleEntry {
        title: "Firewall",
        module: Some(ModuleId::Firewall),
        requires: &[Capability::Firewalld],
        any: false,
        panel: Some(Panel::Firewall),
    },
    ModuleEntry {
        title: "Services",
        module: Some(ModuleId::Services),
        requires: &[Capability::OpenRc, Capability::Dinit],
        any: true,
        panel: Some(Panel::Services),
    },
    ModuleEntry {
        title: "Disks",
        module: Some(ModuleId::Disks),
        requires: &[Capability::Parted],
        any: false,
        panel: Some(Panel::Disks),
    },
    ModuleEntry {
        title: "Bluetooth",
        module: Some(ModuleId::Bluetooth),
        requires: &[Capability::Bluez],
        any: false,
        panel: Some(Panel::Bluetooth),
    },
    ModuleEntry {
        title: "Network",
        module: Some(ModuleId::Network),
        requires: &[Capability::NetworkManager],
        any: false,
        panel: Some(Panel::Network),
    },
    ModuleEntry {
        title: "Snapshots (btrbk)",
        module: Some(ModuleId::Snapshots),
        requires: &[Capability::Btrbk, Capability::Btrfs],
        any: false,
        panel: Some(Panel::Snapshots),
    },
    ModuleEntry {
        title: "Users",
        module: Some(ModuleId::Users),
        requires: &[Capability::Shadow],
        any: false,
        panel: Some(Panel::Users),
    },
    ModuleEntry {
        title: "Niri desktop",
        module: Some(ModuleId::Niri),
        requires: &[Capability::Niri],
        any: false,
        panel: Some(Panel::Niri),
    },
    ModuleEntry {
        title: "Theming",
        module: Some(ModuleId::Theming),
        requires: &[Capability::Theming],
        any: false,
        panel: Some(Panel::Theming),
    },
    ModuleEntry {
        title: "Logs",
        // Read-only, always on: no module switch (module: None like the
        // Package manager card).
        module: None,
        requires: &[],
        any: false,
        panel: Some(Panel::Logs),
    },
    ModuleEntry {
        title: "Crontab",
        module: Some(ModuleId::Crontab),
        requires: &[Capability::Crontab],
        any: false,
        panel: Some(Panel::Crontab),
    },
    ModuleEntry {
        title: "Booster (initramfs)",
        module: Some(ModuleId::Booster),
        requires: &[Capability::Booster],
        any: false,
        panel: Some(Panel::Booster),
    },
    ModuleEntry {
        title: "AppArmor",
        module: Some(ModuleId::Apparmor),
        requires: &[Capability::Apparmor],
        any: false,
        panel: Some(Panel::Apparmor),
    },
    ModuleEntry {
        title: "Runtime detection",
        module: Some(ModuleId::Tracee),
        requires: &[Capability::Tracee],
        any: false,
        panel: Some(Panel::Tracee),
    },
    ModuleEntry {
        title: "System audit",
        module: Some(ModuleId::Auditd),
        requires: &[Capability::Auditd],
        any: false,
        panel: Some(Panel::Auditd),
    },
    ModuleEntry {
        title: "Login protection",
        module: Some(ModuleId::Fail2ban),
        requires: &[Capability::Fail2ban],
        any: false,
        panel: Some(Panel::Fail2ban),
    },
    ModuleEntry {
        title: "File integrity",
        module: Some(ModuleId::Aide),
        requires: &[Capability::Aide],
        any: false,
        panel: Some(Panel::Aide),
    },
    ModuleEntry {
        title: "Security report",
        module: Some(ModuleId::Lynis),
        requires: &[Capability::Lynis],
        any: false,
        panel: Some(Panel::Lynis),
    },
];

impl HomeState {
    pub fn view(
        &self,
        expires_in_secs: u64,
        module_config: Option<&ModulesConfig>,
    ) -> Element<'_, Message> {
        let mut items = vec![ui::header_with("Overview", Vec::new())];
        items.push(text(format!("session lifetime: {} min", expires_in_secs / 60)).into());
        if let Some(status) = &self.status {
            items.push(
                text(format!(
                    "daemon {} · protocol {} · auth {}",
                    status.version, status.protocol_version, status.auth
                ))
                .into(),
            );
        }

        if let Some(error) = &self.error {
            items.push(selectable_text(error.clone()).into());
        }

        let mut modules = settings::section().title("Modules");
        for entry in MODULES {
            modules = modules.add(settings::item(
                entry.title,
                self.module_status(entry, module_config),
            ));
        }
        items.push(modules.into());

        scrollable(column(items).spacing(16).padding(24)).into()
    }

    fn module_status(
        &self,
        entry: &ModuleEntry,
        modules: Option<&ModulesConfig>,
    ) -> Element<'_, Message> {
        if Self::is_manually_off(entry, modules) {
            return text("disabled in Settings").into();
        }

        let mut lines: Vec<Element<'_, Message>> = Vec::with_capacity(entry.requires.len());
        if entry.requires.is_empty() {
            lines.push(text("no capability required").into());
        } else {
            for required in entry.requires {
                let line = match self.report(*required) {
                    Some(report) if report.available => {
                        format!("{}: available", required.as_str())
                    }
                    Some(report) => format!(
                        "{}: {} — {}",
                        required.as_str(),
                        report.reason.as_deref().unwrap_or("unavailable"),
                        report.fix.as_deref().unwrap_or("see docs")
                    ),
                    None => format!("{}: unknown", required.as_str()),
                };
                lines.push(text(line).into());
            }
        }

        let status: Element<'_, Message> = column(lines).spacing(2).into();
        match entry.panel {
            Some(
                Panel::Packages
                | Panel::Snapshots
                | Panel::Users
                | Panel::Niri
                | Panel::Printers
                | Panel::Scanners
                | Panel::Firewall
                | Panel::Services
                | Panel::Disks
                | Panel::Bluetooth
                | Panel::Network
                | Panel::Theming
                | Panel::Logs
                | Panel::Crontab
                | Panel::Booster
                | Panel::Tracee
                | Panel::Apparmor
                | Panel::Auditd
                | Panel::Fail2ban
                | Panel::Aide
                | Panel::Lynis,
            ) => {
                let available = !Self::is_manually_off(entry, modules)
                    && if entry.any {
                        entry.requires.iter().any(|required| {
                            self.report(*required)
                                .is_some_and(|report| report.available)
                        })
                    } else {
                        entry.requires.iter().all(|required| {
                            self.report(*required)
                                .is_some_and(|report| report.available)
                        })
                    };
                let open_message = match entry.panel {
                    Some(Panel::Packages) => Message::OpenPackageManager,
                    Some(Panel::Snapshots) => Message::OpenSnapshots,
                    Some(Panel::Users) => Message::OpenUsers,
                    Some(Panel::Niri) => Message::OpenNiri,
                    Some(Panel::Printers) => Message::OpenPrinters,
                    Some(Panel::Scanners) => Message::OpenScanners,
                    Some(Panel::Firewall) => Message::OpenFirewall,
                    Some(Panel::Services) => Message::OpenServices,
                    Some(Panel::Disks) => Message::OpenDisks,
                    Some(Panel::Bluetooth) => Message::OpenBluetooth,
                    Some(Panel::Network) => Message::OpenNetwork,
                    Some(Panel::Theming) => Message::OpenTheming,
                    Some(Panel::Logs) => Message::OpenLogs,
                    Some(Panel::Crontab) => Message::OpenCrontab,
                    Some(Panel::Booster) => Message::OpenBooster,
                    Some(Panel::Apparmor) => Message::OpenApparmor,
                    Some(Panel::Tracee) => Message::OpenTracee,
                    Some(Panel::Auditd) => Message::OpenAuditd,
                    Some(Panel::Fail2ban) => Message::OpenFail2ban,
                    Some(Panel::Aide) => Message::OpenAide,
                    Some(Panel::Lynis) => Message::OpenLynis,
                    None => unreachable!(),
                };
                let open = button::text("Open").on_press_maybe(available.then_some(open_message));
                row(vec![status, open.into()]).spacing(12).into()
            }
            None => status,
        }
    }

    fn is_manually_off(entry: &ModuleEntry, modules: Option<&ModulesConfig>) -> bool {
        let (Some(module), Some(modules)) = (entry.module, modules) else {
            return false;
        };
        module_mode(modules, module) == TriState::Off
    }

    fn report(&self, capability: Capability) -> Option<&CapabilityReport> {
        self.caps
            .iter()
            .find(|report| report.capability == capability)
    }
}

#[allow(clippy::redundant_pub_crate)] // private module: pub(crate) is the real visibility
pub(crate) fn module_mode(modules: &ModulesConfig, module: ModuleId) -> TriState {
    match module {
        ModuleId::PackagesNix => modules.packages_nix,
        ModuleId::PackagesApk => modules.packages_apk,
        ModuleId::PackagesFlatpak => modules.packages_flatpak,
        ModuleId::Printers => modules.printers,
        ModuleId::Scanners => modules.scanners,
        ModuleId::Firewall => modules.firewall,
        ModuleId::Services => modules.services,
        ModuleId::Disks => modules.disks,
        ModuleId::Bluetooth => modules.bluetooth,
        ModuleId::Network => modules.network,
        ModuleId::Snapshots => modules.snapshots,
        ModuleId::Users => modules.users,
        ModuleId::Niri => modules.niri,
        ModuleId::Theming => modules.theming,
        ModuleId::Crontab => modules.crontab,
        ModuleId::Booster => modules.booster,
        ModuleId::Apparmor => modules.apparmor,
        ModuleId::Tracee => modules.tracee,
        ModuleId::Auditd => modules.auditd,
        ModuleId::Fail2ban => modules.fail2ban,
        ModuleId::Aide => modules.aide,
        ModuleId::Lynis => modules.lynis,
        // Log viewer: read-only, always auto (no switch).
        ModuleId::Logs | ModuleId::System | ModuleId::Config | ModuleId::Capabilities => {
            TriState::Auto
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_requires_either_init() {
        let entry = MODULES
            .iter()
            .find(|entry| entry.module == Some(ModuleId::Services))
            .expect("services module");
        assert!(entry.any);
        assert_eq!(entry.requires, &[Capability::OpenRc, Capability::Dinit]);
    }

    #[test]
    fn manual_off_disables_the_module_row() {
        let entry = MODULES
            .iter()
            .find(|entry| entry.module == Some(ModuleId::Printers))
            .unwrap();
        let modules = ModulesConfig {
            printers: TriState::Off,
            ..Default::default()
        };
        assert!(HomeState::is_manually_off(entry, Some(&modules)));
        let modules = ModulesConfig::default();
        assert!(!HomeState::is_manually_off(entry, Some(&modules)));
    }
}
