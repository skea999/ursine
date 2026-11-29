//! Runtime capability types.
//!
//! A capability is a fact about the machine, detected live and NEVER
//! persisted (it would go stale on the first `apk add`).

use serde::{Deserialize, Serialize};

/// Everything the daemon can probe on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// btrbk binary present.
    Btrbk,
    /// btrfs filesystem in use.
    Btrfs,
    /// Nix store + nix binary present.
    Nix,
    /// Alpine apk binary present.
    Apk,
    /// Flatpak binary present.
    Flatpak,
    /// CUPS is running and lpstat is available.
    Cups,
    /// SANE scanner setup is available.
    Sane,
    /// firewalld is available.
    Firewalld,
    /// `OpenRC` is available.
    OpenRc,
    /// `parted` binary present (the disks module's partition/format CLI).
    Parted,
    /// `BlueZ` is available.
    Bluez,
    /// `NetworkManager` is available.
    NetworkManager,
    /// User-management CLI present (shadow `useradd` or `BusyBox` `adduser`).
    Shadow,
    /// niri binary + user config present.
    Niri,
    /// PID 1 is dinit.
    Dinit,
    /// A supported desktop shell (Wayle/DankMaterialShell) config or binary
    /// exists for the target user (uniform theming source).
    Theming,
    /// The `crontab` tool exists (busybox/cronie/vixie — all provide it).
    Crontab,
    /// `booster` binary present (the initramfs generator, SPEC-booster).
    Booster,
    /// `aa-status` + `apparmor_parser` present (SPEC-apparmor).
    Apparmor,
    /// `tracee` binary present (SPEC-tracee, `FeralOS` package `tracee`).
    Tracee,
    /// `auditctl`, `ausearch` and `aureport` present (SPEC-auditd).
    Auditd,
    /// `fail2ban-client` present (SPEC-fail2ban).
    Fail2ban,
    /// `aide` binary present (file integrity, SPEC-aide).
    Aide,
    /// `lynis` binary present (SPEC-lynis).
    Lynis,
}

impl Capability {
    /// Every capability the daemon probes, in display order.
    pub const ALL: [Self; 24] = [
        Self::Btrbk,
        Self::Btrfs,
        Self::Nix,
        Self::Apk,
        Self::Flatpak,
        Self::Cups,
        Self::Sane,
        Self::Firewalld,
        Self::OpenRc,
        Self::Parted,
        Self::Bluez,
        Self::NetworkManager,
        Self::Shadow,
        Self::Niri,
        Self::Dinit,
        Self::Theming,
        Self::Crontab,
        Self::Booster,
        Self::Apparmor,
        Self::Tracee,
        Self::Auditd,
        Self::Fail2ban,
        Self::Aide,
        Self::Lynis,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Btrbk => "btrbk",
            Self::Btrfs => "btrfs",
            Self::Nix => "nix",
            Self::Apk => "apk",
            Self::Flatpak => "flatpak",
            Self::Cups => "cups",
            Self::Sane => "sane",
            Self::Firewalld => "firewalld",
            Self::OpenRc => "openrc",
            Self::Parted => "parted",
            Self::Bluez => "bluez",
            Self::NetworkManager => "network_manager",
            Self::Shadow => "shadow",
            Self::Niri => "niri",
            Self::Dinit => "dinit",
            Self::Theming => "theming",
            Self::Crontab => "crontab",
            Self::Booster => "booster",
            Self::Apparmor => "apparmor",
            Self::Aide => "aide",
            Self::Tracee => "tracee",
            Self::Auditd => "auditd",
            Self::Fail2ban => "fail2ban",
            Self::Lynis => "lynis",
        }
    }
}

/// Detection result with UI-actionable context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReport {
    pub capability: Capability,
    pub available: bool,
    /// Why not, when unavailable (human string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Exact command that would enable it (e.g. `apk add btrbk`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
}

impl CapabilityReport {
    pub fn available(capability: Capability) -> Self {
        Self {
            capability,
            available: true,
            reason: None,
            fix: None,
        }
    }

    pub fn unavailable(
        capability: Capability,
        reason: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self {
            capability,
            available: false,
            reason: Some(reason.into()),
            fix: Some(fix.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_capabilities_are_listed_once() {
        assert_eq!(Capability::ALL.len(), 24);
        assert!(Capability::ALL.contains(&Capability::Aide));
        assert!(Capability::ALL.contains(&Capability::Lynis));
        assert!(Capability::ALL.contains(&Capability::Apk));
        assert!(Capability::ALL.contains(&Capability::Flatpak));
        assert!(Capability::ALL.contains(&Capability::Theming));
        assert!(Capability::ALL.contains(&Capability::Crontab));
    }

    #[test]
    fn report_skips_none_fields() {
        let r = CapabilityReport::available(Capability::Nix);
        let v = serde_json::to_value(&r).unwrap();
        assert!(!v.as_object().unwrap().contains_key("reason"));
        assert!(!v.as_object().unwrap().contains_key("fix"));
    }

    #[test]
    fn unavailable_report_carries_fix() {
        let r = CapabilityReport::unavailable(
            Capability::Btrbk,
            "btrbk not installed",
            "apk add btrbk",
        );
        let s = serde_json::to_string(&r).unwrap();
        let back: CapabilityReport = serde_json::from_str(&s).unwrap();
        assert_eq!(r, back);
        assert_eq!(back.fix.as_deref(), Some("apk add btrbk"));
    }
}
