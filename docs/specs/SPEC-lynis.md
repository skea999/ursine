# SPEC-lynis

## Objective

Module **`lynis`** (plan decision 2026-11-29, FeralOS "complete security"
stack, ADR-012/ADR-014): show the last security conformance report of the
Lynis auditor and start a new audit. The GUI title is "Security report".
No D-Bus (invariant 3): the report is a file, the audit is the `lynis` CLI.

The quick audit writes `/var/log/lynis-report.dat` and `/var/log/lynis.log`.
The capture showed those two writes only; it did not check for other system
changes. The audit action therefore needs no confirmation, as the plan says.

## Capture (real output, not guessed)

Captured 2026-11-29 in a throwaway container from `ursine-ci:1` (Alpine
3.24.4), never on the host:

```sh
podman run --rm ursine-ci:1 sh -c 'apk add -q lynis@edge && \
  lynis audit system --quick --no-colors --cronjob; echo EXIT=$?; \
  cat /var/log/lynis-report.dat'
```

- Package: `lynis-3.1.6-r0`. On Alpine 3.24 it exists ONLY in the `@edge`
  testing repository; plain `apk add lynis` fails with `masked in: @edge`
  (see Known gap below).
- Exit code of the quick audit: `0`. Run time about 26 seconds.
- Report location: `/var/log/lynis-report.dat` (lynis default), mode `0640`,
  owner root. The log is `/var/log/lynis.log`.
- Fixture committed: `tests/fixtures/lynis-report.dat`, the captured report
  trimmed to the header keys, `warning[]` and `suggestion[]` lines. Two
  warnings and 24 suggestions, `hardening_index=65`, `lynis_tests_done=220`.
- Field grammar, as seen in the capture (the upstream source was not checked):
  `warning[]` and `suggestion[]` rows are `TEST-ID|text|details|solution|`;
  an empty field is printed as `-` or left empty (both seen in the capture).

## API surface

| Action | Command | Effect | Answer |
|---|---|---|---|
| `lynis_report` | parse `/var/log/lynis-report.dat` | read only | `{exists, lynis_version?, hardening_index?, tests_performed?, report_finished?, warnings[], suggestions[]}` |
| `lynis_audit` | `lynis audit system --quick --no-colors --cronjob` as a daemon job | mutating (rewrites the report and log), no confirmation | `{job_id}`; the output streams to the job log |

Parse rules (`src/ursine-core/src/modules/lynis.rs`):

- Lines split at the first `=`. Unknown keys are ignored.
- `hardening_index` must parse as an unsigned 8-bit number; anything else
  (for example 300) is absent, not an error.
- `warning[]` and `suggestion[]` rows: fields 1 and 2 (test ID and text) are
  required, a row missing either is skipped. Fields 3 and 4 (details and
  solution) become absent when empty or `-`.
- A missing report file is `exists: false` with every other field empty.
  A file over 4 MiB is refused with an internal error; it is never parsed
  partially.
- Each list keeps at most 1000 rows. Real reports are far below that.

Field names: the owner-facing name for the report time is
`report_finished`, the raw `report_datetime_end` text. The plan named it
`finished_millis`, but lynis writes local time with no zone, so converting it
to an epoch value would guess the zone. The raw text is shown as written.

## Capability

- Capability `Lynis`, probed on the fixed candidate paths
  `/usr/bin/lynis`, `/usr/sbin/lynis`, `/usr/local/bin/lynis`, `/bin/lynis`
  (the module runs the binary from the same list; a PATH-only hit cannot
  green the capability).
- Fix hint: `apk add lynis` (see Known gap).
- Module switch: `[modules] lynis = "auto" | "on" | "off"`.

## GUI

Sidebar entry "Security report", module card on the Overview. The screen
shows the hardening index (large number, 0 to 100), the Lynis version, the
test count and the finish time, the warnings and the suggestions (test ID,
text, detail, solution), and a "Run audit now" button. The audit runs as a
job: its terminal output appears in the shared job dialog, and the report
reloads when the job finishes.

## CLI

`ursinectl lynis lynis_report` and `ursinectl lynis lynis_audit`. Generic
key=value surface; no flags beyond the common ones. Both are listed in the
ursinectl guide and the man page.

## Security notes

- The daemon runs as root and reads the report as root. The report is read
  with a 4 MiB cap; the audit runs with a fixed argv (no shell) and a
  15-minute ceiling that only stops a hung run.
- The audit takes no user input, so no argument needs validating.
- The job output is the same bounded job log every package job uses.

## Known gap (open, owner decision needed)

Alpine 3.24 ships `lynis` only in `@edge` testing. On a stock Alpine 3.24
system, `apk add lynis` fails with `masked in: @edge`, so the fix hint
`apk add lynis` shown by the capability does not work there until the edge
testing repository is enabled. Options:

1. Keep the hint and document that the edge testing repository must be
   enabled (FeralOS side).
2. Change the hint to the exact working command, for example
   `apk add lynis@edge`, after the edge testing repository is in
   `/etc/apk/repositories`.

Until decided, the hint stays `apk add lynis` (as the plan says).

## Deferred

- Scheduling: FeralOS runs the daily cron itself (package-shipped); Ursine
  does not add a schedule.
- Full (non-quick) audits, profiles and custom tests: not in the plan.
- Lynis configuration file editing (`/etc/lynis/custom.prf`): not in the plan.
- Services management for the lynis cron: stays in the Services module.
