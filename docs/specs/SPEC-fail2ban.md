# SPEC-fail2ban

## Objective

Module **`fail2ban`** (screen title "Login protection", user decision
2026-11-29): brute-force bans through the `fail2ban-client` command, which
is part of the FeralOS complete-security stack (FeralOS ADR-012/ADR-014,
pulled in by the FeralOS package `complete-security-config`). No D-Bus
(invariant 3). Ursine shows the server state, lists the banned addresses,
lifts and adds bans, and edits its own `[DEFAULT]` values.

Packages: `fail2ban` (the daemon and the client). The FeralOS jail set
(`fail2ban-config`) is package data and is not managed here. Starting,
stopping and enabling the service stays in the Services module, so this
module never duplicates that logic.

## Files Ursine touches

Ursine never edits a package file. It owns exactly one file:

| File | Role |
|---|---|
| `/etc/fail2ban/jail.d/50-feralos.conf` | Package-owned (FeralOS): `[DEFAULT]` nftables banaction, `bantime` 1h, `findtime` 10m, `maxretry` 5, `ignoreip 127.0.0.1/8 ::1`, `[sshd]` enabled. Read only. |
| `/etc/fail2ban/jail.d/90-ursine.conf` | Owned by Ursine. Sorts after `50-feralos.conf`, so its `[DEFAULT]` values win. Written only by the save action. |
| `/etc/fail2ban/jail.d/90-ursine.conf.ursine-backup[.N]` | Backup slots (`backup_configs` rotation). fail2ban reads `*.conf` only, so the slots are never loaded (checked, see Captured outputs). |

## API surface

| Action | Command | Effect | Answer |
|---|---|---|---|
| `fail2ban_status` | `fail2ban-client ping`, then `fail2ban-client status`, then `fail2ban-client status <jail>` per jail | read | `{running, jails: [{name, currently_failed, total_failed, currently_banned, total_banned, banned: [ip], files: [path]}]}`. Server stopped: `running: false`, no jails, not an error. |
| `fail2ban_ban {jail, ip}` | `fail2ban-client set <jail> banip <ip>` | mutating | `{jail, ip}` (canonical address) |
| `fail2ban_unban {jail, ip}` | `fail2ban-client set <jail> unbanip <ip>` | mutating | `{jail, ip}` |
| `fail2ban_settings` | read `90-ursine.conf` (absent: empty) | read | `{bantime?, findtime?, maxretry?, ignoreip: [..]}` |
| `fail2ban_set_settings {bantime?, findtime?, maxretry?, ignoreip?}` | validate, rotate backups, write `90-ursine.conf` atomically, `fail2ban-client -t`; on failure restore the previous file and answer `invalid` with the test output; `fail2ban-client reload` only when the server runs | mutating | `{written, reloaded}` |

Ban and unban both answer the canonical address: `2001:db8:0::7` is sent
and reported as `2001:db8::7`.

Ban and unban require the server to run and the jail to be one that
`fail2ban-client status` lists. An unknown jail answers `not_found`; a
stopped server answers `unavailable` with the fix "start the fail2ban
service from the Services module".

`fail2ban_set_settings` merges: a value left out keeps its saved setting.
Ursine cannot remove one scalar key once saved (the file keeps the value and
the package default is not restored). An empty `ignoreip` list writes no
`ignoreip` line, so the package list applies again.

## Validation (before any write or command)

- `ip`: parses as `std::net::IpAddr`. Networks are refused for ban and unban.
- `ignoreip` entries: `IpAddr` or `IpAddr/prefix`, prefix 0..=32 for IPv4
  and 0..=128 for IPv6. At most 64 entries.
- `bantime`: `-1` (forever) or `^[0-9]{1,6}[smhdw]?$`.
- `findtime`: `^[0-9]{1,6}[smhdw]?$` (no forever value).
- `maxretry`: 1..=100.
- `jail`: must be listed by `fail2ban-client status`.
- Arguments reach argv only, through the shared guarded runner (no shell).

Validation is needed because `fail2ban-client -t` accepts values it should
refuse (captured: `bantime = bogus`, `bantime = -1`, `maxretry = 0`,
`ignoreip = 10.0.0.0/99`, and `bantime = 1000000` all pass the test). The
test only catches syntax errors: a line without `=` and an unclosed section
header are refused.

The file is rendered from typed values only, under the header
`# Managed by Ursine (Login protection). Edits here are overwritten by Ursine.`
Only keys with a value are written.

## Save order (`fail2ban_set_settings`)

1. Read the current file (must be UTF-8; the previous text is kept in memory).
2. Take `SET_LOCK`, the one writer lock of this module.
3. Rotate the backup slots (fail-closed: a failed rotation aborts the save).
4. Replace the file atomically.
5. Run `fail2ban-client -t`. Non-zero: write the previous text back (or
   remove the new file when there was none), answer `invalid` with the
   output, and skip the reload.
6. When the server runs (`ping` succeeds), run `fail2ban-client reload`.

A rejected save still consumes one backup slot, because the rotation runs
before the test. The slot holds the previous file, which is what the
restore wrote back.

## Captured outputs

Captured in a throwaway `ursine-ci:1` container (`apk add fail2ban`,
Alpine 3.24, the package from its repository). Nothing ran on the host.
The fixtures are in `tests/fixtures/fail2ban/` and are the exact stdout
of each command (stderr lines are kept where they are the only output):

| Fixture | Command |
|---|---|
| `status-no-jails.txt` | `fail2ban-client status` with no jails |
| `status-two-jails.txt` | `fail2ban-client status` with two jails |
| `jail-with-bans.txt` | `fail2ban-client status jailA` with three bans (two IPv4, one IPv6) |
| `jail-no-bans.txt` | `fail2ban-client status jailB` with two watched files |
| `status-unknown-jail.txt` | `fail2ban-client status nosuchjail` (stderr, exit 255) |
| `ping-running.txt` | `fail2ban-client ping` (server up) |
| `ping-stopped.txt` | `fail2ban-client ping` (server stopped, stderr, exit 255) |
| `test-ursine-good.txt` | `fail2ban-client -t` with a valid `90-ursine.conf` |
| `test-ursine-bad-syntax.txt` | `fail2ban-client -t` with a line without `=` (exit 255) |

Exit codes and the ban and unban answers were captured in the same runs:
`banip` prints `1` and exits 0 (for a new address), `unbanip` prints `1`
for a banned address and `0` otherwise, both exit 0. `banip` accepts
`999.1.1.1` (the daemon validates it, not the client). `set <jail>` for an
unknown jail prints `NOK: ('<jail>',)` and exits 255. `reload` prints `OK`
and exits 0; `fail2ban-client -t` works with the server stopped. The
`status` lists are space-separated (addresses and files) and
comma-separated (jail names).

Also verified: `90-ursine.conf` overrides `50-feralos.conf` for the same
key, and a non-empty `ignoreip` in `90-ursine.conf` replaces the package
list entirely. Ursine therefore always writes `127.0.0.1/8 ::1` first in
the list it renders, so saving an ignored list can never make loopback
bannable.

## Capability

`fail2ban` is available when `fail2ban-client` exists in `/usr/bin`,
`/usr/sbin`, `/bin` or `/sbin` (the same fixed candidates the module runs
from, so a `PATH` hit cannot green the capability). Fix hint:
`apk add fail2ban`. `[modules] fail2ban` switches the module.

## GUI

"Login protection" screen: a status line (server running or stopped), one
card per jail (counters, watched files, one Unban button per banned address,
confirmed), a Ban form (jail name and address, confirmed), and a Settings
form (ban time, find time, max retries, ignored addresses; Save confirmed).
Confirmations render in the shared modal. The Save button stays disabled
while the max retries field is not a whole number.

## CLI (parity, same task)

`ursinectl fail2ban fail2ban_status`, `fail2ban_ban jail=… ip=…`,
`fail2ban_unban jail=… ip=…`, `fail2ban_settings`,
`fail2ban_set_settings [bantime=…] [findtime=…] [maxretry=…] [ignoreip=[…]]`.
None of them is destructive (`--yes` is not needed). The guide and the man
page list them.

## Security notes

- The daemon runs as root and reaches fail2ban only through argv.
- Every address is parsed before use; the settings file is rendered from
  typed values, never from raw input.
- A ban drops traffic from one address. A bad `ignoreip` can exempt
  addresses from bans (not a lockout). The file holds no secrets.
- Lockout: the save restores the previous file when the test fails, so a
  broken file never stays in place.

## Testing

- Unit tests in `src/ursine-core/src/modules/fail2ban.rs` use the captured
  fixtures: jail list and status parsing, canonical addresses, network
  prefixes, time grammar, max retries, render and parse round trip, merge
  semantics, and the refusal of unexpected output.
- The failing-first run (before the implementation) was a compile error for
  every missing function, recorded in the pull request.
- Parity samples in `src/ursinectl/tests/common/mod.rs`: every action is
  capability-gated in CI (no `fail2ban-client` in `ursine-ci`).

## Deferred (explicit)

- Managing the FeralOS jail set (`fail2ban-config`): the package owns it.
- Adding or editing jails, filters and actions: a separate decision.
- Removing one saved scalar key (returns the package value): needs a
  tri-state form; not in this module.
- Ban history and the persistent ban database: the status shows what the
  server holds now.
- Email or notification actions.
