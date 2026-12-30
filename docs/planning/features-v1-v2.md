# Feature inventory — v1 and v2

**Status:** planning reference.
**Sources:** `docs/intent/ursine.md`, `docs/specs/`, `docs/TASKS.md`.
**Versions:** `v1`/`v2` are product milestones, not the app semver
(`0.x` releases happen during construction).

Rules applied to every feature:

- backend first, GUI in the same feature;
- capability-gated, never a broken panel;
- destructive actions confirmed;
- audited, no secrets in logs;
- absolute tools/argv, bounded output, timeout;
- tests for validation, gating, failure paths.

## v1 — complete control center foundation

### Foundation

- Unix socket daemon, JSON-lines protocol, request IDs.
- Shadow handshake (`/etc/shadow` + pwhash); no feature flag, one build.
- RAM-only session token, expiry, sliding TTL.
- Failed-login rate limiting and bounded authenticator concurrency.
- Audit JSONL: principal, module, action, target user, outcome; no passwords.
- Capability detection live, never persisted.
- Per-module tri-state config: `auto`, on, off.
- `asUser` for per-profile operations only.
- Client timeouts and bounded socket replies.

### GUI shell

- Login screen with user prefilled.
- GNOME Settings-style sidebar.
- Overview with module cards and capability status.
- Settings: capabilities refresh, module modes, config file status.
- Capability reasons and exact fix commands.
- Busy, empty and error states.
- Confirmation dialogs for destructive actions.
- Session expiry returns to login.
- Thin client: every decision in the daemon.

### packages.nix

- List installed packages in the target profile.
- Search nixpkgs.
- Install direct flake/attr and search result.
- Remove one, remove all, regex remove with preview.
- Upgrade one, upgrade all, regex upgrade with preview.
- Profile generations and history.
- Rollback to a generation.
- Closure diff between generations.
- Wipe history with dry-run preview.
- Prune generations with exact preview binding.
- Store garbage collection.
- `asUser` profile selector.
- Search result truncation indicator.

### snapshots (btrbk/btrfs)

- List snapshots.
- Stats per source subvolume.
- Create snapshot for all or one config section.
- Read btrbk config.
- Initialize default btrbk config.
- Edit managed global btrbk options.
- Restore preview.
- Restore with timestamped backup of existing target.
- Delete one snapshot.
- Delete all snapshots for selected sources.
- Capability gate: btrbk + btrfs.

### users (passwd/shadow + user CLI, no D-Bus — decision 2026-11-09)

- List human users with UID, name, full name, shell, home, groups.
- Create locked user.
- Administrator toggle (`wheel`).
- Set password with confirmation.
- Replace supplementary groups through runtime-selected tool
  (`usermod` / `addgroup`+`delgroup` / `gpasswd`).
- Delete user with home cleanup confirmation.
- UID policy: reject system and nobody-style users.
- Block removing the invoking principal’s own `wheel` membership.

### niri config editor

Already shipped baseline:

- layout gaps;
- animations off;
- touchpad tap/natural-scroll/dwt;
- cursor size/theme;
- KDL round-trip, comments/unknown nodes preserved;
- `niri validate` before write;
- atomic user-scoped write + backup;
- validate action and GUI result.

Still required for v1:

- keyboard layouts and repeat settings;
- pointer/touchpad full options;
- outputs: mode, scale, position, transform, VRR;
- layout: struts, border/focus-ring, preset widths/heights;
- animations: durations and curves where supported;
- keybinds with capture widget;
- gestures;
- environment variables add/remove;
- spawn-at-startup add/remove;
- screenshot path;
- hotkey overlay;
- schema/version check against `niri --version`;
- validation error mapped to the field where possible.

### Packaging and release

- none (auth reads `/etc/shadow` directly).
- systemd, OpenRC, dinit units.
- install.sh with `DESTDIR`, path overrides, auth gate.
- activation/deactivation tools.
- release tarball and checksum.
- Nix package and pinned release artifact.
- CI: tests, lint, analyzer, docs, GUI, package, tag publish, Nix pin.
- FeralOS real login smoke (shadow auth) before v1.0.

## v2 — full system coverage

### packages.apk

Implemented baseline:

- list installed;
- search repositories;
- refresh indexes;
- install;
- remove;
- upgrade all;
- capability `apk` and module switch.

v2 polish:

- show package descriptions/versions consistently;
- per-package upgrade;
- dependency/install size preview;
- repository list/dropdown;
- update-available list;
- operation progress/log;
- protected-package warnings.

### packages.flatpak

Implemented baseline:

- system/user list;
- search;
- install from a configured remote (remote dropdown, default `flathub`);
- remove;
- update all;
- system/user scope dropdown;
- capability `flatpak` and module switch;
- install confirmation with version/download/installed sizes
  (`get_flatpak_info` → `flatpak remote-info`);
- scope-aware remote listing (`list_flatpak_remotes system=…`);
- apps/runtimes separation (rows tagged `kind`, Show dropdown);
- update-available list (`list_flatpak_updates`, per-app Update button);
- per-app update;
- user-scope targeting: root may run user-installation actions as any
  existing account (`as_user`, non-root own-account only).

v2 polish (Flatpak): none left; other modules keep their own polish lists above and below.

### printers (CUPS)

- Capability: CUPS daemon/lpstat available.
- List printers, state, default printer.
- List queued jobs.
- Pause/resume printer.
- Cancel one/all jobs.
- Set default printer.
- Add network printer (URI/PPD or driverless IPP).
- Remove printer.
- Set common options: paper size, duplex, color mode.
- Confirmation for remove and cancel-all.
- GUI panel with printer list and job table.
- Backend: CUPS/IPP via `lpstat`, `lpadmin`, `cancel`, or CUPS D-Bus/CLI.

### scanners (SANE)

Configuration only; image acquisition is intentionally out of scope
(`docs/specs/SPEC-scanners.md`).

- Capability: `scanimage`/SANE available.
- List discovered devices.
- Read/write `/etc/sane.d/airscan.conf`.
- Add/update/remove manual airscan devices (name, address, protocol).
- Toggle airscan discovery.
- GUI panel with device list, form, discovery toggle, confirmation for remove.
- Backend: `scanimage -L` and fixed root-owned airscan config; no scan command.

### bluetooth (BlueZ)

- Capability: BlueZ D-Bus name present.
- Adapter power on/off.
- List known devices.
- Start/stop discovery.
- Pair, connect, disconnect, trust, remove.
- Pairing agent for PIN/passkey.
- Show battery/connected state where available.
- Confirm remove/forget.
- GUI: device list, scan button, dropdowns for adapter and actions.
- Secret/PIN handling ephemeral, never logged.

### network (NetworkManager)

- Capability: NetworkManager D-Bus name present.
- List devices and active connections.
- Ethernet connect/disconnect.
- Wi-Fi scan, list SSIDs, connect with password.
- Show signal, security, IP, gateway, DNS.
- DHCP and static IPv4 configuration.
- VPN connections where NetworkManager exposes them.
- Connection enable/disable, forget Wi-Fi.
- Secret agent integration; passwords never logged.
- GUI: device list, Wi-Fi dropdown, connect dialog, IP details.
- Confirmation for forget/remove connection.

### firewall (firewalld)

- Capability: firewalld D-Bus name present.
- Show default zone and zones.
- Enable/disable firewall.
- List/open/close services and ports per zone.
- Add/remove custom services.
- Reload firewalld.
- Show active rules summary.
- Confirm close/remove/reload.
- GUI: zone dropdown, service/port table, toggle.
- Backend: `org.fedoraproject.FirewallD1` D-Bus; no shell where possible.

### disks (UDisks2)

- Capability: UDisks2 D-Bus name present.
- List block devices and partitions.
- Show size, filesystem, label, UUID, mount point.
- Mount/unmount.
- SMART health where available.
- Format partition (explicit destructive confirmation, exact device typed).
- Partition create/delete only if explicitly enabled; otherwise v2 read-only.
- Show usage/free space.
- GUI: device table with detail pane, mount/unmount actions.
- No write to raw devices without confirmation; no silent format.

### Log viewer (SPEC-logs)

- [ ] `logs` module: dynamic `/var/log` discovery, tail with configurable
  line count (default 200), load-previous chunks, follow (`tail -f`
  polling), path-escape hardened; GUI sidebar section.
- [x] Search inside a log file (substring, click-to-jump).
- [x] Crontab section (SPEC-crontab): view/replace the session user's
  crontab via the portable `crontab <file>` form (busybox/cronie/vixie).

### v2 cross-cutting

- Every module opens on the CURRENT configuration if it exists on disk
  (read-only works with no display/compositor; live-only bits show an
  explicit unavailable note) — binding, see `docs/intent/ursine.md`.
- Capability checks and fixes for every backend.
- Module switches for every new module.
- `asUser` only where a per-user backend exists.
- Audit every mutation.
- Exit codes/signals normalized into actionable errors.
- GUI uses one sidebar, same header, confirmations, empty states.
- Pattern (regex) actions for apk AND flatpak (decision 2026-11-12,
  parity with nix): daemon-side matching over installed names/ids (the
  CLIs have none), dry-run preview + one job over the matched set;
  sections ordered Scope → Maintenance → Upgrade → Search →
  Remotes/Repositories → Pattern → Installed in all three managers;
  installed titles carry the count; apk detail = repository above the
  description (one `apk policy` call + apk db `T:` read), flatpak detail
  adds the remote URL, nix detail adds `repository: <original_url>`.
- Update-check UX (decision 2026-11-11): every package manager shows a
  prominent "Packages to update" count, a "Check updates manually"
  Refresh button, and a persisted "Check updates automatically" toggler
  (`[updates]` in config.toml; defaults apk/flatpak on, nix off because
  its dry-run is slow); flatpak shows the number only (no list).
- Tests: parsing, validation, capability gating, failure paths, timeout.
- Manual smoke on Alpine/FeralOS with real CUPS, SANE, BlueZ,
  NetworkManager, firewalld and UDisks2.
- Packaging: dependencies documented per module; missing backend disables panel.

### theming (uniform desktop)

User decision 2026-10-27; spec: `docs/specs/SPEC-theming.md`.

- Goal: every application looks identical regardless of toolkit (GTK3/4/2,
  Qt5/6 qtct, KDE, Flatpak, libcosmic/COSMIC, session env) **and per-app
  themes the shells do not cover** (Firefox userChrome, VSCodium color
  customizations, alacritty/kitty/ghostty/foot terminals, cava, Electron
  flags); source = Wayle or DMS shell config, running shell of the session
  user wins; inactive when neither is present. DMS/Wayle own configs are
  read-only sources.
- `theming` module (detect/get/apply) + GUI section, capability-gated,
  parity in the same task.
- Application title bar: planned as the separate app `ursine-titlebar`
  (per-window layer-shell buttons; v1 niri-only; later at most
  COSMIC/KDE/GNOME) — Ursine only configures it (native-button removal +
  its TOML from the shell snapshot). Full analysis in SPEC-theming §top bar.

### booster (initramfs) — decision 2026-11-10

User decision: booster-only (no mkinitfs/update-initramfs/dracut/mkinitcpio);
spec: `docs/specs/SPEC-booster.md`.

- [ ] `booster` module: manage `/etc/booster.yaml` (surgical edit,
  comments/markers preserved, `backup_configs` rotation before write) and
  regenerate the initramfs: **run `/etc/kernel-hooks.d` hooks first**
  (`apk fix kernel-hooks` — FeralOS' `50-booster.hook` rebuilds the booster
  image + signed UKI + fallbacks, i.e. the distro's own kernel-update
  process), fallback `booster build` (`regenerate_images` if present, else
  per-kernel build with `/boot/booster-<flavor>` naming).
- Capability `Booster` (`booster` binary, fix `apk add booster`) gates the
  module; Home shows the fix when missing.
- Parity in the same task: GUI section + `ursinectl booster
  get|set|regenerate` + docs/man.
- Regenerate shows captured hook output (terminal-style); Save and
  Regenerate are separate actions.

### apparmor — decision 2026-11-10

User decision: AppArmor support through the full CLI surface (no D-Bus);
spec: `docs/specs/SPEC-apparmor.md`.

- [ ] `apparmor` module: `aa-status` view (tolerant runner — exit 1-3 are
  data), profile mode changes (`aa-enforce`/`aa-complain`/`aa-disable` +
  enable = drop `disable/` symlink + `apparmor_parser -r`), load/check
  (`apparmor_parser -r -W` / `-d`), remove, reload all, unconfined,
  remove-unknown, profile SOURCE editor (save behind confirmation,
  syntax-checked on stdin BEFORE any write, `backup_configs` rotation,
  apply stays a separate Load), notifications button (`show_notifications`
  in `/etc/apparmor/notify.conf` + `~/.config/autostart/aa-notify.desktop`
  for the session user — active from next login), cleanprof/autodep with
  backup, read-only reports (features-abi, decode).
- Interactive-only tools excluded (aa-genprof/aa-logprof/aa-mergeprof),
  aa-exec (runs programs). aa-easyprof included 2026-11-11 (man
  verified: default output = stdout, no file written) as
  `apparmor_easyprof` + `apparmor_easyprof_list`.
- Capability `AppArmor` (`aa-status` + `apparmor_parser`, fix
  `apk add apparmor apparmor-utils`); parity same task: GUI + `ursinectl
  apparmor …` + docs/man.

### tracee — decision 2026-11-29

User decision: the FeralOS complete-security stack (ADR-012, ADR-014) is
integrated into Ursine, one module per tool. This is the runtime detection
module; spec: `docs/specs/SPEC-tracee.md`.

- Required (shipped): `tracee_status` (process, newest log, configured
  arguments, read only) and `tracee_events` (bounded log tail, detections
  only by default, filter text). Screen "Runtime detection"; parity: GUI +
  `ursinectl tracee …` + docs and man page.
- Capability `Tracee` (`/usr/libexec/tracee/tracee`, fix `apk add tracee`).
- Deferred, with reason: editing `TRACEE_ARGS` (the init wrapper sources the
  file as root shell code, so a write is an injection surface); starting and
  stopping the service (the Services module owns it); policy authoring.
- Fixtures come from the Tracee v0.24.1 source, not a live run (no package in
  the CI image, eBPF needs the host kernel). Open item: compare one captured
  line on a test host before release.

### auditd — decision 2026-11-29

User decision: integrate the FeralOS "complete security" stack, starting
with the Linux audit framework; spec: `docs/specs/SPEC-auditd.md`.

- Required (read-only): `auditd_status` (`auditctl -s` and `-l`),
  `auditd_search` (`ausearch` with key, message type, keyword time window,
  failed-only filter, bounded limit), `auditd_report` (`aureport` summary,
  failed authentications, executables). Panel "System audit" in the GUI,
  `ursinectl auditd …` in the CLI, same task.
- Deferred: rule editing and the kernel flags (`auditctl -a/-w/-D/-e/-f/-b`).
  FeralOS loads `/etc/audit/audit.rules` with `-e 2` (immutable until
  reboot) and the file belongs to `complete-security-config`; a rule change
  needs a reboot and would fight the package. Revisit with a `rules.d`
  drop-in design.
- Out of scope here: starting and stopping `auditd` (Services module) and
  raw `/var/log/audit` files (Logs module).
- Capability `Auditd` (`auditctl`, `ausearch`, `aureport` present; fix
  `apk add audit`).

### fail2ban — decision 2026-11-29

User decision: integrate the FeralOS complete-security stack (ADR-012/014),
starting with brute-force bans through `fail2ban-client`; spec:
`docs/specs/SPEC-fail2ban.md`. Screen title "Login protection".

- [x] `fail2ban` module: server state and jails (`fail2ban-client ping`,
  `status`, `status <jail>`), ban and unban (`set <jail> banip|unbanip`),
  saved `[DEFAULT]` settings in the Ursine-owned
  `/etc/fail2ban/jail.d/90-ursine.conf` (config test with restore on
  failure, reload when the server runs).
- Deferred: the FeralOS jail set (`fail2ban-config`, package-owned), jail
  and filter editing, ban history, notifications.
- Capability `Fail2ban` (`fail2ban-client`, fix `apk add fail2ban`); parity
  same task: GUI + `ursinectl fail2ban_*` + docs/man.

### aide — decision 2026-11-29

Owner decision: integrate the FeralOS complete-security stack, AIDE first.
Spec: `docs/specs/SPEC-aide.md`.

- [ ] `aide` module: status (config, baseline, last report, version), check
  as a job (`aide --check`, changes are a result not a failure), create
  baseline (`aide --init`, refused when one exists), update baseline
  (`aide --update`, destructive, needs `--yes`/confirmation, one rotated
  backup). Paths from `/etc/aide.conf` confined to `/var/lib/aide`.
- Deferred: scheduling (the FeralOS daily cron stays), `--compare`, `--limit`.
- Capability `Aide` (fix `apk add aide`, see the packaging note in the spec);
  parity same task: GUI "File integrity" screen + `ursinectl aide …` + docs/man.

### lynis (security report) — decision 2026-11-29

Owner decision (2026-11-29): integrate the FeralOS "complete security" stack
into Ursine, one module per tool. This is the Lynis module; spec:
`docs/specs/SPEC-lynis.md`.

- [x] Required: `lynis_report` (parse `/var/log/lynis-report.dat`: hardening
  index, Lynis version, test count, finish time, warnings and suggestions;
  a missing report is `exists: false`) and `lynis_audit` (`lynis audit
  system --quick --no-colors --cronjob` as a daemon job; no confirmation).
- [x] Capability `Lynis` (binary in `/usr/bin`, `/usr/sbin`, `/usr/local/bin`
  or `/bin`), fix hint `apk add lynis`, module switch `[modules] lynis`.
- [x] Parity in the same task: GUI "Security report" screen with the
  hardening index, both lists and "Run audit now" (output in the shared job
  dialog), `ursinectl lynis …`, guide and man page.
- Deferred: scheduling (FeralOS runs the daily cron itself), full audits,
  Lynis custom profile editing, cron management (stays in Services).
- Open: `apk add lynis` only resolves from the `@edge` testing repository on
  Alpine 3.24; the owner decides the fix hint (SPEC-lynis, Known gap).

### Optional v2 candidates

Not required by the intent table but compatible:

- users avatars (autologin is excluded: not feasible for this product);
- snapshot hook before package updates;
- system audit-log viewer;
- services panel for dinit/OpenRC;
- ~~Flatpak permission editor~~ — removed by user decision
  (2026-11-13): no GUI, CLI or daemon code for flatpak overrides;
- dashboard for CPU/RAM/disk.

## Client-ergonomics backlog (v3, from issue #1)

Ideas recorded 2026-11-23 when the issue was closed; each needs its own
design and a plan line before implementation:

- Ship a machine-readable schema for the `Action` enum with a release
  (requires a schema derive across `ursine-api` and a CI artifact step;
  generated files stay out of the repository).
- Mark read-only and destructive actions in that metadata so a socket
  client can gate writes without reading handlers.
- Scoped/read-only daemon credentials for non-human clients; the audit line
  gains an "on behalf of" field.
- Confirmation stays a client duty: the daemon has no interactive channel,
  so `ursinectl --yes`, the GUI dialogs and any future client own it; the
  destructive-action list and preview binding stay in the wire types.
- The FeralOS APKBUILD bump lives in `feralos-aports`, not this repository.
- Power and identity actions (reboot, shutdown, hostname, timezone, users by
  name in bulk) — a `system` module extension, no D-Bus.
- Optional implied defaults for the remaining required yes/no flags
  (flatpak `system`, nix `upgrade all`): current behaviour is deliberate —
  a forgotten flag must not install system-wide or upgrade everything.
- Unique action names across modules: the wire is already module-scoped and
  the audit line carries `module` + `action`, so this is a breaking rename
  with no current ambiguity.

## Explicitly out of v1/v2

- OIDC, web interface (iced, owner decision 2026-12-30) → v3. (`ursinectl` CLI: was v3-thin-client; user
  decision 2026-10-30 — in-process root-only host of `ursine-core`, chroot
  capable, `docs/specs/SPEC-ursinectl.md`; can land any time after the
  current milestone.)
- Incus UI → v4.
- ZFS/Pirateus → v5.
- Multi-distro abstraction/glibc → v6.
- AppImage.
- glibc release builds.

## Acceptance for v1/v2

- Every daemon action has a GUI control; no backend-only feature.
- No panel appears broken when the backend is missing.
- Every destructive action confirmed.
- No password/secret in audit, logs, argv or environment.
- Tests and analyzer gates green.
- FeralOS login (shadow auth) and package operations smoke-tested as root.
- v1.0 backend + GUI complete; packaging lives in the external `feralos-aports` repository.
