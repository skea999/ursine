# Tasks — Ursine

**Milestone**: v0.52.0-dev — 0.51.5 Dock icon identity released (2027-01-02)
**Updated**: 2027-01-02 (0.51.5 released)
**Workflow rule (binding)**: backend first, frontend immediately, same feature. No next feature until daemon + frontend reach parity.
**UI rule (binding)**: patterns from cosmic-settings (structure), Webmin (action coverage), Cockpit (gating/status/confirmations).

## Release 0.51.5 — Ursine Dock icon identity (2027-01-02)

- [x] Set Linux Wayland `application_id` / X11 WM_CLASS to `org.feralos.Ursine` on the iced main and child windows; add `StartupWMClass=org.feralos.Ursine` to the desktop entry and assert window/desktop/icon agreement in tests.
- [x] Tag `v0.51.5` (`ef1b313`), push/tag CI green (`53227020661`/`53227023442`), release assets published, nix pin `3480b8e`.
- [ ] Retest ashell Dock icon on host after updating (user-run).

## Release 0.51.4 — responsive sidebar width refresh (2026-12-30)

- [x] Refresh main-window width from `window::size` on open/focus in addition to resize events; compact/narrow (<900 px) always selects the desktop-settings-style 64 px icon rail. Regression test covers main-window resize messages.
- [x] Tag `v0.51.4` (`052646f`), push/tag CI green (`52817617989`/`52817623451`), release assets published, nix pin `c2f1f6e`.
- [ ] Retest compact/narrow sidebar rail on host after update (user-run); request screenshot/width if still missing.

## Release 0.51.3 — complete generated GTK palette (2026-12-30)

- [x] Ursine theming generates one complete self-contained `gtk.css` for GTK3/GTK4; never imports `dank-colors.css`. Covers all libadwaita named colors (`accent_color`, success/warning/destructive bg/fg/color sets, surfaces, borders, backdrops, shades, scrollbar outline, overview/thumbnail) plus GTK3 legacy aliases.
- [x] Tag `v0.51.3` (`9ad5d3d`), push/tag CI green (`52805726552`/`52805731583`), release assets published, nix pin `2db3881`.
- [ ] Re-test complete generated theme on host after update (user runs `scripts/test-host.sh`).

## Release 0.51.2 — DMS palette colors (2026-12-30)

- [x] Upstream iced-headerbar 0.4.3 / iced-gtk-theme 0.1.2 derive missing DMS `success_color`/`warning_color`; imported palettes keep shell accent instead of default iced blue.
- [x] Ursine pin updated to `v0.4.3`; tag `v0.51.2` (`3d7406d`), push/tag CI green (`52773252571`/`52773258264`), release assets published, nix pin `c564e17`.
- [ ] Re-test theme colors on host after update (user runs `scripts/test-host.sh`).

## Release 0.51.1 — dark theme fix (2026-12-30)

- [x] Upstream iced-headerbar 0.4.2 / iced-gtk-theme 0.1.1: local CSS `@import` resolution + background-luminance dark inference.
- [x] Ursine GTK wrapper writes `:root { color-scheme }`, `success_color`, `warning_color`.
- [x] Tag `v0.51.1` (`cc6f2ce`), push/tag CI green (`52746200442`/`52746204539`), release assets published, nix pin `724b159`.
- [ ] Re-test dark theme on host after update (user runs `scripts/test-host.sh`).

## Release 0.51.0 — iced toolkit switch (2026-12-30)

- [x] Replace libcosmic with upstream iced 0.14 + `iced-headerbar` 0.4.1 + `iced-gtk-theme` 0.1.0 (ADR 0002).
- [x] Responsive wide/compact/narrow shell, embedded themed SVG nav icons, shared GTK4 theme and appearance refresh.
- [x] Child windows for confirmations, job output, package browsers/search and generations; copyable errors/job output.
- [x] License metadata (`THIRD-PARTY-NOTICES.md`, GPL text, deny/flake/release package) and docs.
- [x] v3 web frontend stack recorded as iced (owner decision 2026-12-30).
- [x] Tag `v0.51.0` (`258916e`), push/tag CI green (`52724682343`/`52724687251`), tarball + flake published, nix pin `69d7edd`.
- [ ] Host acceptance run: user runs `scripts/test-host.sh` after the tag.
- [ ] VM smoke on a display: header controls, child window lifecycle, narrow/compact/wide resize, theme refresh, copy controls.

## Release 0.49.0 — 2026-11-23

- [x] Tag `v0.49.0` (`bc7f8ce`), tag CI `45230005789` green, package + flake published, nix pin `86bc581`.
- [x] All issues #1-#18 closed (#10 in 0.48.1, the rest in 0.49.0).
- [ ] Host acceptance run: user runs `scripts/test-host.sh` after the tag.
- [ ] Wayle-host theming smoke (0.48.1 matugen cache); host is DMS.

## Open GitHub issues — fixed in 0.49.0 (2026-11-23)

- [x] #1 list_scanners handled; firewalld doc comment; list_apk_updates
  documented; users accepted by name; remaining client-ergonomics ideas
  recorded in `docs/planning/features-v1-v2.md` (v3).
- [x] #2 `mkfs.ext4 -F`
- [x] #3 `--set-default-zone` stand-alone
- [x] #4 niri actions honor `as_user`
- [x] #5 flatpak remote + regex scopes honor `as_user`
- [x] #6 OpenRC disable idempotent
- [x] #7 firewalld typed errors
- [x] #8 niri KDL v1
- [x] #9 niri `xcursor-size` / `xcursor-theme`
- [x] #10 Wayle matugen cache (0.48.1)
- [x] #11 AppArmor backups outside the parser directory
- [x] #12 `aa-cleanprof -s --no-reload`
- [x] #13 restore refuses a mount-point target
- [x] #14 one btrbk managed block
- [x] #15 dinit disable of a missing unit → NotFound
- [x] #16 easyprof `template_vars`
- [x] #17 btrbk init layout detection + subvolume probe
- [x] #18 prune preview on a missing profile

## Open GitHub issues — fixed in 0.50.0 (2026-11-29)

- [x] #38 time zone fix text names a command that exists
- [x] #39 the catalogue publishes `writes_when` for `list_apk_updates`
- [x] #40 a change on a read-only session answers `read_only`
- [x] #41 main carries a `-dev` version; the release commit drops it
- [x] #42 `list_apk_updates` answers the age of the package index
- [x] #43 `system_identity` and `list_timezones` read the host name and zones
- [x] #44 a saved Wi-Fi profile names the network it joins
- [x] #45 `wallpaper_set` sets the desktop wallpaper through wayle
- [x] #46 package searches accept several words
- [x] #47 a failed package job carries a typed reason

## Security stack modules — added in 0.50.0 (2026-11-29)

FeralOS complete-security stack (owner decision 2026-11-29), one module each,
daemon + GUI + `ursinectl`:

- [x] `tracee` runtime detection: status and detection events, read only (#57)
- [x] `auditd` Linux audit: status, rules, log search and summary reports, read only (#58)
- [x] `fail2ban` login protection: jails, ban and unban, `jail.d/90-ursine.conf` settings (#59)
- [x] `aide` file integrity: baseline status, check, create and update the baseline (#60)
- [x] `lynis` security report: hardening index, warnings, suggestions, run an audit (#61)

## Current Sprint

### Remaining plan — source `docs/planning/features-v1-v2.md`

#### v1.0 closure

- [x] Niri outputs `mode` + `position` and show `niri --version`.
- [x] Niri version detection gates validate/save.
- [x] Niri compatibility range and field-level validation errors. Range: parsed `niri --version` vs tested floor `25.05` (`version_parsed`/`version_supported`/`min_supported` in the view, GUI Compatibility warning). Field errors: miette stderr → `{message,line,column,section,field}` mapped to the proposed config; GUI renders the list, `ursinectl` exits 1 on `valid=false` (guide + man updated).
- [x] Niri animations: slowdown, window-open/close duration + curve.
- [ ] APKBUILDs in `feralos-aports`; real FeralOS activation/module smoke.
- [ ] v1.0 tag after the above.

#### v2 required detail

- [x] APK: per-package upgrade and update-available list.
- [x] APK: repository list.
- [x] APK: protected-package warning (world file, remove disabled).
- [x] APK: dependency/size preview (`apk add --simulate`).
- [x] APK: operation progress/log (job log + `job_output` polling, terminal text, Close after completion).
- [x] Flatpak: per-app update.
- [x] Flatpak: configured remotes list.
- [x] Flatpak: remote dropdown, app/runtime split, update-available list, permissions editor, size/progress, target user. Done 2026-11-04 in five CI-green commits (26707ae remote+sizes, 7a57d81 kind+Show, a5bcf23 updates, 48cd194 permissions editor, f1b020e as_user); progress stayed on the job-log path. Permissions editor REMOVED by user decision 2026-11-13 — no override code remains, the old VM-smoke item is void.
- [x] Printers: paper/duplex/color via CUPS `-o` options.
- [x] Printers: job state/size/submitted details.
- [x] Printers: live job progress. Done 2026-11-06 (3fddaf0): Printers screen auto-refreshes every 3s via a silent load (no busy flicker, errors persist until success, action reloads never dropped behind a tick).
- [x] Bluetooth: battery + connected details.
- [x] Bluetooth: pairing. Shipped 2026-11-06 with a zbus PIN agent; REMOVED 2026-11-09 (no-D-Bus invariant 3) — pairing is `bluetoothctl --agent NoInputNoOutput pair` only, `set_bluetooth_pairing_pin` deleted. VM smoke: pair a Just Works device.
- [x] Network: IP/gateway/DNS details.
- [x] Network: Ethernet connect/disconnect.
- [x] Network: DHCP/static IPv4, forget, VPN. Done 2026-11-05 in two CI-green commits (b667a79 IPv4 DHCP/static + per-connection editor + space-safe argv, 530667c forget + VPN controls via saved profiles). VM smoke: set ipv4 on a test profile, forget a test Wi-Fi profile, connect/disconnect the wireguard VPN.
- [x] Firewall: enable/disable, zone management, custom services, active rules summary. Done 2026-11-06 (72c3036): enable/disable = default-zone target toggle (decision recorded), custom service definitions (create/delete), status carries per-zone target/interfaces/rich rules + derived enabled + custom_services. Zone create/delete out of scope (not in plan lines). VM smoke: toggle filtering, create/delete a test service.
- [x] Disks: UUID, usage/free percent, SMART health when `smartctl` exists.
- [x] Disks: format/partition behind explicit enablement. Done 2026-11-06 (1ebcf8b): format_disk/partition_create/partition_delete triple-gated (disks_format config default off + typed confirm_device + --yes), unmounted-target guard, blank-disk pre-flight, GUI flows behind the flag. VM smoke: with flag on, format a scratch image-backed loop device + create/delete a partition.

#### Theming (uniform desktop, SPEC-theming) — 2026-10-27

- [x] `theming` module: detect/get/apply; source precedence (running Wayle of
  the session user wins, else DMS; inactive without a shell config);
  capability `theming` + module switch.
- [x] Toolkit writers: GTK3/4 settings.ini + CSS (shell's gtk.css never
  clobbered), GTK2 gtkrc, qt5ct/qt6ct, KDE kdeglobals + color scheme,
  Flatpak `overrides/global` mounts, COSMIC cosmic-config entries (systemic),
  session `environment.d` (portal derives from toolkit layers).
- [x] Application writers: Firefox profile `userChrome.css` + user.js prefs,
  VSCodium/VSCode `workbench.colorCustomizations` + terminal palette,
  alacritty import (DMS `dank-theme.toml` was never imported), kitty include,
  ghostty/foot/cava color sections, Electron `--gtk-version=4`.
- [x] GUI section: sidebar entry (capability-gated), palette preview, fonts
  summary, per-target status, apply with per-target report.
- [x] Live probe: real DMS config parsed and applied into a throwaway home.
- [ ] Application title bar: `ursine-titlebar` separate repo (planned,
  SPEC-theming §top bar): per-window layer-shell buttons, niri v1; Ursine
  side = native-button removal + config writer + toggle.
- [ ] Native three-button baseline (permanent): GTK `gtk-decoration-layout`
  and window-control restyle; KDE `[WM] ButtonsOnLeft` empty plus
  `ButtonsOnRight=IAX`; Qt/Electron/iced-headerbar already show the trio; niri
  native minimize inert until `ursine-titlebar` (SPEC-theming §baseline).
- [ ] Real FeralOS smoke with KDE/Qt (qt5ct/kwriteconfig5) and Wayle present.

#### Decisions

- Scanners: configuration only; no image scan (done).
- Autologin: excluded.
- Services: OpenRC + dinit (done).

### Done — init hardening, 0.18.4 (2026-10-26)

- [x] PID 1 and `/proc/1/exe` drive init detection; OpenRC+dinit hosts use dinit.
- [x] Nix activation copies daemon/PAM to root-owned paths; path validation, mktemp, canonical dinit unit, stale unit/boot-link cleanup, preserved config, idempotent enable.
- [x] `install.sh` dinit default `/lib/dinit.d`, empty/`/` destdir rejection, systemd/OpenRC restart, dinit reload, ownership/mode convergence.
- [x] CI smoke: auto-detect, stale cleanup, root-owned copies, second run, boot links, `--root /` rejection, dinit install defaults.

### Done — dinit services (2026-10-26)

- [x] Services backend supports OpenRC and dinit; backend chosen by runtime capability (dinit wins when running).
- [x] dinit list/action: `dinitctl list/start/stop/restart/enable/disable`, `boot.d` enabled detection, idempotent enable/disable.
- [x] Gate accepts `openrc` OR `dinit`; OpenRC capability no longer true from tooling alone.
- [x] GUI heading follows backend; Home/Services availability accepts either init.

### Done — settings + config modes (2026-10-21)

- [x] Separate Settings screen with gear navigation, capability refresh, and module switches (`auto` / `manual on` / `manual off`); daemon `config.get_config` and `config.set_module_switch`; TOML edits preserve unrelated content, write durably with hardened temp files, and apply live; `config.init` refuses overwrite | P0

### Done — v0.3 GUI store parity (2026-10-21)

- [x] Store UI covers every `packages_nix` daemon action: search + install, direct install, per-package upgrade/remove, upgrade all, regex upgrade/remove, generation rollback, closure diff, history wipe (preview + apply), generation prune (preview + apply), store GC, and `asUser` target user. Destructive actions confirm; timeouts match the daemon; busy/error/output states. Remaining backend actions wired: `system.status` (Home) and `config.init` (Settings). 100 tests green, clippy `-D warnings`, fmt clean | P0

### Done — snapshots (btrbk) (2026-10-22)

- [x] Backend: raw parser for `btrbk --format raw` list/stats, snapshot creation, config read/init/set, delete, restore preview/apply via `btrfs subvolume snapshot` with in-place backup (btrbk 0.32 has no restore) | P0
- [x] GUI: Snapshots panel with list, stats, create, config init + dropdowns, restore preview + in-place backup, single/bulk removal | P0
- [x] Tests: raw parser, config init/read, restore path validation, section validation; 150 total. CI run 39861294723 green; released v0.5.0 (tag CI 39871807747, auto-pin 2250abc) | P0

### Done — static analysis + security gate, v0.4.0 (2026-10-22)

- [x] Strict lints: pinned toolchain, workspace clippy all/pedantic/nursery/cargo + restrictions, `unsafe_code = forbid`, rustdoc warnings | P0
- [x] Repo/SAST/deps: typos, editorconfig, shellcheck/shfmt, taplo, actionlint, zizmor, gitleaks, cargo-deny/audit/machete/geiger, SBOM; duplicates report-only | P0
- [x] Alpine 3.24 images `ursine-ci`/`ursine-static`/`ursine-docs`; `scripts/dev.sh` + `scripts/static-check.sh` + `scripts/docs-check.sh`; CI builds `ursine-ci` once and uses GHCR; static/docs/zizmor jobs; actions/images pinned. CI run 39833951848 green (image/static/docs/test/lint/gui/package/publish) | P0
- [x] Layout: `src/tools/` shipped scripts, `src/web/` placeholder; version 0.4.0 | P1

### Done — v0.3 store parity hardening (2026-10-21)

- [x] Review closure (three cycles, every finding incl. low): socket caps + per-uid connection cap + busy reply; PAM `spawn_blocking` with 30 s timeout, bounded 8-permit semaphore and audit; auth rate limit charged before size checks; streaming command output caps (32 MiB complete search / 64 KiB normal) with process-group kill; absolute trusted `su`/`nix`; XDG-aware prune as the profile owner with exact `{current, would_delete}` binding; regex preview + apply by exact names; config read/write symlink/mode/owner/size guards; shared timeout budgets; search truncation flag; bounded client connect threads; stale search/scope fences; one-second long-action redraw | P0
- [x] Gate green: **143 tests** (GUI 31, API 26, integration 6, core 80), clippy `-D warnings`, fmt clean (`artifacts/final-gate-2/gate.log`). No open review findings | P0
- [ ] Real daemon + GUI smoke (display + root activation), then commit | P0 | agent

### Done — v0.4 users + niri baseline (0.7.0)

- [x] Users backend: `/etc/passwd` list + `useradd`/`userdel` (BusyBox fallback) + direct `/etc/shadow` password write (rewritten 2026-11-09, no D-Bus), `/etc/group` memberships, `usermod` group replacement, uid policy, self-wheel lockout guard, SHA-512 crypt hashing off the async worker | P0
- [x] Users GUI: create (admin toggle), select, password + confirmation, supplementary groups, delete confirmation with home cleanup | P0
- [x] Niri backend: KDL round-trip for layout gaps, animations, touchpad, cursor; `niri validate` gate; atomic user-scoped write + backup; fail-closed passwd lookup; validate action | P0
- [x] Niri GUI: managed-section forms, validation result, save | P0
- [x] Gate: 161 tests (GUI 35, API 26, integration 6, core 94), clippy/fmt, static all, docs | P0

### Done — sidebar + APK/Flatpak (2026-10-23)

- [x] GNOME Settings-style sidebar shell for logged-in screens; Settings module modes are dropdowns; Niri gap/cursor presets and store keep/age presets added | P0
- [x] APK backend: list/search/refresh/install/remove/upgrade with trusted `apk`, validation, capability gate | P0
- [x] Flatpak backend: list/search/install/remove/update for system/user scope, trusted `flatpak`, capability gate | P0
- [x] GUI APK/Flatpak panels with source and scope dropdowns, confirmations, search/install/remove | P0
- [x] Tests: APK parsing/validation, Flatpak parsing/scope, action tags/capability inventory; 172 total | P0

### Todo

- [x] Niri keyboard layout/repeat, border/focus-ring widths, struts, screenshot path, hotkey overlay | P0
- [x] Niri outputs (scale/transform/VRR), environment variables, startup commands | P0
- [x] Niri pointer: keyboard track-layout/numlock, touchpad/mouse acceleration, mouse natural scroll | P0
- [x] Niri keybinds with key capture, common action dropdown, args | P0
- [x] Niri hot-corner and edge-scroll gestures | P0
- [ ] v3 (deferred): implement web frontend with **iced** (stack decided 2026-12-30; browser delivery/build design TBD). See `docs/specs/SPEC-web.md` | P2 | skea999

### In Progress

- (empty)

### Done — packaging primitives (2026-10-20)

- [x] Cross-distro `install.sh`: absolute-path overrides + `DESTDIR` staging, PAM `pam_unix.so` detection with distro-specific install hints, conflict refusal + backup, automatic enable/start; **P1** | P1
- [x] Installer hardening: `ursined --version` auth gate (stub refused unless `--allow-stub`; cross-arch staging refused unless `--allow-unverified-auth`), `mktemp` temps, strict path allowlist + `.`/`..` rejection, PAM `0644` via temp + rename, `0750` config dir, staging ownership warning | P0
- [x] PAM service `packaging/pam.d/ursine` (auth + account, no session); release tarball installs it as root:root 0644 | P1
- [x] Init units: `packaging/systemd/ursined.service`, `packaging/openrc/ursined`, `packaging/dinit/{ursined,ursined.wrapper,ursined.conf}` (FeralOS wrapper/config convention, `/lib/dinit.d` example) | P1
- [x] Release tarball includes `install.sh` + `packaging/`; CI smoke-tests systemd/OpenRC/dinit staging, asserts PAM mode and `auth: pam` | P0
- [x] Staging tests for systemd/OpenRC/dinit, idempotent rerun, conflict + `--force` backup; shell syntax + shellcheck green | P1
- [x] Real PAM smoke in Alpine CI container: correct password → token, wrong password → `unauthorized`, expired account → `unauthorized`, token call works, audit contains no password material | P1
- [x] CI publish split from build: package job read-only, publish job write-only/tag/main, flake added to package needs, checksum verified, idempotent tag asset publish without overwrite | P0
- [x] CI release gate: package skipped when workspace version is already tagged; PR packaging smoke only on build-input changes; Cargo registry/target cache; tag releases auto-pin `nix/binary.nix` and publish `ursine-flake-<tag>.tar.gz` | P0
- [x] `v0.3.0` release: GitHub tag pipeline green; tarball + checksum + flake source archive published; `nix/binary.nix` auto-pinned in `bdbf6ce`; `verify-pin` green | P0
- [x] `v0.3.1` release: Settings/manual module modes; tag pipeline green; tarball + checksum + flake archive published; `nix/binary.nix` auto-pinned in `8dada79`; `verify-pin` green | P0
- [x] `README.md` documents Nix build/input usage, release pin behavior, local dev flake, and project overview | P1
- [x] Nix package chain `ursine` -> `ursined` -> `ursine-activate`: daemon owns versioned activation tools and packaging assets; detect systemd/OpenRC/dinit, install root-owned daemon/PAM copies + unit, restart/deactivate; staged tests for all inits, idempotency, dry-run, and `nix run` apps | P0
- [x] systemd unit `[Install] WantedBy=multi-user.target` restored; audit dir enforced `0750` with parent/target checks; review findings triaged | P0

### Done — v0.3 GUI store view (2026-10-20)

- [x] `store.rs`: installed profile packages + generation history via `packages_nix.list_installed` / `packages_nix.generations`; Home ↔ Store navigation; Open disabled when the Nix capability is missing; busy/empty/error states; 75 s profile timeout; expired token returns to login; 81 tests green, clippy `-D warnings`, fmt clean | P0

### Done — v0.3 GUI login + home (2026-10-20)

- [x] GUI split into `app.rs` / `client.rs` / `login.rs` / `home.rs`; thin Unix-socket client (`auth` + `call`, 5 s timeout, `spawn_blocking`); login screen (username default from `USER`, password field, friendly auth errors); capability-gated home mirroring the daemon gate, with missing-capability reasons/fixes, refresh and sign out; session token RAM-only; 80 tests green, clippy `-D warnings`, fmt clean in dev container | P0

### Done — v0.3 libcosmic spike (2026-10-19)

- [x] libcosmic pinned rev builds on musl; minimal window + real socket round-trip (`capabilities.list`, unauthenticated → expected `unauthorized`); env `URSINE_SOCKET` override; build deps added to `ci/Containerfile.dev`; CI `gui` job (build + clippy) added; daemon jobs exclude the GUI for speed | P0

### Done — v0.2 packages.nix (2026-10-19)

- [x] New-CLI-only nix module: list/add/remove/removeAll/removeRegex/upgrade/upgradeRegex/search/history/rollback/wipe-history/diff-closures + **storeGc** (root, total) + **pruneGenerations** (root exec, keep last N, dry-run with current from symlink); `su -l -s /bin/sh` as target user; strict validation; uid 1000..60000; timeouts; 78 tests green. **Verified against real nix 2.31.5** (list JSON schema, history ANSI/no-current, --regex flags, prune lock semantics) | P0

### Done — v0.1 skeleton (2026-10-19)

- [x] Cargo workspace `src/{ursine-api,ursine-core,ursined,ursine}`; template `src/` subdirs removed | P0
- [x] `ursine-api`: envelope with Bearer token, ModuleId, full Action surface, Principal/AsUser, SessionToken (redacted Debug), Capability::ALL, TriState serde, UrsineConfig | P0
- [x] `ursine-core`: config (load/render/write atomic), capability Registry + `ensure_available`, auth trait + stub + PAM (feature), TokenStore (10 min sliding TTL), RateLimiter, JSONL audit, unix socket (std peer creds, 0666), dispatch (auth → wheel check → token → modules) | P0
- [x] `ursined`: arg parsing, tracing, graceful SIGTERM/SIGINT, stub/PAM authenticator switch | P0
- [x] Tests: **55 green** (21 api unit + 6 api integration via root `tests/ursine-api/` + 28 core unit) | P0
- [x] Clippy `-D warnings` + `cargo fmt --check` green, including `--all-features` (pam) | P0
- [x] E2E smoke in container: auth → 64-char token → system.status → capabilities.list (6) → bad token rejected → audit JSONL (3 lines) → clean shutdown; binary dynamic musl (`ldd`) | P0
- [x] `flake.nix` (pkgsMusl, dynamic musl, x86_64, feature pam) + `flake.lock`; `nix flake show` evaluates green (full build runs in CI) | P0
- [x] `.github/workflows/ci.yml` ACTIVE: matrix default/pam in alpine:3.22, clippy+fmt gate, nixos/nix flake check/build, release-on-tag | P0
- [x] `ci/Containerfile.dev` dev image (Alpine 3.24 + rustup 1.99.1 + clippy/rustfmt + GUI deps); all local builds containerized (podman, `--network=host`) | P0
- [x] Dynamic musl decision: `.cargo/config.toml` `-crt-static` off (static musl cannot link libpam.so; Alpine-style) | P0

### Done — planning (2026-10-16)

- [x] Naming, architecture, intent v1-v6, capability map, 9 module specs
- [x] Harness aligned (agents hidden, models removed, workflow Pattern 8, host isolation rules) | superseded 2026-11-04: migrated to OpenCode V2 — hidden flag removed (V2 made it hide agents from listings), pack/config/commands converted, plugin ported; commit 1e3dcc2

## Backlog

- packages.nix (v0.2) → apk + flatpak (v2)
- snapshots: btrbk read-write config (subvolumes + scheduler), restore flow
- web + OIDC (v3), Incus UI (v4), ZFS+Pirateus (v5), multi-distro (v6)

## Known Issues

| Issue | Status | Workaround |
|-------|--------|------------|
| Nix flake full build never run locally (eval only) | open | first CI run validates; CI flake job is the gate |
| Shadow auth path not yet tested on a FeralOS target | open | fixture-based unit tests green in CI; log in with a real user on FeralOS before v1.0 |
| Full init activation not tested | open | `systemd-analyze verify` green, `dinitcheck` green; OpenRC start blocked by container read-only cgroups. Run on a disposable VM/real target. |
| Wayle + matugen: Theming reports a palette error while DMS works | fixed in code 2026-11-23 | root cause: the FeralOS Wayle seed has no `[styling.palette]`; Wayle caches matugen's output at `~/.cache/wayle/matugen-colors.json`, now read by `theming/wayle.rs`. Real Wayle-host smoke still pending. |
| FeralOS host has the nixos-26.05 channel but no `/etc/nix/registry.json` pin | open | flakes resolve nixpkgs-unstable; add the pin from the Ursine System scope or restore it in the FeralOS installer |
| `scripts/test-host.sh` never executed (host acceptance) | resolved | run it after the next tag: registry entry, published-flake refresh, profile upgrade/install, `sudo ursine-activate`, version/service/`ursinectl` checks |
| Duplicate crate versions in the dependency graph (90) | resolved (report) | all from the pinned libcosmic/iced graph; `cargo tree -d` stays a report in the run dir, never a committed baseline |
| Tag release publish/auto-pin/verify-pin | resolved | `v0.3.0` run `39452993223` green; release assets + flake archive published; `nix/binary.nix` pinned in `bdbf6ce`; `verify-pin` green |
| `.opencode/package.json` + lock tracked while `.opencode/.gitignore` exists | resolved | ignore lines dropped; files tracked intentionally |
| Agent fixes (hidden/quote/no-model) diverge from skea-store template | open | promote upstream when skea999 decides |

---

*Update start/end of each session.*
