# SPEC-auditd

## Objective

Module **`auditd`** (plan decision 2026-11-29, FeralOS "complete security"
stack): read-only views of the Linux audit framework (Alpine package
`audit`, which provides `auditctl`, `ausearch` and `aureport`). The panel
is titled "System audit". Nothing here changes the audit configuration:
rule editing is deferred (see "Deferred"). Service control for `auditd`
stays in the Services module, and raw files under `/var/log` stay in the
Logs module; this module does not duplicate either.

## Actions

Every action is read-only (`Effect::ReadOnly`, no `--yes`). Each one runs
one fixed CLI through the root runner, with argv only and absolute
candidate paths (`/usr/sbin`, `/usr/bin`, `/sbin`, `/bin`).

| Action (wire tag) | Exact commands | Answer |
|---|---|---|
| `auditd_status` | `auditctl -s`, then `auditctl -l` | `{enabled, immutable, pid, backlog, backlog_limit, lost, failure, rules}` |
| `auditd_search` `{key?, message_type?, since?, failed_only?, limit?}` | `ausearch --input-logs --format text` plus `-k <key>`, `-m <type>`, `--start <since>`, `--success no` | `{events, truncated}` |
| `auditd_report` `{since?}` | `aureport --summary --input-logs`, `aureport --auth --failed --summary --input-logs`, `aureport --executable --summary --input-logs`, each with `--start <since>` when given | `{summary, failed_auth, executables}` |

Answer shapes (`ursine-api/src/auditd.rs`):

- `AuditdStatus`: `enabled` (0 disabled, 1 enabled, 2 enabled and locked
  until reboot), `immutable` (true exactly when `enabled == 2`), `pid`,
  `backlog`, `backlog_limit`, `lost`, `failure` (0 silent, 1 kernel log,
  2 panic), `rules` (one string per rule; `No rules` gives an empty list).
- `AuditdSearch`: `events` (one line per event, oldest first, newest
  `limit` kept) and `truncated` (more matched than `limit`).
- `AuditdReport`: `summary`, `failed_auth`, `executables`, each a list of
  `{name, value}`. `summary` takes only the `Number of ...: N` lines;
  the two tables take `<total> <name>` rows. An empty table (`<no events
  of interest were found>`) gives an empty list.

Input rules (validated before any command runs):

- `key`: 1 to 64 characters from `[A-Za-z0-9_-]`.
- `message_type`: one of `USER_LOGIN`, `USER_AUTH`, `USER_ACCT`,
  `USER_CMD`, `CRED_ACQ`, `EXECVE`, `SYSCALL`, `AVC`, `CONFIG_CHANGE`,
  `ANOM_ABEND`, `PATH`, `DAEMON_START` (each is a type `ausearch -m`
  accepts; checked against the real help text in the container).
- `since`: one of the `ausearch` keywords `recent`, `this-hour`, `today`,
  `yesterday`, `this-week`, `this-month`, `boot`. No free dates.
- `limit`: 1 to 1000, default 200. Out of range is refused, not clamped.
- `failed_only` maps to `--success no`.

`ausearch` exit 1 with `<no matches>` on stderr is an empty result, not an
error. Any other non-zero exit is an error that carries the tool's text.

## Capability

`Capability::Auditd` (wire `auditd`, config key `[modules] auditd`, default
`auto`). The probe requires `auditctl`, `ausearch` AND `aureport` to exist
in the fixed candidate directories (a PATH-only hit would green the
capability while every action fails). Fix hint: `apk add audit`.

## Captured output and provenance

Captured in a throwaway container from the CI image `ursine-ci:1` (Alpine
3.24) with `apk add audit` (package `audit`, 556 KiB; version reported by
`apk info -v audit`: name only, no version suffix printed by this image).
Nothing ran on the host.

| Fixture (`tests/fixtures/auditd/`) | Source |
|---|---|
| `input.log` | Hand-written raw audit records (the record format of `audit.log`: `type=… msg=audit(time:serial): …`), seven events. |
| `ausearch-all.txt` | Captured: `ausearch -if input.log --format text`. |
| `ausearch-failed.txt` | Captured: the same with `-sv no`. |
| `ausearch-key-identity.txt` | Captured: the same with `-k identity`. |
| `ausearch-type-user-login.txt` | Captured: the same with `-m USER_LOGIN`. |
| `ausearch-no-matches.txt` | Captured: stderr of `ausearch -if /dev/null` (exit 1). |
| `aureport-summary.txt` | Captured: `aureport -if input.log --summary`. |
| `aureport-auth-failed.txt` | Captured: `aureport -if input.log --auth --failed --summary`. |
| `aureport-auth-failed-none.txt` | Captured: the same `--auth --failed` report over `recent` with no matches. |
| `aureport-executable.txt` | Captured: `aureport -if input.log --executable --summary`. |
| `auditctl-status.txt`, `auditctl-status-immutable.txt` | From the upstream source (`src/auditctl-listing.c`, tag `v4.1.2`, `audit_print_reply`, the `AUDIT_GET` branch) for the non-interpreted `-s` output. NOT captured: the container has no audit kernel socket, so `auditctl` fails there with `Cannot open netlink audit socket`. |
| `auditctl-rules.txt`, `auditctl-no-rules.txt` | From the same upstream source (`print_rule`, and the `No rules` line on `NLMSG_DONE`). NOT captured, same reason. |

Trailing blanks were removed from the captured text (the editorconfig gate rejects them); the parsers ignore trailing blanks, so the content and the event order are unchanged.

The `ausearch` keyword set was checked in the container: each keyword is
accepted without a date error (`recent`, `this-hour`, `today`, `yesterday`,
`this-week`, `this-month`, `boot`); a bogus value prints `Invalid start
date`. `--success no` was checked the same way.

## GUI and CLI parity

- GUI: "System audit" screen (`src/ursine/src/auditd.rs`): status lines
  (enabled, lost events, backlog, failure mode), the loaded rules in
  monospace, a search form (key, message type, time window, failed only),
  the results in a scrollable monospace box, and the three report tables.
  Refresh reloads the status and the report.
- CLI: `ursinectl auditd auditd_status|auditd_search|auditd_report` with
  `key=value` pairs (generic surface, see `docs/guides/ursinectl.md`).

## Security notes

- Daemon runs as root; every value reaching argv passes the validators above
  first. The argv guard of the runner rejects anything else.
- Output is bounded: each command runs with the complete-output runner
  (32 MiB cap; an over-large `ausearch` result fails with "narrow the
  request" instead of truncating mid-event). Search results are then cut
  to `limit`, newest kept.
- No file under `/etc/audit` is read or written by this module.

## Deferred

- Rule editing (`auditctl -a/-w/-D`, `/etc/audit/audit.rules`). FeralOS
  loads `/etc/audit/audit.rules` with `-e 2` (immutable until reboot), and
  the file belongs to the package `complete-security-config`. A rule change
  needs a reboot and would fight the package. Revisit with a `rules.d`
  drop-in design.
- Changing the enabled, failure or backlog flags (`auditctl -e/-f/-b`).
  Same reason: the kernel flags are locked by FeralOS.
- Streaming search over very large logs. Shortcut: the search reads the
  whole result through the 32 MiB cap; upgrade to a streamed tail when
  logs routinely exceed that.
