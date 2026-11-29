//! Module identifiers: the functional areas the daemon exposes.

use serde::{Deserialize, Serialize};

/// One variant per v1 module (plus internal ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleId {
    /// Daemon status, version, uptime.
    System,
    /// Daemon configuration (`config.init`, reload).
    Config,
    /// Runtime capability detection.
    Capabilities,
    /// Nix user profiles (the flagship).
    PackagesNix,
    /// Alpine system packages.
    PackagesApk,
    /// Flatpak applications.
    PackagesFlatpak,
    /// CUPS printers and jobs.
    Printers,
    /// SANE scanner setup.
    Scanners,
    /// firewalld setup.
    Firewall,
    /// Init services.
    Services,
    /// Block devices.
    Disks,
    /// Bluetooth devices.
    Bluetooth,
    /// `NetworkManager`.
    Network,
    /// btrbk snapshot management.
    Snapshots,
    /// Users and groups via the system user CLI + account files.
    Users,
    /// niri compositor configuration.
    Niri,
    /// Uniform desktop theming (shell theme → every toolkit).
    Theming,
    /// Log viewer over `/var/log` (SPEC-logs).
    Logs,
    /// User crontab management (SPEC-crontab).
    Crontab,
    /// Booster initramfs config + regeneration (SPEC-booster).
    Booster,
    /// `AppArmor` policy management via its CLIs (SPEC-apparmor).
    Apparmor,
    /// Runtime detection through Tracee (SPEC-tracee).
    Tracee,
    /// Linux audit framework, read-only views (SPEC-auditd).
    Auditd,
    /// Brute-force bans through `fail2ban-client` (SPEC-fail2ban).
    Fail2ban,
    /// File integrity baseline through the `aide` CLI (SPEC-aide).
    Aide,
    /// lynis security conformance report (SPEC-lynis).
    Lynis,
}

impl ModuleId {
    /// Stable wire/audit name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Config => "config",
            Self::Capabilities => "capabilities",
            Self::PackagesNix => "packages_nix",
            Self::PackagesApk => "packages_apk",
            Self::PackagesFlatpak => "packages_flatpak",
            Self::Printers => "printers",
            Self::Scanners => "scanners",
            Self::Firewall => "firewall",
            Self::Services => "services",
            Self::Disks => "disks",
            Self::Bluetooth => "bluetooth",
            Self::Network => "network",
            Self::Snapshots => "snapshots",
            Self::Users => "users",
            Self::Niri => "niri",
            Self::Theming => "theming",
            Self::Logs => "logs",
            Self::Crontab => "crontab",
            Self::Booster => "booster",
            Self::Apparmor => "apparmor",
            Self::Tracee => "tracee",
            Self::Auditd => "auditd",
            Self::Fail2ban => "fail2ban",
            Self::Aide => "aide",
            Self::Lynis => "lynis",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_names_are_stable_snake_case() {
        assert_eq!(
            serde_json::to_string(&ModuleId::PackagesNix).unwrap(),
            "\"packages_nix\""
        );
        assert_eq!(serde_json::to_string(&ModuleId::Niri).unwrap(), "\"niri\"");
    }

    #[test]
    fn roundtrip_all_variants() {
        for m in [
            ModuleId::System,
            ModuleId::Config,
            ModuleId::Capabilities,
            ModuleId::PackagesNix,
            ModuleId::PackagesApk,
            ModuleId::PackagesFlatpak,
            ModuleId::Printers,
            ModuleId::Scanners,
            ModuleId::Firewall,
            ModuleId::Services,
            ModuleId::Disks,
            ModuleId::Bluetooth,
            ModuleId::Network,
            ModuleId::Snapshots,
            ModuleId::Users,
            ModuleId::Niri,
            ModuleId::Theming,
            ModuleId::Crontab,
            ModuleId::Booster,
            ModuleId::Apparmor,
            ModuleId::Tracee,
            ModuleId::Auditd,
            ModuleId::Fail2ban,
            ModuleId::Aide,
            ModuleId::Lynis,
        ] {
            let s = serde_json::to_string(&m).unwrap();
            let back: ModuleId = serde_json::from_str(&s).unwrap();
            assert_eq!(m, back);
            assert_eq!(s.trim_matches('"'), m.as_str());
        }
    }
}
