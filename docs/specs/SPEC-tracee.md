# SPEC: tracee (runtime detection)

Status: built 2026-11-29. Decision: owner, 2026-11-29, integrate the FeralOS
complete-security stack (ADR-012 and ADR-014: audit, AIDE, fail2ban, Tracee,
lynis; pulled in by the FeralOS package `complete-security-config`).

Tracee is the runtime detection tool of that stack: it watches kernel events
and reports matches against detection signatures. This module shows what it
found. It changes nothing.

## Scope

Read only. Every action reads state; none starts, stops, edits or writes a
file. Service control (start, stop, enable) stays in the Services module.
Editing the Tracee arguments is deferred (see below).

## Capability

| Field | Value |
|---|---|
| Name | `tracee` (`Capability::Tracee`) |
| Probe | the file `/usr/libexec/tracee/tracee` exists (the FeralOS layout; signatures sit next to it) |
| Fix hint | `apk add tracee` (the FeralOS package repository provides it) |
| Module switch | `[modules] tracee = "auto" \| "on" \| "off"` |

## Init layout the module reads

FeralOS runs Tracee as a service. The init wrapper executes
`exec /usr/libexec/tracee/tracee --output json ${TRACEE_ARGS}`; stdout is
the log.

| Init | Config file | Log file |
|---|---|---|
| dinit | `/etc/dinit.d/config/tracee.conf` | `/var/log/dinit/tracee.log` |
| OpenRC | `/etc/conf.d/tracee` (same content) | `/var/log/tracee.log` |

If both log files exist, the one modified most recently is used. The
configuration is read from the first of the two files that assigns
`TRACEE_ARGS`; the default is `TRACEE_ARGS=""`.

## Actions

| Action | Exact CLI | Effect | Answer |
|---|---|---|---|
| `tracee_status` | `ursinectl tracee tracee_status` | read only | `{running, pid?, log?, log_modified_millis?, args}` |
| `tracee_events` | `ursinectl tracee tracee_events [limit=N] [detections_only=true\|false] [contains=TEXT]` | read only | `{events: [...], truncated}` |

`tracee_status`:

- `running`: a process whose first command-line argument is exactly
  `/usr/libexec/tracee/tracee`. A substring match is not used: an editor that
  has the path open must not count.
- `pid`: that process.
- `log`, `log_modified_millis`: the newest of the two log files above.
- `args`: the value of the last `TRACEE_ARGS=` line in the config file,
  quotes removed. The file is parsed as text. It is never sourced, so a
  `$(...)` written there stays literal and nothing runs.

`tracee_events`:

- `limit`: default 100, clamped to 1 through 1000. The newest events are
  kept, oldest first in the answer.
- `detections_only`: default `true`. A line is a detection when it carries a
  `metadata` object (Tracee writes the signature metadata there).
- `contains`: case-insensitive substring of the raw line. Printable ASCII
  and spaces only, at most 128 bytes. Empty means no filter.
- Reads the last 512 kibibytes of the log through the logs reader (its byte
  cap and complete-line rule). `truncated` is true when that window does not
  reach the start of the log.
- A missing log is an empty answer, not an error.
- A line that is not a JSON object is kept with `raw` only. It is never a
  detection.

Event fields (each optional except `event_name` and `raw`):

| Field | Source in the Tracee JSON |
|---|---|
| `timestamp_millis` | `timestamp` (epoch nanoseconds) divided by 1,000,000 |
| `event_name` | `eventName` |
| `process_name` | `processName` |
| `pid` | `processId` |
| `container` | `containerId`, else `container.name` |
| `severity` | `metadata.Properties.Severity` (Tracee's number, not mapped) |
| `description` | `metadata.Description` |
| `raw` | the whole line |

## Fixtures: where they come from

Nothing here was captured from a running Tracee. Tracee needs kernel tracing
hooks, which a container cannot use. The Alpine package index in the CI image
(`ursine-ci:1`, Alpine 3.24.4) has no `tracee` package. The test fixtures are
therefore built from the Tracee v0.24.1 source, read through the GitHub API:

- `types/trace/trace.go`: the `Event` struct (JSON keys) and `Metadata`
  (no JSON tags: keys are `Version`, `Description`, `Tags`, `Properties`).
- `pkg/events/findings/findings.go`: the detection metadata
  (`Properties.Severity`, `Category`, `signatureID`, `signatureName`).
- `pkg/ebpf/events_pipeline.go`: `timestamp` is epoch nanoseconds
  (`BootToEpochNS`).
- `signatures/golang/ptrace_code_injection.go`: a real signature's
  `Properties` (`Severity` is an integer).

The fixture shape is therefore verified against the source, not against
live output. Before a release, run Tracee on a test host and compare one
captured line with the fixture (open item).

## Security notes

- Read only. No action writes a file, runs a shell or changes a service.
- The daemon runs as root and reads `/var/log/dinit/tracee.log` and the
  config file. Both reads are bounded (log: 512 kibibytes; config: 64
  kibibytes, larger files are skipped).
- Process matching uses the exact argument-zero path, never a substring.
- `contains` is validated before any read (charset and length).

## Deferred

- Editing `TRACEE_ARGS`. The init wrapper sources that file as root shell
  code, so every write would be a code-injection surface. Revisit only with a
  structured file format and a validated, allow-listed set of options.
- Severity names. Tracee's numbers are shown as they are.
- Starting, stopping and enabling the service: the Services module owns it.
- Policy and rule authoring for Tracee.

## Screen

"Runtime detection" (GUI): service card (running state with process ID, log
file and its last write, configured arguments read only), a show-all toggle
(detections only by default), a filter box, and the newest events first.
