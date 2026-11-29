//! `ursine-api` — the shared contract between `ursined` and its frontends.
//!
//! Pure types only: no IO, no async, no logic beyond parsing. Everything a
//! frontend can send or receive has a type here, so protocol drift is a
//! compile error (see `docs/specs/SPEC-protocol.md`).

pub mod action;
pub mod aide;
pub mod apparmor;
pub mod auditd;
pub mod bluetooth;
pub mod booster;
pub mod capability;
pub mod catalogue;
pub mod config;
pub mod crontab;
pub mod disk;
pub mod envelope;
pub mod error;
pub mod fail2ban;
pub mod firewall;
pub mod job;
pub mod logs;
pub mod lynis;
pub mod module;
pub mod network;
pub mod niri;
pub mod nix;
pub mod packages;
pub mod principal;
pub mod printer;
pub mod scanner;
pub mod service;
pub mod snapshot;
pub mod theming;
pub mod timeouts;
pub mod token;
pub mod tracee;
pub mod users;

pub use action::Action;
pub use aide::{AideLastCheck, AideOutcome, AideStatus};
pub use apparmor::{
    ApparmorCheck, ApparmorFile, ApparmorOutput, ApparmorProfile, ApparmorProfileFile, ApparmorView,
};
pub use auditd::{AuditdCount, AuditdReport, AuditdSearch, AuditdStatus};
pub use bluetooth::{BluetoothAdapter, BluetoothDevice, BluetoothOp, BluetoothView};
pub use booster::{BoosterConfig, BoosterConfigPatch, BoosterRegenerateReport};
pub use capability::{Capability, CapabilityReport};
pub use catalogue::{ActionSpec, Effect, Gate, Param};
pub use config::{BackupConfigs, ModulesConfig, TriState, UpdatesAuto, UrsineConfig};
pub use crontab::{max_crontab_bytes, CrontabView};
pub use disk::{Disk, DiskView, DISK_FSTYPES};
pub use envelope::{Request, RequestBody, Response, ResponseBody, PROTOCOL_VERSION};
pub use error::{ApiError, ErrorCode};
pub use fail2ban::{
    Fail2banBanChange, Fail2banJail, Fail2banSettings, Fail2banStatus, Fail2banWritten,
};
pub use firewall::{FirewallStatus, FirewallZone};
pub use job::{JobFailure, JobOutput, JobStarted, JobStatus};
pub use logs::{
    default_log_lines, default_log_search_limit, max_log_lines, LogChunk, LogCursor, LogFile,
    LogHit, LogSearchResult,
};
pub use lynis::{LynisFinding, LynisReport};
pub use module::ModuleId;
pub use network::{NetworkDevice, NetworkIpv4Settings, NetworkProfile, NetworkView, WifiNetwork};
pub use niri::{
    NiriBindAction, NiriConfigView, NiriEdgeGesture, NiriEnvVar, NiriGestures, NiriKeybind,
    NiriOutput, NiriPosition, NiriSpawn, NiriStruts, NiriValidateError, NiriValues,
};
pub use nix::{
    installable_from_attr, is_safe_installable_atom, normalize_installable, validate_installable,
    CommandOutcome, InstalledPackage, NixRepoSource, NixRepository, NixUpdates, SearchResult,
};
pub use packages::{
    ApkPackage, ApkRepository, ApkUpdate, FlatpakInfo, FlatpakPackage, FlatpakPatternMatch,
    FlatpakRefKind, FlatpakRemote,
};
pub use principal::{AsUser, Principal, PrincipalOrigin};
pub use printer::{PrintJob, Printer};
pub use scanner::{AirscanDevice, Scanner, ScannerConfigView};
pub use service::{Service, ServiceOp};
pub use snapshot::{BtrbkConfigView, BtrbkSettings, Snapshot, SnapshotStats};
pub use theming::{
    ApplyOutcome, CursorTheme, TargetResult, TargetStatus, ThemeApplyReport, ThemeColors,
    ThemeFonts, ThemeSnapshot, ThemeSource, ThemingStatus, ThemingTarget,
};
pub use token::SessionToken;
pub use tracee::{TraceeEvent, TraceeEvents, TraceeStatus};
pub use users::UserSummary;
