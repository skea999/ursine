//! fail2ban payloads (SPEC-fail2ban).

use serde::{Deserialize, Serialize};

/// Server state plus one entry per jail (empty when the server is stopped).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fail2banStatus {
    /// The fail2ban server answered a ping on its control socket.
    pub running: bool,
    pub jails: Vec<Fail2banJail>,
}

/// Counters and addresses of one jail, as `fail2ban-client status <jail>` reports them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fail2banJail {
    pub name: String,
    pub currently_failed: u64,
    pub total_failed: u64,
    pub currently_banned: u64,
    pub total_banned: u64,
    /// Banned addresses, in the order the server lists them.
    pub banned: Vec<String>,
    /// Log files the jail watches.
    pub files: Vec<String>,
}

/// Answer to a ban or an unban: the jail and the canonical address it acted on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fail2banBanChange {
    pub jail: String,
    pub ip: String,
}

/// The `[DEFAULT]` values Ursine owns in `90-ursine.conf`. Absent keys are
/// left to the package's own `50-feralos.conf`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Fail2banSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bantime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findtime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maxretry: Option<u32>,
    /// Addresses or networks (`IpAddr` or `IpAddr/prefix`) never banned.
    #[serde(default)]
    pub ignoreip: Vec<String>,
}

/// Answer to a settings save: the file written and whether the server reloaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fail2banWritten {
    pub written: String,
    pub reloaded: bool,
}
