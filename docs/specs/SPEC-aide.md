# SPEC-aide

## Objective

Module **`aide`** (file integrity, package `aide`, FeralOS
`complete-security-config`, ADR-012/ADR-014). Show the AIDE baseline
database, run a check against it, create the first baseline and accept the
current files as a new baseline. Gate: capability `Aide` (probe the `aide`
binary; fix hint `apk add aide`). GUI title "File integrity".

Scope decisions (2026-11-29, owner): AIDE is managed here; starting,
stopping and enabling the auditing, fail2ban and tracee services stays in
the Services module, and raw files under `/var/log` stay in the Logs module.

## API surface

| Action | Exact command | Effect | Answer |
|---|---|---|---|
| `aide_status` | `aide --version` (first line) + stat of the baseline + tail of the report log | read | `{config, database, database_exists, database_modified_millis?, last_check?: {finished_millis?, outcome, added, removed, changed}, version?}` |
| `aide_check` | `aide -c /etc/aide.conf --check` as a job | read (the baseline is untouched) | `{job_id}` |
| `aide_init` | `aide -c /etc/aide.conf --init`, then the new file is swapped in | mutating | `{job_id}` |
| `aide_update` | `aide -c /etc/aide.conf --update`, then the new file is swapped in | mutating, destructive (`--yes`) | `{job_id}` |

Jobs use the shared job registry, so the GUI terminal box and
`ursinectl` streaming work as they do for packages.

### Paths

- Read from `/etc/aide.conf`: `database_in` (live baseline) and
  `database_out` (where aide writes a new baseline). Both take the
  `file:` form. Absent keys fall back to `file:/var/lib/aide/aide.db` and
  `file:/var/lib/aide/aide.db.new`.
- Accepted only when absolute, free of `..` and control characters, and
  under `/var/lib/aide/` (anything else answers `invalid`). The two paths
  must differ.
- The report log is `/var/log/aide/aide.log` (the FeralOS `report_url`
  default). Only its last 256 KiB are read.

### Exit codes (aide 0.19.5, `man aide` EXIT STATUS)

| Code | Meaning | Module reading |
|---|---|---|
| 0 | no differences | `clean` |
| 1 | new files reported (bit 1) | `changes` |
| 2 | removed files reported (bit 2) | `changes` |
| 4 | changed files reported (bit 4) | `changes` |
| 1..7 | combinations of the three bits | `changes` |
| 8..13 | not defined by aide | `error` |
| 14..25 | writing, argument, configuration, IO, database and other named errors; 25 is a signal | `error` |
| negative | the process was killed | `error` |

Job exit codes: a completed check (clean or changes) exits **0**, and the
result line is the last line of the output; the changes themselves are not
a job failure. An aide error (any `error` row) fails the job and keeps the
aide code visible. `aide_update` and `aide_init` exit 0 once the new
baseline is in place; the update changes bits (1..7) are printed in the
output, not returned as the exit code. `aide_update` replaces the baseline only when aide
exited with a code in `0..=7` (the database was written). `aide_init`
requires exit 0.

## Baseline replacement rules

- `aide_update`: the live baseline is copied into one rotated backup
  (`<database>.ursine-backup`, the `backup_configs` slot 0, one copy kept),
  then the new file is renamed over it. The rename is atomic inside
  `/var/lib/aide`.
- `aide_init` refuses with `conflict` (fix: use `aide_update`) when the
  live baseline exists. It creates no backup: there was nothing to keep.
- An aide error leaves the live baseline and the new file untouched.

## Report parsing

The newest report in the log (or the check output) carries one of two
lines: `AIDE found NO differences` (clean) or `AIDE found differences`
(changes). The counts come from the summary rows `Added entries:`,
`Removed entries:` and `Changed entries:` (the section headers have no
number and are skipped). Neither line → outcome `unknown` with zero counts.

## Fixtures

Captured from real output in a throwaway container
(`podman run --rm ursine-ci:1`, `apk add aide@edge`, aide 0.19.5) and kept in
`tests/fixtures/aide/`: `version.txt`, `init.txt`, `check-clean.txt`,
`check-changes.txt`, `update-changes.txt`, `update-files.txt`,
`report-changes.log`, `missing-database.txt` (exit 18), `bad-config.txt`
(exit 17), `exit-codes.txt`. The exit-code table above is the aide man page
(upstream documentation), checked against the captured codes.

## Capability and packaging

- Probe: `aide` in `/usr/bin`, `/usr/sbin`, `/bin` or `/sbin` (the same
  fixed directories the module uses). Fix hint: `apk add aide`.
- **Open packaging question**: on Alpine 3.24 the `aide` package is
  published only in the `edge/testing` repository, not in `main` or
  `community`. A FeralOS machine without that repository sees the
  capability as unavailable and `apk add aide` fails with "masked in
  @edge". The fix hint is kept as the exact install command; the repository
  choice belongs to the owner.

## Security notes

- Root daemon. Every path comes from validated config or fixed constants;
  argv only, no shell.
- The baseline is written only through aide's own `database_out` and a
  rename; the module never edits the baseline in place.
- The config read is capped at 64 KiB; the report read at 256 KiB.

## Deferred

- Scheduling: the FeralOS daily cron (`/etc/periodic/daily/aide-check`) stays
  as it is; no schedule editor here (Crontab module covers user crontabs).
- Comparing without the baseline (`--compare`), `--limit`, custom rule
  groups: not exposed.

## Verification log

- Unit tests: exit-code mapping, report parsing, version line, database
  path validation, the update swap (refuses on exit 18, keeps one backup on
  exit 7) — `src/ursine-core/src/modules/aide.rs`.
- Contract: `src/ursinectl/tests/common/mod.rs` samples for all four
  actions; the wrong-module and catalogue drift guards run on them.
- Not run on a host with aide installed: the job paths (`aide_check`,
  `aide_update`, `aide_init`) against the real `/var/lib/aide` are
  unverified on a running daemon. Settled by a host acceptance run with
  `aide` installed from `edge/testing`.
