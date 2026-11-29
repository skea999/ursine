//! Generic command surface: `ursinectl <module> <action> [key=value ...]`.
//!
//! Values are parsed as JSON when they are valid JSON (`dry_run=true`,
//! `keep=3`, `value={...}`) and fall back to plain strings, then fed to the
//! SAME serde `Action` tag the wire uses — so every action that exists in the
//! API is reachable from the CLI by construction. `key=@path` reads a file,
//! `key=-` reads stdin; `password`/`new_password` MUST use `-` (never argv).

use std::fmt::Write as _;
use std::path::PathBuf;

use ursine_api::catalogue::{self, ActionSpec, Effect, Gate};
use ursine_api::Action;

/// Parsed command line (everything after argv\[0\]).
#[derive(Debug)]
pub enum Cmd {
    Help(Option<String>),
    Version,
    /// Print the machine-readable action catalogue (no root, no side effect).
    Actions {
        /// One compact JSON document instead of the aligned table.
        json: bool,
    },
    Run(RunOpts),
}

#[derive(Debug)]
pub struct RunOpts {
    pub json: bool,
    pub yes: bool,
    /// `--read-only`: the session issued for this run cannot mutate anything.
    pub read_only: bool,
    pub as_user: Option<String>,
    pub config: PathBuf,
    pub module: String,
    pub action: String,
    pub pairs: Vec<(String, String)>,
}

pub const USAGE: &str = "\
ursinectl — Ursine root CLI (in-process; works in a chroot)

USAGE: sudo ursinectl [--json] [--yes] [--read-only] [--as-user USER] \\
                      [--config PATH] <module> <action> [key=value ...]

  Values are JSON when possible (dry_run=true, keep=3), else plain strings.
  key=@path reads a file; key=- reads stdin.
  `ursinectl actions [--json]` prints the action catalogue (wire name,
  module, read-only vs mutating, --yes gate, parameters). No root needed.
  password/new_password MUST be key=- (never on the command line).
  Destructive actions require --yes.
  --read-only issues a read-only session: every mutating action is refused
  with a typed `forbidden` error. Reads and dry runs still work.
  --as-user USER targets another account: the user must EXIST (typed
  error otherwise). theming/crontab/nix accept a foreign target only
  when running as root; theming has no root fallback — pass --as-user.

MODULES (wire name; short alias in parentheses):
  system              status, job_output, reboot, poweroff,
                      set_hostname, set_timezone, system_identity,
                      list_timezones
  config              init, get_config, set_module_switch,
                      set_update_auto
  capabilities(caps)  list, refresh
  packages_nix(nix)   list_installed_nix, search_nix, install_nix,
                      remove_nix, remove_all_nix, remove_regex_nix,
                      upgrade_nix, upgrade_regex_nix, generations_nix,
                      rollback_nix, wipe_history_nix, diff_closures_nix,
                      store_gc_nix, prune_generations_nix,
                      list_nix_repositories, add_nix_repository,
                      remove_nix_repository, list_nix_updates
  packages_apk(apk)   list_apk, search_apk,
                      apk_remove_regex, apk_upgrade_regex,
                      list_apk_repositories, add_apk_repository,
                      remove_apk_repository, install_apk,
                      preview_apk_install, remove_apk, upgrade_apk,
                      list_apk_updates, upgrade_apk_package
  packages_flatpak(flatpak)
                      list_flatpak, list_flatpak_remotes,
                      list_flatpak_updates, search_flatpak,
                      install_flatpak, get_flatpak_info, remove_flatpak,
                      update_flatpak, update_flatpak_app,
                      remove_flatpak_orphans, add_flatpak_remote,
                      remove_flatpak_remote, flatpak_remove_regex,
                      flatpak_upgrade_regex
  printers            list_printers, printer_jobs, add_printer,
                      add_printer_manual, remove_printer,
                      set_default_printer, set_printer_options,
                      pause_printer, cancel_printer_jobs
  scanners            list_scanners, get_scanner_config, set_scanner_device,
                      remove_scanner_device, set_scanner_discovery
  network             get_network, set_wifi_enabled, connect_wifi,
                      connect_network, disconnect_network, forget_network,
                      set_network_connection, set_network_ipv4
  bluetooth           get_bluetooth, set_bluetooth_power, scan_bluetooth,
                      bluetooth_action
  disks               list_disks, mount_disk, unmount_disk,
                      format_disk, partition_create, partition_delete
  services            list_services, service_action
  firewall            get_firewall, set_default_firewall_zone,
                      add_firewall_service, remove_firewall_service,
                      add_firewall_port, remove_firewall_port,
                      reload_firewall, set_firewall_enabled,
                      create_firewall_service, delete_firewall_service
  snapshots           list_snapshots, stats, create_snapshot,
                      restore_snapshot, get_btrbk_config, init_btrbk_config,
                      set_btrbk_config, delete_snapshot, delete_snapshots
  users               list_users, create_user, delete_user, set_password,
                      list_groups, set_groups
  niri                get_niri_config, validate_niri_config,
                      set_niri_section
  theming             theme_detect, theme_get, theme_apply, wallpaper_set
  logs                log_list, log_read, log_search
  crontab             crontab_get, crontab_set
  booster             booster_config_get, booster_config_set,
                      booster_regenerate
  apparmor            apparmor_status, apparmor_set_mode, apparmor_load,
                      apparmor_check, apparmor_remove, apparmor_reload_all,
                      apparmor_unconfined, apparmor_remove_unknown,
                      apparmor_profile_get, apparmor_profile_set,
                      apparmor_notifications_enable, apparmor_cleanprof,
                      apparmor_autodep, apparmor_features_abi,
                      apparmor_decode, apparmor_easyprof,
                      apparmor_easyprof_list
  tracee              tracee_status, tracee_events
  auditd              auditd_status, auditd_search, auditd_report
  fail2ban            fail2ban_status, fail2ban_ban, fail2ban_unban,
                      fail2ban_settings, fail2ban_set_settings
  aide                aide_status, aide_check, aide_update, aide_init
  lynis               lynis_report, lynis_audit

EXAMPLES:
  ursinectl system status
  ursinectl system set_hostname name=feral-box
  ursinectl system set_timezone zone=Europe/Rome
  ursinectl system reboot --yes
  ursinectl caps list
  ursinectl nix search_nix query=niri
  ursinectl apk install_apk package=niri --yes
  ursinectl crontab crontab_set content=@my.cron --yes
  printf 'secret\\n' | ursinectl users set_password uid=1000 new_password=- --yes
  ursinectl logs log_read file=pmelog.log lines=200
";

/// Parse argv (without argv\[0\]).
pub fn parse(args: &[String]) -> Result<Cmd, String> {
    let mut json = false;
    let mut yes = false;
    let mut read_only = false;
    let mut as_user = None;
    let mut config = PathBuf::from("/etc/ursine/config.toml");
    let mut positional = Vec::new();
    let mut pairs = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                let module = it.next().map(String::from);
                return Ok(Cmd::Help(module));
            }
            "--version" => return Ok(Cmd::Version),
            "--json" => json = true,
            "--yes" | "-y" => yes = true,
            "--read-only" => read_only = true,
            "--as-user" => {
                let v = it.next().ok_or("--as-user needs a user")?;
                as_user = Some(v.clone());
            }
            "--config" => {
                let v = it.next().ok_or("--config needs a path")?;
                config = PathBuf::from(v);
            }
            other if let Some(v) = other.strip_prefix("--as-user=") => {
                as_user = Some(v.to_string());
            }
            other if let Some(v) = other.strip_prefix("--config=") => {
                config = PathBuf::from(v);
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option {other:?}"));
            }
            other if other.contains('=') => {
                let (k, v) = other
                    .split_once('=')
                    .ok_or_else(|| format!("bad pair {other:?}"))?;
                if k.is_empty() {
                    return Err(format!("empty key in {other:?}"));
                }
                pairs.push((k.to_string(), v.to_string()));
            }
            other => positional.push(other.to_string()),
        }
    }
    if positional.len() == 1 && pairs.is_empty() {
        let only = positional.remove(0);
        // `ursinectl actions` is the catalogue subcommand, not a module.
        if only == "actions" {
            return Ok(Cmd::Actions { json });
        }
        // `ursinectl nix` → module help
        return Ok(Cmd::Help(Some(only)));
    }
    if positional.len() != 2 {
        return Err("expected <module> <action> [key=value ...]".to_string());
    }
    let mut module = positional.remove(0);
    let action = positional.remove(0);
    module = resolve_module_alias(&module)?;
    Ok(Cmd::Run(RunOpts {
        json,
        yes,
        read_only,
        as_user,
        config,
        module,
        action,
        pairs,
    }))
}

/// Short aliases for the long wire module names.
fn resolve_module_alias(name: &str) -> Result<String, String> {
    let wire = match name {
        "nix" => "packages_nix",
        "apk" => "packages_apk",
        "flatpak" => "packages_flatpak",
        "caps" | "cap" => "capabilities",
        other => other,
    };
    // Fail fast on unknown module names (serde knows the real set).
    let ok =
        serde_json::from_value::<ursine_api::ModuleId>(serde_json::Value::String(wire.to_string()))
            .is_ok();
    if !ok {
        return Err(format!("unknown module {name:?} (see ursinectl --help)"));
    }
    Ok(wire.to_string())
}

/// Build a wire `Action` from the action tag plus `key=value` pairs
/// (secrets read from the process stdin).
pub fn build_action(action: &str, pairs: &[(String, String)]) -> Result<Action, String> {
    build_action_with(action, pairs, read_secret_from_stdin)
}

/// [`build_action`] with an injectable secret reader (tests must never
/// block on the real stdin).
pub fn build_action_with(
    action: &str,
    pairs: &[(String, String)],
    mut read_line: impl FnMut() -> Result<String, String>,
) -> Result<Action, String> {
    let mut map = serde_json::Map::new();
    map.insert(
        "action".to_string(),
        serde_json::Value::String(action.to_string()),
    );
    for (key, raw) in pairs {
        if map.contains_key(key) {
            return Err(format!("duplicate key {key:?}"));
        }
        let value = match key.as_str() {
            // Secrets never ride on argv (visible in /proc).
            "password" | "new_password" => read_secret(raw, &mut read_line)?,
            _ => expand_value(raw)?,
        };
        map.insert(key.clone(), value);
    }
    let provided = map.clone();
    let value: Action =
        parse_action(&map).map_err(|e| format!("invalid arguments for action {action:?}: {e}"))?;
    // serde ignores unknown fields (wire back-compat); a typo'd key on the
    // CLI would otherwise vanish silently (`dry_ru=true` == not dry-run).
    let encoded =
        serde_json::to_value(&value).map_err(|e| format!("encode action {action:?}: {e}"))?;
    if let Some(obj) = encoded.as_object() {
        for (key, val) in &provided {
            if key == "action" || val.is_null() {
                continue;
            }
            if !obj.contains_key(key) {
                return Err(format!("unknown field {key:?} for action {action:?}"));
            }
        }
    }
    Ok(value)
}

/// Deserialize an `Action` from the wire map. When a scalar lands in a
/// string field (`port=8080` — JSON gives a number, the field wants
/// `String`), retry with that single value coerced to its text form; all
/// other values stay typed (`keep=3` remains a number).
fn parse_action(
    map: &serde_json::Map<String, serde_json::Value>,
) -> Result<Action, serde_json::Error> {
    let first = serde_json::from_value::<Action>(serde_json::Value::Object(map.clone()));
    let Err(err) = first else {
        return first;
    };
    for (key, val) in map {
        if key == "action"
            || !matches!(
                val,
                serde_json::Value::Number(_) | serde_json::Value::Bool(_)
            )
        {
            continue;
        }
        let mut coerced = map.clone();
        coerced.insert(key.clone(), serde_json::Value::String(val.to_string()));
        if let Ok(action) = serde_json::from_value::<Action>(serde_json::Value::Object(coerced)) {
            return Ok(action);
        }
    }
    Err(err)
}

/// `key=-` reads one line from the reader; anything else is refused for
/// secrets (argv is visible in /proc).
fn read_secret(
    raw: &str,
    read_line: &mut impl FnMut() -> Result<String, String>,
) -> Result<serde_json::Value, String> {
    if raw != "-" {
        return Err(format!(
            "secrets must not appear on the command line; use {raw}=- and type or pipe the value"
        ));
    }
    let line = read_line()?;
    Ok(serde_json::Value::String(
        line.trim_end_matches(['\n', '\r']).to_string(),
    ))
}

/// The production reader: one line from the process stdin.
fn read_secret_from_stdin() -> Result<String, String> {
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("read secret from stdin: {e}"))?;
    Ok(line)
}

/// `@path` reads a file, `-` reads stdin whole, JSON parses, else string.
fn expand_value(raw: &str) -> Result<serde_json::Value, String> {
    if let Some(path) = raw.strip_prefix('@') {
        if path.is_empty() {
            return Err("@ needs a path".to_string());
        }
        let content = std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))?;
        return Ok(serde_json::Value::String(content));
    }
    if raw == "-" {
        use std::io::Read as _;
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("read stdin: {e}"))?;
        return Ok(serde_json::Value::String(buf));
    }
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) {
        return Ok(v);
    }
    Ok(serde_json::Value::String(raw.to_string()))
}

/// Actions that delete, roll back or overwrite state: `--yes` required.
///
/// The classification lives in `ursine_api` ([`Action::is_destructive`]) so
/// there is exactly ONE list: the CLI, the GUI and `ursinectl actions --json`
/// cannot disagree. Dry-run/preview variants are not destructive.
pub fn is_destructive(action: &Action) -> bool {
    action.is_destructive()
}

/// Human-readable catalogue table for `ursinectl actions`.
///
/// One line per action in catalogue order; a trailing `?` marks a parameter
/// the request may omit (`#[serde(default)]`). Clients should read
/// `ursinectl actions --json` instead of parsing this.
pub fn actions_table() -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<30} {:<17} {:<10} {:<11} PARAMS",
        "ACTION", "MODULE", "EFFECT", "DESTRUCTIVE"
    );
    for spec in catalogue::ACTIONS {
        let row = format!(
            "{:<30} {:<17} {:<10} {:<11} {}",
            spec.name,
            spec.module.as_str(),
            effect_label(spec),
            gate_label(spec),
            params_label(spec)
        );
        let _ = writeln!(out, "{}", row.trim_end());
    }
    out
}

/// `read-only` / `mutating` for the table; a read with a `writes_when`
/// condition names it, e.g. `read-only (writes when refresh=true)`.
fn effect_label(spec: &ActionSpec) -> String {
    let base = match spec.effect {
        Effect::ReadOnly => "read-only",
        Effect::Mutating => "mutating",
    };
    if spec.writes_when.is_empty() {
        return base.to_string();
    }
    let conditions: Vec<String> = spec
        .writes_when
        .iter()
        .map(|flag| format!("{flag}=true"))
        .collect();
    format!("{base} (writes when {})", conditions.join(", "))
}

/// `--yes` column: `no`, `always` or `by request` (payload decides).
fn gate_label(spec: &ActionSpec) -> &'static str {
    match spec.gate {
        Gate::Never => "no",
        Gate::Always => "always",
        Gate::Request => "by request",
    }
}

/// Comma-separated parameters, optional ones marked with `?`.
fn params_label(spec: &ActionSpec) -> String {
    let mut out = String::new();
    for param in spec.params {
        if !out.is_empty() {
            out.push_str(", ");
        }
        out.push_str(param.name);
        if !param.required {
            out.push('?');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn parses_module_action_and_pairs() {
        let Cmd::Run(opts) =
            parse(&args(&["--json", "apk", "install_apk", "package=niri"])).unwrap()
        else {
            panic!("want run");
        };
        assert!(opts.json);
        assert_eq!(opts.module, "packages_apk");
        assert_eq!(opts.action, "install_apk");
        let action = build_action(&opts.action, &opts.pairs).unwrap();
        assert_eq!(
            action,
            Action::InstallApk {
                package: "niri".into()
            }
        );
    }

    #[test]
    fn user_actions_accept_a_name() {
        let Cmd::Run(opts) = parse(&args(&[
            "users",
            "set_password",
            "name=alice",
            "new_password=-",
        ]))
        .unwrap() else {
            panic!("want run");
        };
        let action = build_action_with(&opts.action, &opts.pairs, || Ok("secret".into())).unwrap();
        assert_eq!(
            action,
            Action::SetPassword {
                uid: None,
                name: Some("alice".into()),
                new_password: "secret".into(),
            }
        );
        // uid and name are alternatives; both is refused by the handler,
        // but the wire type accepts the pair (the CLI must not guess).
        assert!(parse(&args(&[
            "users",
            "delete_user",
            "name=alice",
            "remove_files=true"
        ]))
        .is_ok());
    }

    #[test]
    fn aliases_resolve() {
        let Cmd::Run(opts) = parse(&args(&["nix", "search_nix", "query=x"])).unwrap() else {
            panic!("want run");
        };
        assert_eq!(opts.module, "packages_nix");
        assert!(parse(&args(&["nope", "list"])).is_err());
    }

    #[test]
    fn json_scalars_and_strings() {
        let a = build_action("wipe_history_nix", &[("dry_run".into(), "true".into())]).unwrap();
        assert_eq!(
            a,
            Action::WipeHistory {
                older_than: None,
                dry_run: true
            }
        );
        let a = build_action(
            "prune_generations_nix",
            &[
                ("keep".into(), "3".into()),
                ("dry_run".into(), "false".into()),
            ],
        )
        .unwrap();
        assert_eq!(
            a,
            Action::PruneGenerations {
                keep: 3,
                dry_run: false,
                expected_current: None,
                expected_delete: None,
            }
        );
        // Non-JSON stays a string.
        let a = build_action("search_nix", &[("query".into(), "niri".into())]).unwrap();
        assert_eq!(
            a,
            Action::Search {
                query: "niri".into(),
                repo: None,
            }
        );
    }

    #[test]
    fn legacy_nix_action_names_still_build() {
        // The bare tags of the nix actions stay deserialization aliases, so a
        // script written before the rename keeps running unchanged.
        let pairs = |items: &[(&str, &str)]| -> Vec<(String, String)> {
            items
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect()
        };
        for (legacy, new, args) in [
            ("list_installed", "list_installed_nix", pairs(&[])),
            ("search", "search_nix", pairs(&[("query", "niri")])),
            ("install", "install_nix", pairs(&[("package", "hello")])),
            ("remove", "remove_nix", pairs(&[("package", "hello")])),
            ("remove_all", "remove_all_nix", pairs(&[])),
            (
                "remove_regex",
                "remove_regex_nix",
                pairs(&[("pattern", "^py"), ("dry_run", "true")]),
            ),
            ("upgrade", "upgrade_nix", pairs(&[("all", "true")])),
            (
                "upgrade_regex",
                "upgrade_regex_nix",
                pairs(&[("pattern", "^py"), ("dry_run", "true")]),
            ),
            ("generations", "generations_nix", pairs(&[])),
            ("rollback", "rollback_nix", pairs(&[("generation", "42")])),
            (
                "wipe_history",
                "wipe_history_nix",
                pairs(&[("dry_run", "true")]),
            ),
            (
                "diff_closures",
                "diff_closures_nix",
                pairs(&[("generation", "3")]),
            ),
            ("store_gc", "store_gc_nix", pairs(&[])),
            (
                "prune_generations",
                "prune_generations_nix",
                pairs(&[("keep", "3"), ("dry_run", "true")]),
            ),
        ] {
            let old = build_action(legacy, &args).unwrap_or_else(|e| panic!("{legacy}: {e}"));
            let renamed = build_action(new, &args).unwrap_or_else(|e| panic!("{new}: {e}"));
            assert_eq!(old, renamed, "{legacy} and {new} must build one action");
        }
    }

    #[test]
    fn secrets_refuse_argv() {
        let err = build_action(
            "set_password",
            &[
                ("uid".into(), "1000".into()),
                ("new_password".into(), "hunter2".into()),
            ],
        )
        .unwrap_err();
        assert!(err.contains("command line"), "{err}");
    }

    #[test]
    fn unknown_action_is_rejected() {
        assert!(build_action("frobnicate", &[]).is_err());
    }

    #[test]
    fn destructive_classification_delegates_to_the_api() {
        // The CLI holds no second list: the answer is the API classification,
        // and `samples.rs` checks every action's expectation through it.
        let samples = [
            Action::RemoveAll,
            Action::CrontabSet {
                content: String::new(),
            },
            Action::WipeHistory {
                older_than: None,
                dry_run: true,
            },
            Action::WipeHistory {
                older_than: None,
                dry_run: false,
            },
            Action::ListApk,
            Action::ListApkUpdates { refresh: false },
            Action::SetFirewallEnabled { enabled: false },
            Action::ApparmorSetMode {
                path: "/etc/apparmor.d/local/usr.bin.niri".into(),
                mode: "disable".into(),
            },
        ];
        for action in &samples {
            assert_eq!(
                is_destructive(action),
                action.is_destructive(),
                "{action:?}"
            );
        }
        assert!(is_destructive(&Action::RemoveAll));
        assert!(!is_destructive(&Action::ListApk));
    }

    #[test]
    fn equals_forms_and_option_edge_cases() {
        let Cmd::Run(opts) = parse(&args(&[
            "--as-user=bob",
            "--config=/tmp/x.toml",
            "nix",
            "generations_nix",
        ]))
        .unwrap() else {
            panic!("want run");
        };
        assert_eq!(opts.as_user.as_deref(), Some("bob"));
        assert_eq!(opts.config, PathBuf::from("/tmp/x.toml"));
        assert!(!opts.read_only, "write access is the default");
        assert!(parse(&args(&["--nope"])).is_err());
        assert!(parse(&args(&["--as-user"])).is_err());
        assert!(parse(&args(&["--config"])).is_err());
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["only-module"])).is_ok(), "module help");
        assert!(parse(&args(&["a", "b", "c"])).is_err());
    }

    #[test]
    fn read_only_flag_scopes_the_run() {
        let Cmd::Run(opts) = parse(&args(&["--read-only", "system", "status"])).unwrap() else {
            panic!("want run");
        };
        assert!(opts.read_only);
        assert_eq!(opts.module, "system");
        assert_eq!(opts.action, "status");
    }

    #[test]
    fn duplicate_and_empty_keys_are_rejected() {
        assert!(build_action(
            "search_nix",
            &[("query".into(), "a".into()), ("query".into(), "b".into())]
        )
        .is_err());
        assert!(build_action("search_nix", &[(String::new(), "x".into())]).is_err());
    }

    #[test]
    fn at_file_expands_to_string_content() {
        let dir = manifest_artifacts("cli-at");
        let file = dir.join("cron.txt");
        std::fs::write(&file, "* * * * * true\n").unwrap();
        let a = build_action(
            "crontab_set",
            &[("content".into(), format!("@{}", file.display()))],
        )
        .unwrap();
        assert_eq!(
            a,
            Action::CrontabSet {
                content: "* * * * * true\n".into()
            }
        );
    }

    #[test]
    fn json_object_values_reach_typed_actions() {
        // LogCursor is internally tagged: {"mode":"end"} / {"mode":"before",...}.
        let a = build_action(
            "log_read",
            &[
                ("file".into(), "pmesg".into()),
                ("cursor".into(), "{\"mode\":\"end\"}".into()),
            ],
        )
        .unwrap();
        assert!(matches!(a, Action::LogRead { .. }));
        let a = build_action(
            "log_read",
            &[
                ("file".into(), "pmesg".into()),
                (
                    "cursor".into(),
                    "{\"mode\":\"before\",\"offset\":123}".into(),
                ),
            ],
        )
        .unwrap();
        assert_eq!(
            a,
            Action::LogRead {
                file: "pmesg".into(),
                lines: ursine_api::logs::default_log_lines(),
                cursor: ursine_api::LogCursor::Before { offset: 123 },
            }
        );
    }

    #[test]
    fn tri_state_and_bool_scalars() {
        let a = build_action(
            "set_module_switch",
            &[
                ("module".into(), "packages_nix".into()),
                ("value".into(), "auto".into()),
            ],
        )
        .unwrap();
        assert_eq!(
            a,
            Action::SetModuleSwitch {
                module: ursine_api::ModuleId::PackagesNix,
                value: ursine_api::TriState::Auto,
            }
        );
        let a = build_action(
            "set_scanner_discovery",
            &[("enabled".into(), "false".into())],
        )
        .unwrap();
        assert_eq!(a, Action::SetScannerDiscovery { enabled: false });
    }

    #[test]
    fn unknown_field_is_rejected_not_silently_dropped() {
        // dry_run is required for wipe_history_nix: provide it plus a typo.
        let err = build_action(
            "wipe_history_nix",
            &[
                ("dry_run".into(), "true".into()),
                ("dry_ru".into(), "true".into()),
            ],
        )
        .unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
        let err = build_action(
            "search_nix",
            &[("query".into(), "x".into()), ("queryy".into(), "x".into())],
        )
        .unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
        // Known fields still work, including Option + explicit null skip.
        assert!(build_action("rollback_nix", &[("generation".into(), "42".into())]).is_ok());
    }

    #[test]
    fn tri_state_rejects_garbage() {
        let err = build_action(
            "set_module_switch",
            &[
                ("module".into(), "logs".into()),
                ("value".into(), "banana".into()),
            ],
        )
        .unwrap_err();
        assert!(err.contains("invalid tri-state"), "{err}");
    }

    #[test]
    fn value_with_embedded_equals_is_preserved() {
        // split_once('=') must cut only the first separator.
        let a = build_action(
            "connect_network",
            &[("device".to_string(), "a=b".to_string())],
        )
        .unwrap();
        assert_eq!(
            a,
            Action::ConnectNetwork {
                device: "a=b".into()
            }
        );
    }

    #[test]
    fn at_prefix_without_a_path_is_rejected() {
        assert!(build_action("crontab_set", &[("content".to_string(), "@".to_string())]).is_err());
    }

    #[test]
    fn scalar_type_garbage_is_rejected_not_coerced() {
        // pause is a bool: a non-boolean word must fail both passes.
        let err = build_action(
            "pause_printer",
            &[
                ("name".to_string(), "p".to_string()),
                ("pause".to_string(), "banana".to_string()),
            ],
        )
        .unwrap_err();
        assert!(err.contains("invalid arguments"), "{err}");
        // A negative number cannot fill a u64 field.
        let err = build_action(
            "job_output",
            &[
                ("job_id".to_string(), "ffffffffffffffff".to_string()),
                ("offset".to_string(), "-1".to_string()),
            ],
        )
        .unwrap_err();
        assert!(err.contains("invalid arguments"), "{err}");
    }

    #[test]
    fn number_in_string_field_is_coerced_not_rejected() {
        // Users type port=8080; JSON yields a number, the field is String.
        let a = build_action(
            "add_firewall_port",
            &[
                ("zone".into(), "public".into()),
                ("port".into(), "8080".into()),
            ],
        )
        .unwrap();
        assert_eq!(
            a,
            Action::AddFirewallPort {
                zone: "public".into(),
                port: "8080".into()
            }
        );
        // A real type error (non-numeric garbage for a number field) still fails.
        assert!(build_action(
            "prune_generations_nix",
            &[
                ("keep".to_string(), "abc".to_string()),
                ("dry_run".to_string(), "false".to_string()),
            ]
        )
        .is_err());
    }

    /// Scratch dir under `artifacts/` (host temp is off-limits by policy).
    fn manifest_artifacts(tag: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../artifacts/test-ursinectl")
            .join(tag);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn help_and_version() {
        assert!(matches!(
            parse(&args(&["--help"])).unwrap(),
            Cmd::Help(None)
        ));
        assert!(matches!(
            parse(&args(&["--help", "nix"])).unwrap(),
            Cmd::Help(Some(m)) if m == "nix"
        ));
        assert!(matches!(
            parse(&args(&["--version"])).unwrap(),
            Cmd::Version
        ));
    }

    #[test]
    fn actions_subcommand_parses_with_and_without_json() {
        assert!(matches!(
            parse(&args(&["actions"])).unwrap(),
            Cmd::Actions { json: false }
        ));
        assert!(matches!(
            parse(&args(&["--json", "actions"])).unwrap(),
            Cmd::Actions { json: true }
        ));
        // A module name is still a help request, not the catalogue.
        assert!(matches!(
            parse(&args(&["actionsx"])).unwrap(),
            Cmd::Help(Some(m)) if m == "actionsx"
        ));
    }

    #[test]
    fn actions_table_lists_every_row_once() {
        let table = actions_table();
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(
            lines.len(),
            catalogue::ACTIONS.len() + 1,
            "header + one line per action"
        );
        assert!(lines[0].starts_with("ACTION "));
        for spec in catalogue::ACTIONS {
            let hits = lines
                .iter()
                .filter(|line| line.split_whitespace().next() == Some(spec.name))
                .count();
            assert_eq!(hits, 1, "{} must appear exactly once", spec.name);
        }
        // Parameters are shown, optional ones marked `?`.
        let install = lines
            .iter()
            .find(|line| line.split_whitespace().next() == Some("install_apk"))
            .unwrap();
        assert!(install.ends_with("package"), "{install}");
        let remove_regex = lines
            .iter()
            .find(|line| line.split_whitespace().next() == Some("remove_regex_nix"))
            .unwrap();
        assert!(
            remove_regex.ends_with("pattern, dry_run?"),
            "{remove_regex}"
        );
        // A read that a payload turns into a write names the condition.
        let refresh = lines
            .iter()
            .find(|line| line.split_whitespace().next() == Some("list_apk_updates"))
            .unwrap();
        assert!(
            refresh.contains("read-only (writes when refresh=true)"),
            "{refresh}"
        );
    }
}
