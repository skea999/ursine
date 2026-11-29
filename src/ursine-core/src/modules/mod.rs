//! Module handlers. v0.1: gating + wiring for `system`, `capabilities`,
//! `config`; every other action returns `NotImplemented` (but still runs
//! `ensure_available` first, so gating is exercised end to end).

use serde_json::json;
use ursine_api::{Action, ApiError, Capability, ModuleId, Principal, Response, UrsineConfig};

use std::path::PathBuf;

pub mod aide;
pub mod apparmor;
pub mod auditd;
pub mod bluetooth;
pub mod booster;
pub mod crontab;
pub mod disks;
pub mod fail2ban;
pub mod firewall;
pub mod logs;
pub mod lynis;
pub mod network;
pub mod niri;
pub mod packages_apk;
pub mod packages_flatpak;
pub mod packages_nix;
pub mod power;
pub mod printers;
pub mod scanners;
pub mod services;
pub mod snapshots;
pub mod theming;
pub mod tracee;
pub mod users;

use crate::capabilities::{module_switch, Registry};
use crate::jobs::JobRegistry;

/// Everything a handler may touch (no daemon internals).
#[derive(Debug)]
pub struct ModuleCtx<'a> {
    pub caps: &'a Registry,
    /// Snapshot of the daemon's live configuration for this request.
    pub config: UrsineConfig,
    /// Resolved target user (defaults to the principal).
    pub as_user: &'a str,
    /// Job registry for package mutations that start a background job.
    pub jobs: &'a JobRegistry,
    /// Authenticated caller (recorded on job start and completion).
    pub principal: &'a Principal,
}

/// The names every module handler starts from; one definition keeps the
/// import block identical across modules.
#[allow(clippy::redundant_pub_crate)] // crate-only module: pub(crate) is the real visibility
pub(crate) mod prelude {
    pub(crate) use serde_json::json;
    pub(crate) use ursine_api::{Action, ApiError};

    pub(crate) use super::ModuleCtx;
}

/// Gating requirements per module.
fn required_caps(module: ModuleId) -> &'static [Capability] {
    match module {
        ModuleId::PackagesNix => &[Capability::Nix],
        ModuleId::PackagesApk => &[Capability::Apk],
        ModuleId::PackagesFlatpak => &[Capability::Flatpak],
        ModuleId::Printers => &[Capability::Cups],
        ModuleId::Scanners => &[Capability::Sane],
        ModuleId::Firewall => &[Capability::Firewalld],
        ModuleId::Disks => &[Capability::Parted],
        ModuleId::Bluetooth => &[Capability::Bluez],
        ModuleId::Network => &[Capability::NetworkManager],
        ModuleId::Snapshots => &[Capability::Btrbk, Capability::Btrfs],
        ModuleId::Users => &[Capability::Shadow],
        ModuleId::Niri => &[Capability::Niri],
        ModuleId::Theming => &[Capability::Theming],
        ModuleId::Crontab => &[Capability::Crontab],
        ModuleId::Booster => &[Capability::Booster],
        ModuleId::Apparmor => &[Capability::Apparmor],
        ModuleId::Tracee => &[Capability::Tracee],
        ModuleId::Auditd => &[Capability::Auditd],
        ModuleId::Fail2ban => &[Capability::Fail2ban],
        ModuleId::Aide => &[Capability::Aide],
        ModuleId::Lynis => &[Capability::Lynis],
        ModuleId::Services
        | ModuleId::System
        | ModuleId::Config
        | ModuleId::Capabilities
        | ModuleId::Logs => &[],
    }
}

/// Route a validated call. `NotImplemented` for everything beyond v0.1 wiring.
pub async fn handle(
    module: ModuleId,
    action: &Action,
    ctx: &ModuleCtx<'_>,
) -> Result<serde_json::Value, ApiError> {
    // Binding rule: capability gate before ANY module action.
    if module == ModuleId::Services {
        let switch = module_switch(&ctx.config.modules, Capability::OpenRc);
        ctx.caps.ensure_available(switch, &[])?;
        if !ctx.caps.check(Capability::OpenRc) && !ctx.caps.check(Capability::Dinit) {
            return Err(ApiError::unavailable(
                "no supported init service manager",
                "boot OpenRC or dinit",
            ));
        }
    } else {
        for &cap in required_caps(module) {
            let switch = module_switch(&ctx.config.modules, cap);
            ctx.caps.ensure_available(switch, &[cap])?;
        }
    }

    match (module, action) {
        (ModuleId::System, Action::Status) => Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "protocol_version": ursine_api::PROTOCOL_VERSION,
            "auth": "shadow",
        })),
        // Poll a job log; the registry validates the id, the principal
        // binding and bounds the read.
        (ModuleId::System, Action::JobOutput { job_id, offset }) => {
            let out = ctx.jobs.output(ctx.principal, job_id, *offset)?;
            serde_json::to_value(out)
                .map_err(|e| ApiError::internal(format!("encode job output: {e}")))
        }
        // Power state and identity (SPEC-system): the init owns the shutdown,
        // so the handler resolves `dinit-reboot`/`reboot` itself instead of
        // borrowing the services backend.
        (ModuleId::System, action) => power::handle(action, ctx).await,
        (ModuleId::Capabilities, Action::List) => Ok(json!(ctx.caps.reports())),
        (ModuleId::Capabilities, Action::Refresh) => {
            ctx.caps.refresh();
            Ok(json!(ctx.caps.reports()))
        }
        (ModuleId::PackagesNix, action) => packages_nix::handle(action, ctx).await,

        (ModuleId::PackagesApk, action) => packages_apk::handle(action, ctx).await,

        (ModuleId::PackagesFlatpak, action) => packages_flatpak::handle(action, ctx).await,

        (ModuleId::Printers, action) => printers::handle(action, ctx).await,

        (ModuleId::Scanners, action) => scanners::handle(action, ctx).await,

        (ModuleId::Firewall, action) => firewall::handle(action, ctx).await,

        (ModuleId::Services, action) => services::handle(action, ctx).await,

        (ModuleId::Disks, action) => disks::handle(action, ctx).await,

        (ModuleId::Bluetooth, action) => bluetooth::handle(action, ctx).await,

        (ModuleId::Network, action) => network::handle(action, ctx).await,

        (ModuleId::Snapshots, action) => snapshots::handle(action, ctx).await,

        (ModuleId::Users, action) => users::handle(action, ctx).await,

        (ModuleId::Niri, action) => niri::handle(action, ctx).await,

        (ModuleId::Theming, action) => theming::handle(action, ctx).await,

        (ModuleId::Logs, action) => logs::handle(action, ctx).await,

        (ModuleId::Crontab, action) => crontab::handle(action, ctx).await,

        (ModuleId::Booster, action) => booster::handle(action, ctx).await,

        (ModuleId::Apparmor, action) => apparmor::handle(action, ctx).await,
        (ModuleId::Tracee, action) => tracee::handle(action, ctx).await,
        (ModuleId::Auditd, action) => auditd::handle(action, ctx).await,
        (ModuleId::Fail2ban, action) => fail2ban::handle(action, ctx).await,

        (ModuleId::Aide, action) => aide::handle(action, ctx).await,
        (ModuleId::Lynis, action) => lynis::handle(action, ctx),

        _ => Err(ApiError::invalid(format!(
            "action {} is not valid for module {}",
            action_name(action),
            module.as_str()
        ))),
    }
}

/// Stable action name for audit lines.
pub fn action_name(action: &Action) -> &'static str {
    match action {
        Action::Status => "status",
        Action::Init => "init",
        Action::JobOutput { .. } => "job_output",
        Action::Reboot => "reboot",
        Action::PowerOff => "poweroff",
        Action::SetHostname { .. } => "set_hostname",
        Action::SetTimezone { .. } => "set_timezone",
        Action::SystemIdentity => "system_identity",
        Action::ListTimezones => "list_timezones",
        Action::GetConfig => "get_config",
        Action::SetModuleSwitch { .. } => "set_module_switch",
        Action::SetUpdateAuto { .. } => "set_update_auto",
        Action::List => "list",
        Action::Refresh => "refresh",
        Action::ListInstalled => "list_installed_nix",
        Action::ListNixUpdates => "list_nix_updates",
        Action::ListApk => "list_apk",
        Action::SearchApk { .. } => "search_apk",
        Action::ListApkRepositories => "list_apk_repositories",
        Action::AddApkRepository { .. } => "add_apk_repository",
        Action::RemoveApkRepository { .. } => "remove_apk_repository",
        Action::InstallApk { .. } => "install_apk",
        Action::PreviewApkInstall { .. } => "preview_apk_install",
        Action::RemoveApk { .. } => "remove_apk",
        Action::UpgradeApk => "upgrade_apk",
        Action::ListApkUpdates { .. } => "list_apk_updates",
        Action::UpgradeApkPackage { .. } => "upgrade_apk_package",
        Action::ListFlatpak { .. } => "list_flatpak",
        Action::ListFlatpakRemotes { .. } => "list_flatpak_remotes",
        Action::ListFlatpakUpdates { .. } => "list_flatpak_updates",
        Action::AddFlatpakRemote { .. } => "add_flatpak_remote",
        Action::RemoveFlatpakRemote { .. } => "remove_flatpak_remote",
        Action::GetFlatpakInfo { .. } => "get_flatpak_info",
        Action::ListPrinters => "list_printers",
        Action::ListScanners => "list_scanners",
        Action::GetScannerConfig => "get_scanner_config",
        Action::SetScannerDevice { .. } => "set_scanner_device",
        Action::RemoveScannerDevice { .. } => "remove_scanner_device",
        Action::SetScannerDiscovery { .. } => "set_scanner_discovery",
        Action::PrinterJobs { .. } => "printer_jobs",
        Action::AddPrinter { .. } => "add_printer",
        Action::AddPrinterManual { .. } => "add_printer_manual",
        Action::RemovePrinter { .. } => "remove_printer",
        Action::SetDefaultPrinter { .. } => "set_default_printer",
        Action::SetPrinterOptions { .. } => "set_printer_options",
        Action::PausePrinter { .. } => "pause_printer",
        Action::CancelPrinterJobs { .. } => "cancel_printer_jobs",
        Action::SearchFlatpak { .. } => "search_flatpak",
        Action::InstallFlatpak { .. } => "install_flatpak",
        Action::RemoveFlatpak { .. } => "remove_flatpak",
        Action::UpdateFlatpak { .. } => "update_flatpak",
        Action::UpdateFlatpakApp { .. } => "update_flatpak_app",
        Action::RemoveFlatpakOrphans { .. } => "remove_flatpak_orphans",
        Action::Search { .. } => "search_nix",
        Action::ListNixRepositories { .. } => "list_nix_repositories",
        Action::AddNixRepository { .. } => "add_nix_repository",
        Action::RemoveNixRepository { .. } => "remove_nix_repository",
        Action::Install { .. } => "install_nix",
        Action::Remove { .. } => "remove_nix",
        Action::RemoveAll => "remove_all_nix",
        Action::RemoveRegex { .. } => "remove_regex_nix",
        Action::Upgrade { .. } => "upgrade_nix",
        Action::UpgradeRegex { .. } => "upgrade_regex_nix",
        Action::Generations => "generations_nix",
        Action::Rollback { .. } => "rollback_nix",
        Action::WipeHistory { .. } => "wipe_history_nix",
        Action::DiffClosures { .. } => "diff_closures_nix",
        Action::StoreGc => "store_gc_nix",
        Action::PruneGenerations { .. } => "prune_generations_nix",
        Action::ListSnapshots => "list_snapshots",
        Action::Stats => "stats",
        Action::CreateSnapshot { .. } => "create_snapshot",
        Action::RestoreSnapshot { .. } => "restore_snapshot",
        Action::GetBtrbkConfig => "get_btrbk_config",
        Action::InitBtrbkConfig => "init_btrbk_config",
        Action::SetBtrbkConfig { .. } => "set_btrbk_config",
        Action::DeleteSnapshot { .. } => "delete_snapshot",
        Action::DeleteSnapshots { .. } => "delete_snapshots",
        Action::ListUsers => "list_users",
        Action::CreateUser { .. } => "create_user",
        Action::DeleteUser { .. } => "delete_user",
        Action::SetPassword { .. } => "set_password",
        Action::ListGroups => "list_groups",
        Action::SetGroups { .. } => "set_groups",
        Action::GetNiriConfig => "get_niri_config",
        Action::ValidateNiriConfig { .. } => "validate_niri_config",
        Action::SetNiriSection { .. } => "set_niri_section",
        Action::ThemeDetect => "theme_detect",
        Action::ThemeGet => "theme_get",
        Action::ThemeApply { .. } => "theme_apply",
        Action::WallpaperSet { .. } => "wallpaper_set",
        Action::LogList => "log_list",
        Action::LogRead { .. } => "log_read",
        Action::LogSearch { .. } => "log_search",
        Action::CrontabGet => "crontab_get",
        Action::CrontabSet { .. } => "crontab_set",
        Action::BoosterConfigGet => "booster_config_get",
        Action::BoosterConfigSet { .. } => "booster_config_set",
        Action::BoosterRegenerate => "booster_regenerate",
        Action::ApkRemoveRegex { .. } => "apk_remove_regex",
        Action::ApkUpgradeRegex { .. } => "apk_upgrade_regex",
        Action::FlatpakRemoveRegex { .. } => "flatpak_remove_regex",
        Action::FlatpakUpgradeRegex { .. } => "flatpak_upgrade_regex",
        Action::ApparmorStatus => "apparmor_status",
        Action::ApparmorSetMode { .. } => "apparmor_set_mode",
        Action::ApparmorLoad { .. } => "apparmor_load",
        Action::ApparmorCheck { .. } => "apparmor_check",
        Action::ApparmorRemove { .. } => "apparmor_remove",
        Action::ApparmorReloadAll => "apparmor_reload_all",
        Action::ApparmorUnconfined => "apparmor_unconfined",
        Action::ApparmorRemoveUnknown => "apparmor_remove_unknown",
        Action::ApparmorProfileGet { .. } => "apparmor_profile_get",
        Action::ApparmorProfileSet { .. } => "apparmor_profile_set",
        Action::ApparmorNotificationsEnable => "apparmor_notifications_enable",
        Action::ApparmorCleanprof { .. } => "apparmor_cleanprof",
        Action::ApparmorAutodep { .. } => "apparmor_autodep",
        Action::ApparmorFeaturesAbi => "apparmor_features_abi",
        Action::ApparmorDecode { .. } => "apparmor_decode",
        Action::AuditdStatus => "auditd_status",
        Action::AuditdSearch { .. } => "auditd_search",
        Action::AuditdReport { .. } => "auditd_report",
        Action::ApparmorEasyprof { .. } => "apparmor_easyprof",
        Action::ApparmorEasyprofList { .. } => "apparmor_easyprof_list",
        Action::TraceeStatus => "tracee_status",
        Action::TraceeEvents { .. } => "tracee_events",
        Action::Fail2banStatus => "fail2ban_status",
        Action::Fail2banBan { .. } => "fail2ban_ban",
        Action::Fail2banUnban { .. } => "fail2ban_unban",
        Action::Fail2banSettings => "fail2ban_settings",
        Action::Fail2banSetSettings { .. } => "fail2ban_set_settings",
        Action::AideStatus => "aide_status",
        Action::AideCheck => "aide_check",
        Action::AideUpdate => "aide_update",
        Action::AideInit => "aide_init",
        Action::LynisReport => "lynis_report",
        Action::LynisAudit => "lynis_audit",
        Action::GetFirewall => "get_firewall",
        Action::SetDefaultFirewallZone { .. } => "set_default_firewall_zone",
        Action::AddFirewallService { .. } => "add_firewall_service",
        Action::RemoveFirewallService { .. } => "remove_firewall_service",
        Action::AddFirewallPort { .. } => "add_firewall_port",
        Action::RemoveFirewallPort { .. } => "remove_firewall_port",
        Action::ReloadFirewall => "reload_firewall",
        Action::SetFirewallEnabled { .. } => "set_firewall_enabled",
        Action::CreateFirewallService { .. } => "create_firewall_service",
        Action::DeleteFirewallService { .. } => "delete_firewall_service",
        Action::ListServices => "list_services",
        Action::ServiceAction { .. } => "service_action",
        Action::ListDisks => "list_disks",
        Action::FormatDisk { .. } => "format_disk",
        Action::PartitionCreate { .. } => "partition_create",
        Action::PartitionDelete { .. } => "partition_delete",
        Action::MountDisk { .. } => "mount_disk",
        Action::UnmountDisk { .. } => "unmount_disk",
        Action::GetBluetooth => "get_bluetooth",
        Action::SetBluetoothPower { .. } => "set_bluetooth_power",
        Action::ScanBluetooth => "scan_bluetooth",
        Action::BluetoothAction { .. } => "bluetooth_action",
        Action::GetNetwork => "get_network",
        Action::SetWifiEnabled { .. } => "set_wifi_enabled",
        Action::ConnectWifi { .. } => "connect_wifi",
        Action::ConnectNetwork { .. } => "connect_network",
        Action::DisconnectNetwork { .. } => "disconnect_network",
        Action::SetNetworkIpv4 { .. } => "set_network_ipv4",
        Action::ForgetNetwork { .. } => "forget_network",
        Action::SetNetworkConnection { .. } => "set_network_connection",
    }
}

/// Response helper (kept here so dispatch stays lean).
/// Resolve a user's home from `/etc/passwd`. Shared by the niri editor
/// and the Flatpak override paths. Fails closed: no password entry, no
/// home.
pub fn home_for_user(user: &str) -> Result<PathBuf, ApiError> {
    let raw = std::fs::read_to_string("/etc/passwd")
        .map_err(|e| ApiError::internal(format!("read /etc/passwd: {e}")))?;
    let home = raw.lines().find_map(|line| {
        let mut fields = line.split(':');
        if fields.next()? != user {
            return None;
        }
        let _password = fields.next()?;
        let _uid = fields.next()?;
        let _gid = fields.next()?;
        let _gecos = fields.next()?;
        fields.next().map(PathBuf::from)
    });
    let home = home.ok_or_else(|| {
        ApiError::new(
            ursine_api::ErrorCode::NotFound,
            format!("no password entry for {user}"),
        )
    })?;
    if !home.is_absolute() {
        return Err(ApiError::invalid("user home is not absolute"));
    }
    Ok(home)
}

pub fn ok(id: Option<u64>, value: serde_json::Value) -> Response {
    Response::ok(id, value)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)] // tests use the host temp dir
    use super::*;
    use crate::capabilities::checks::Sysinfo;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    struct AllMissing;
    impl Sysinfo for AllMissing {
        fn path_exists(&self, _p: &Path) -> bool {
            false
        }
        fn read_trimmed(&self, _p: &Path) -> Option<String> {
            None
        }
        fn cmd_in_path(&self, _c: &str) -> bool {
            false
        }
    }

    fn ctx_with<S: Sysinfo + 'static>(sys: S) -> (Registry, UrsineConfig, PathBuf) {
        (
            Registry::new(Arc::new(sys)),
            UrsineConfig::default(),
            PathBuf::from("/tmp/none.toml"),
        )
    }

    /// Per-test job registry + principal so handlers get a full `ModuleCtx`.
    struct TestEnv {
        jobs: JobRegistry,
        principal: Principal,
    }

    fn test_env(name: &str) -> TestEnv {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("ursine-ctx-{name}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clock = crate::clock::ManualClock::new(0);
        let audit = crate::audit::AuditLog::open(dir.join("audit.jsonl"), clock.clone()).unwrap();
        let jobs = JobRegistry::new(dir.join("jobs"), Arc::new(audit), clock).unwrap();
        TestEnv {
            jobs,
            principal: Principal::local("skea999", Vec::new()),
        }
    }

    impl TestEnv {
        /// The `ModuleCtx` every handler test needs; the config is cloned so
        /// each test can mutate its own copy.
        fn ctx<'a>(&'a self, caps: &'a Registry, config: &UrsineConfig) -> ModuleCtx<'a> {
            ModuleCtx {
                caps,
                config: config.clone(),
                as_user: "u",
                jobs: &self.jobs,
                principal: &self.principal,
            }
        }
    }

    #[tokio::test]
    async fn system_status_reports_shadow_auth() {
        let (caps, cfg, _path) = ctx_with(AllMissing);
        let env = test_env("ctx");
        let ctx = env.ctx(&caps, &cfg);
        let v = handle(ModuleId::System, &Action::Status, &ctx)
            .await
            .unwrap();
        assert_eq!(v["auth"], "shadow");
        assert_eq!(v["protocol_version"], ursine_api::PROTOCOL_VERSION);
    }

    #[tokio::test]
    async fn capabilities_list_returns_every_probed_capability() {
        let (caps, cfg, _path) = ctx_with(AllMissing);
        let env = test_env("ctx");
        let ctx = env.ctx(&caps, &cfg);
        let v = handle(ModuleId::Capabilities, &Action::List, &ctx)
            .await
            .unwrap();
        assert_eq!(v.as_array().unwrap().len(), Capability::ALL.len());
    }

    #[tokio::test]
    async fn package_actions_gated_before_notimplemented() {
        let (caps, cfg, _path) = ctx_with(AllMissing);
        let env = test_env("ctx");
        let ctx = env.ctx(&caps, &cfg);
        let err = handle(ModuleId::PackagesNix, &Action::ListInstalled, &ctx)
            .await
            .unwrap_err();
        // nix missing on fake machine -> gating error wins over NotImplemented
        assert_eq!(err.code, ursine_api::ErrorCode::Unavailable);
        assert!(err.fix.is_some());
    }

    #[tokio::test]
    async fn disabled_module_is_unavailable_even_if_forced_off() {
        let (caps, mut cfg, _path) = ctx_with(AllMissing);
        cfg.modules.packages_nix = ursine_api::TriState::Off;
        let env = test_env("ctx");
        let ctx = env.ctx(&caps, &cfg);
        let err = handle(
            ModuleId::PackagesNix,
            &Action::Search {
                query: "hello".into(),
                repo: None,
            },
            &ctx,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, ursine_api::ErrorCode::Unavailable);
    }

    #[tokio::test]
    async fn invalid_module_action_combo_is_rejected() {
        let (caps, cfg, _path) = ctx_with(AllMissing);
        let env = test_env("ctx");
        let ctx = env.ctx(&caps, &cfg);
        let err = handle(
            ModuleId::System,
            &Action::Install {
                package: "x".into(),
            },
            &ctx,
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, ursine_api::ErrorCode::Invalid);
    }
}
