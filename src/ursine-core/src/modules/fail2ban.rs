//! fail2ban — brute-force bans through `fail2ban-client` (SPEC-fail2ban).
//!
//! No D-Bus (invariant 3): every read and write goes through the
//! `fail2ban-client` CLI. Ursine owns exactly one file,
//! `/etc/fail2ban/jail.d/90-ursine.conf`, which sorts after the package's
//! `50-feralos.conf` so its `[DEFAULT]` values win. The package files are
//! never edited.

use std::fmt::Write as _;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;
use ursine_api::{
    Action, ApiError, ErrorCode, Fail2banBanChange, Fail2banJail, Fail2banSettings, Fail2banStatus,
    Fail2banWritten,
};

use super::ModuleCtx;
use crate::modules::packages_nix::exec;

const CLIENT: [&str; 4] = [
    "/usr/bin/fail2ban-client",
    "/usr/sbin/fail2ban-client",
    "/bin/fail2ban-client",
    "/sbin/fail2ban-client",
];
/// The one file Ursine owns. It sorts after the package's `50-feralos.conf`,
/// so its `[DEFAULT]` values win; `*.conf` is the only pattern fail2ban reads
/// in `jail.d`, so the `.ursine-backup` slots next to it are never loaded.
const SETTINGS_FILE: &str = "/etc/fail2ban/jail.d/90-ursine.conf";
const TIMEOUT: Duration = Duration::from_secs(30);
/// Longest `ignoreip` list accepted; a longer one is a typo, not a policy.
const MAX_IGNORE_ENTRIES: usize = 64;
/// Upper bound of the `maxretry` count (fail2ban itself accepts any integer).
const MAX_RETRY: u32 = 100;

/// Serializes every writer of [`SETTINGS_FILE`] (GUI and CLI can both save).
static SET_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn handle(action: &Action, ctx: &ModuleCtx<'_>) -> Result<serde_json::Value, ApiError> {
    match action {
        Action::Fail2banStatus => Ok(json!(status().await?)),
        Action::Fail2banBan { jail, ip } => ban_change("banip", jail, ip).await,
        Action::Fail2banUnban { jail, ip } => ban_change("unbanip", jail, ip).await,
        Action::Fail2banSettings => Ok(json!(read_settings()?)),
        Action::Fail2banSetSettings {
            bantime,
            findtime,
            maxretry,
            ignoreip,
        } => {
            // Every supplied value is validated before the lock or any write.
            let next = merge_settings(
                read_settings()?,
                bantime
                    .as_deref()
                    .map(|v| validate_time(v, true))
                    .transpose()?,
                findtime
                    .as_deref()
                    .map(|v| validate_time(v, false))
                    .transpose()?,
                maxretry.map(validate_maxretry).transpose()?,
                ignoreip.as_deref().map(validate_ignore_list).transpose()?,
            );
            let written = save(&next, crate::backup_configs::copies_from(&ctx.config)).await?;
            Ok(json!(written))
        }
        _ => Err(ApiError::invalid("action is not valid for module fail2ban")),
    }
}

fn client() -> Result<&'static str, ApiError> {
    crate::tooling::find(&CLIENT)
        .ok_or_else(|| ApiError::unavailable("fail2ban-client not found", "apk add fail2ban"))
}

/// Whether the server answers its control socket. A stopped server is data,
/// not an error: the status view shows it and the ban actions refuse.
async fn is_running(client: &str) -> Result<bool, ApiError> {
    Ok(
        exec::run_root_program_tolerant(client, &["ping"], TIMEOUT, None)
            .await?
            .code
            == 0,
    )
}

async fn status() -> Result<Fail2banStatus, ApiError> {
    let client = client()?;
    if !is_running(client).await? {
        return Ok(Fail2banStatus {
            running: false,
            jails: Vec::new(),
        });
    }
    let listing = exec::run_root_program(client, &["status"], TIMEOUT).await?;
    let mut jails = Vec::new();
    for name in parse_jail_names(&listing.stdout) {
        let text = exec::run_root_program(client, &["status", &name], TIMEOUT).await?;
        jails.push(parse_jail(&name, &text.stdout)?);
    }
    Ok(Fail2banStatus {
        running: true,
        jails,
    })
}

async fn ban_change(verb: &str, jail: &str, ip: &str) -> Result<serde_json::Value, ApiError> {
    let ip = validate_ip(ip)?;
    let client = client()?;
    let status = status().await?;
    if !status.running {
        return Err(ApiError::unavailable(
            "fail2ban server is not running",
            "start the fail2ban service from the Services module",
        ));
    }
    if !status.jails.iter().any(|known| known.name == jail) {
        return Err(ApiError::new(
            ErrorCode::NotFound,
            format!("jail {jail} is not known to fail2ban"),
        )
        .with_fix("Pick a jail name from the jail list on the Login protection screen."));
    }
    exec::run_root_program(client, &["set", jail, verb, &ip], TIMEOUT).await?;
    Ok(json!(Fail2banBanChange {
        jail: jail.to_owned(),
        ip,
    }))
}

// ---- status parsing -----------------------------------------------------

/// Jail names from the `Jail list:` line of `fail2ban-client status`.
fn parse_jail_names(text: &str) -> Vec<String> {
    text.lines()
        .find_map(|line| tree_value(line, "Jail list:"))
        .map(|list| {
            list.split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// One jail from `fail2ban-client status <jail>`. A missing counter is an
/// error, never a zero: a changed output format must not look like a quiet jail.
fn parse_jail(name: &str, text: &str) -> Result<Fail2banJail, ApiError> {
    let number = |label: &str| -> Result<u64, ApiError> {
        text.lines()
            .find_map(|line| tree_value(line, label))
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| unexpected_output(name, label))
    };
    let words = |label: &str| -> Result<Vec<String>, ApiError> {
        text.lines()
            .find_map(|line| tree_value(line, label))
            .map(|value| value.split_whitespace().map(str::to_owned).collect())
            .ok_or_else(|| unexpected_output(name, label))
    };
    Ok(Fail2banJail {
        name: name.to_owned(),
        currently_failed: number("Currently failed:")?,
        total_failed: number("Total failed:")?,
        currently_banned: number("Currently banned:")?,
        total_banned: number("Total banned:")?,
        banned: words("Banned IP list:")?,
        files: words("File list:")?,
    })
}

/// The value after `label` on one line of fail2ban's tree output
/// (`|  |- Currently failed:\t0`), `None` when the line has another label.
fn tree_value<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    line.trim_start_matches(['|', '`', '-', ' '])
        .strip_prefix(label)
        .map(str::trim)
}

fn unexpected_output(jail: &str, label: &str) -> ApiError {
    ApiError::internal(format!(
        "unexpected fail2ban-client output for jail {jail}: no `{label}` line"
    ))
}

// ---- validation ---------------------------------------------------------

/// Canonical text of one address; refuses anything `IpAddr` does not parse.
fn validate_ip(value: &str) -> Result<String, ApiError> {
    value
        .parse::<IpAddr>()
        .map(|ip| ip.to_string())
        .map_err(|_| invalid_entry(value))
}

/// One `ignoreip` entry: an address, or a network with a prefix in range.
fn validate_ignore_entry(value: &str) -> Result<String, ApiError> {
    let (address, prefix) = match value.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (value, None),
    };
    let ip: IpAddr = address.parse().map_err(|_| invalid_entry(value))?;
    let Some(prefix) = prefix else {
        return Ok(ip.to_string());
    };
    let longest = if ip.is_ipv4() { 32 } else { 128 };
    let len = prefix
        .parse::<u8>()
        .ok()
        .filter(|len| *len <= longest)
        .ok_or_else(|| invalid_entry(value))?;
    Ok(format!("{ip}/{len}"))
}

fn validate_ignore_list(entries: &[String]) -> Result<Vec<String>, ApiError> {
    if entries.len() > MAX_IGNORE_ENTRIES {
        return Err(ApiError::invalid(format!(
            "ignored addresses: {} entries, the limit is {MAX_IGNORE_ENTRIES}",
            entries.len()
        ))
        .with_fix(
            "Keep the ignored list to 64 addresses or networks; put broader networks in one entry.",
        ));
    }
    entries
        .iter()
        .map(|entry| validate_ignore_entry(entry))
        .collect()
}

fn invalid_entry(value: &str) -> ApiError {
    ApiError::invalid(format!("not an address or network: {value}")).with_fix(
        "Use an IP address such as 192.0.2.10 or 2001:db8::7, or a network such as 203.0.113.0/24.",
    )
}

/// A fail2ban time: whole seconds or a number with one unit (`s m h d w`),
/// at most six digits. `-1` (forever) is allowed for the ban time only.
fn validate_time(value: &str, allow_forever: bool) -> Result<String, ApiError> {
    if allow_forever && value == "-1" {
        return Ok(value.to_owned());
    }
    let digits = value
        .strip_suffix(['s', 'm', 'h', 'd', 'w'])
        .unwrap_or(value);
    let plausible = (1..=6).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    if plausible {
        Ok(value.to_owned())
    } else {
        Err(ApiError::invalid(format!("not a fail2ban time: {value:?}")).with_fix(
            "Use digits with an optional unit, for example 600, 10m or 1h; the ban time may also be -1 (forever).",
        ))
    }
}

fn validate_maxretry(value: u32) -> Result<u32, ApiError> {
    if (1..=MAX_RETRY).contains(&value) {
        Ok(value)
    } else {
        Err(
            ApiError::invalid(format!("max retries {value} is outside 1 to {MAX_RETRY}"))
                .with_fix("Use a whole number of failures from 1 to 100, for example 5."),
        )
    }
}

// ---- settings file ------------------------------------------------------

fn read_settings() -> Result<Fail2banSettings, ApiError> {
    match std::fs::read_to_string(SETTINGS_FILE) {
        Ok(text) => Ok(parse_settings(&text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(Fail2banSettings::default())
        }
        Err(error) => Err(ApiError::internal(format!("read {SETTINGS_FILE}: {error}"))),
    }
}

/// The `[DEFAULT]` keys of the Ursine file. Other sections and comments are
/// ignored; a value that does not parse reads as absent.
fn parse_settings(text: &str) -> Fail2banSettings {
    let mut settings = Fail2banSettings::default();
    let mut in_defaults = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            in_defaults = line == "[DEFAULT]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_defaults) else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "bantime" => settings.bantime = Some(value.to_owned()),
            "findtime" => settings.findtime = Some(value.to_owned()),
            "maxretry" => settings.maxretry = value.parse().ok(),
            "ignoreip" => {
                settings.ignoreip = value.split_whitespace().map(str::to_owned).collect();
            }
            _ => {}
        }
    }
    settings
}

/// The file text for `settings`, rendered from typed values only (no raw
/// input is ever echoed). Absent keys are not written, so the package's own
/// value applies; an empty `ignoreip` is not written for the same reason.
fn render_settings(settings: &Fail2banSettings) -> String {
    let mut out = String::from(
        "# Managed by Ursine (Login protection). Edits here are overwritten by Ursine.\n[DEFAULT]\n",
    );
    if let Some(value) = &settings.bantime {
        let _ = writeln!(out, "bantime = {value}");
    }
    if let Some(value) = &settings.findtime {
        let _ = writeln!(out, "findtime = {value}");
    }
    if let Some(value) = settings.maxretry {
        let _ = writeln!(out, "maxretry = {value}");
    }
    if !settings.ignoreip.is_empty() {
        // `ignoreip` here replaces the package's list instead of extending
        // it, so loopback always stays first: without it fail2ban may ban
        // the machine's own address.
        let mut entries: Vec<&str> = LOOPBACK_IGNORE.to_vec();
        for entry in &settings.ignoreip {
            if !entries.contains(&entry.as_str()) {
                entries.push(entry);
            }
        }
        let _ = writeln!(out, "ignoreip = {}", entries.join(" "));
    }
    out
}

/// Loopback networks every rendered `ignoreip` list keeps.
const LOOPBACK_IGNORE: [&str; 2] = ["127.0.0.1/8", "::1"];

/// Current settings with the supplied (already validated) values replaced;
/// an omitted value keeps its saved setting.
fn merge_settings(
    current: Fail2banSettings,
    bantime: Option<String>,
    findtime: Option<String>,
    maxretry: Option<u32>,
    ignoreip: Option<Vec<String>>,
) -> Fail2banSettings {
    Fail2banSettings {
        bantime: bantime.or(current.bantime),
        findtime: findtime.or(current.findtime),
        maxretry: maxretry.or(current.maxretry),
        ignoreip: ignoreip.unwrap_or(current.ignoreip),
    }
}

/// Write order: rotate the backup slots (fail-closed), replace the file, test
/// the whole configuration, and restore the previous file when the test fails.
/// The reload runs only when the server is up.
async fn save(next: &Fail2banSettings, copies: usize) -> Result<Fail2banWritten, ApiError> {
    let client = client()?;
    let text = render_settings(next);
    let _guard = SET_LOCK.lock().await;
    let previous = match std::fs::read_to_string(SETTINGS_FILE) {
        Ok(previous) => Some(previous),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(ApiError::internal(format!("read {SETTINGS_FILE}: {error}"))),
    };
    crate::backup_configs::rotate_async(PathBuf::from(SETTINGS_FILE), copies, None).await?;
    crate::atomic::write(Path::new(SETTINGS_FILE), &text)?;
    let check = exec::run_root_program_tolerant(client, &["-t"], TIMEOUT, None).await?;
    if check.code != 0 {
        restore(previous.as_deref())?;
        return Err(ApiError::invalid(format!(
            "fail2ban rejected the settings, the previous file is back in place. Output:\n{}",
            combine(&check.stdout, &check.stderr)
        ))
        .with_fix("Change the values named in the output and save again."));
    }
    let reloaded = is_running(client).await?;
    if reloaded {
        exec::run_root_program(client, &["reload"], TIMEOUT).await?;
    }
    Ok(Fail2banWritten {
        written: SETTINGS_FILE.to_owned(),
        reloaded,
    })
}

/// Put back the file as it was before the rejected write; no previous file
/// means the rejected one is removed.
fn restore(previous: Option<&str>) -> Result<(), ApiError> {
    if let Some(text) = previous {
        return crate::atomic::write(Path::new(SETTINGS_FILE), text);
    }
    match std::fs::remove_file(SETTINGS_FILE) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ApiError::internal(format!(
            "remove rejected {SETTINGS_FILE}: {error}"
        ))),
    }
}

fn combine(stdout: &str, stderr: &str) -> String {
    [stdout.trim(), stderr.trim()]
        .into_iter()
        .filter(|stream| !stream.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS_TWO_JAILS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fail2ban/status-two-jails.txt"
    ));
    const STATUS_NO_JAILS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fail2ban/status-no-jails.txt"
    ));
    const JAIL_WITH_BANS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fail2ban/jail-with-bans.txt"
    ));
    const JAIL_NO_BANS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fail2ban/jail-no-bans.txt"
    ));
    const GOOD_SETTINGS_TEST: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/fail2ban/test-ursine-good.txt"
    ));

    #[test]
    fn jail_names_come_from_the_comma_separated_list() {
        assert_eq!(parse_jail_names(STATUS_TWO_JAILS), ["jailA", "jailB"]);
    }

    #[test]
    fn empty_jail_list_gives_no_names() {
        assert!(parse_jail_names(STATUS_NO_JAILS).is_empty());
    }

    #[test]
    fn jail_counts_files_and_banned_addresses_are_read() {
        let jail = parse_jail("jailA", JAIL_WITH_BANS).unwrap();
        assert_eq!(jail.name, "jailA");
        assert_eq!(jail.currently_failed, 0);
        assert_eq!(jail.total_failed, 0);
        assert_eq!(jail.currently_banned, 3);
        assert_eq!(jail.total_banned, 3);
        assert_eq!(jail.banned, ["192.0.2.1", "192.0.2.2", "2001:db8::7"]);
        assert_eq!(jail.files, ["/var/log/a.log"]);
    }

    #[test]
    fn jail_with_two_files_and_no_bans_has_empty_banned_list() {
        let jail = parse_jail("jailB", JAIL_NO_BANS).unwrap();
        assert!(jail.banned.is_empty());
        assert_eq!(jail.files, ["/var/log/a.log", "/var/log/b.log"]);
    }

    #[test]
    fn unexpected_jail_output_is_an_internal_error_not_zeroes() {
        assert!(parse_jail("jailA", "Sorry but the jail 'jailA' does not exist\n").is_err());
    }

    #[test]
    fn ban_addresses_must_parse_and_are_written_canonical() {
        assert_eq!(validate_ip("192.0.2.10").unwrap(), "192.0.2.10");
        assert_eq!(validate_ip("2001:db8:0::7").unwrap(), "2001:db8::7");
        for bad in ["999.1.1.1", "", "10.0.0.1/8", "a b", "-1", "192.0.2.1;rm"] {
            assert!(validate_ip(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn ignore_entries_accept_address_or_network_with_prefix_in_range() {
        assert_eq!(validate_ignore_entry("127.0.0.1/8").unwrap(), "127.0.0.1/8");
        assert_eq!(validate_ignore_entry("::1").unwrap(), "::1");
        assert_eq!(
            validate_ignore_entry("2001:db8::/32").unwrap(),
            "2001:db8::/32"
        );
        for bad in ["10.0.0.0/99", "::1/129", "x/8", "1.2.3.4/", "1.2.3.4/-1"] {
            assert!(validate_ignore_entry(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn time_strings_follow_the_allow_listed_grammar() {
        assert_eq!(validate_time("1h", true).unwrap(), "1h");
        assert_eq!(validate_time("600", true).unwrap(), "600");
        assert_eq!(validate_time("-1", true).unwrap(), "-1");
        assert!(
            validate_time("-1", false).is_err(),
            "find time has no forever value"
        );
        for bad in ["", "5x", "1000000", "1h;", " 1h", "1 h", "--1"] {
            assert!(validate_time(bad, true).is_err(), "{bad:?} must be refused");
        }
    }

    #[test]
    fn max_retries_are_one_to_one_hundred() {
        assert_eq!(validate_maxretry(1).unwrap(), 1);
        assert_eq!(validate_maxretry(100).unwrap(), 100);
        assert!(validate_maxretry(0).is_err());
        assert!(validate_maxretry(101).is_err());
    }

    #[test]
    fn rendered_file_says_ursine_owns_it_and_writes_only_set_keys() {
        let settings = Fail2banSettings {
            bantime: Some("1h".into()),
            findtime: None,
            maxretry: Some(5),
            ignoreip: vec!["127.0.0.1/8".into(), "::1".into()],
        };
        let text = render_settings(&settings);
        assert!(text.starts_with("# Managed by Ursine"));
        assert!(text.contains("[DEFAULT]\n"));
        assert!(text.contains("bantime = 1h\n"));
        assert!(text.contains("maxretry = 5\n"));
        assert!(text.contains("ignoreip = 127.0.0.1/8 ::1\n"));
        assert!(!text.contains("findtime"));
    }

    #[test]
    fn rendered_settings_parse_back_to_the_same_values() {
        let settings = Fail2banSettings {
            bantime: Some("-1".into()),
            findtime: Some("10m".into()),
            maxretry: Some(3),
            ignoreip: vec!["127.0.0.1/8".into(), "::1".into(), "203.0.113.0/24".into()],
        };
        assert_eq!(parse_settings(&render_settings(&settings)), settings);
    }

    #[test]
    fn rendered_ignore_list_always_keeps_loopback_first() {
        let settings = Fail2banSettings {
            ignoreip: vec!["192.0.2.0/24".into(), "::1".into()],
            ..Fail2banSettings::default()
        };
        assert!(render_settings(&settings).contains("ignoreip = 127.0.0.1/8 ::1 192.0.2.0/24\n"));
    }

    #[test]
    fn settings_read_from_a_file_written_by_the_test_fixture() {
        let parsed = parse_settings(
            "[DEFAULT]\nbantime = 1h\nfindtime = 10m\nmaxretry = 5\nignoreip = 127.0.0.1/8 ::1\n",
        );
        assert_eq!(parsed.bantime.as_deref(), Some("1h"));
        assert_eq!(parsed.findtime.as_deref(), Some("10m"));
        assert_eq!(parsed.maxretry, Some(5));
        assert_eq!(parsed.ignoreip, ["127.0.0.1/8", "::1"]);
        assert!(GOOD_SETTINGS_TEST.contains("configuration test is successful"));
    }

    #[test]
    fn absent_file_reads_as_no_settings() {
        assert_eq!(parse_settings(""), Fail2banSettings::default());
    }

    #[test]
    fn merge_keeps_omitted_values_and_replaces_given_ones() {
        let current = Fail2banSettings {
            bantime: Some("1h".into()),
            findtime: Some("10m".into()),
            maxretry: Some(5),
            ignoreip: vec!["::1".into()],
        };
        let merged = merge_settings(current.clone(), None, Some("20m".into()), None, None);
        assert_eq!(merged.bantime, current.bantime);
        assert_eq!(merged.findtime.as_deref(), Some("20m"));
        assert_eq!(merged.maxretry, Some(5));
        assert_eq!(merged.ignoreip, ["::1"]);
        let cleared = merge_settings(current, None, None, None, Some(Vec::new()));
        assert!(cleared.ignoreip.is_empty());
    }
}
