# Changelog

## [Unreleased]

## [0.51.5] — 2027-01-02

### Fixed

- **The ashell Dock now resolves the Ursine icon again**: the iced main and
  child windows set the Linux Wayland application id (and X11 WM_CLASS) to
  `org.feralos.Ursine`, matching `org.feralos.Ursine.desktop` and its icon.
  The libcosmic-to-iced migration in 0.51.0 dropped the old explicit app id,
  so Niri reported an empty app id and the dock fell back to a generic glyph.
- `packaging/org.feralos.Ursine.desktop` now declares
  `StartupWMClass=org.feralos.Ursine`. Regression tests assert the window
  application id and desktop-entry/icon agreement.

## [0.51.4] — 2026-12-30

### Fixed

- **Responsive sidebar/icon rail now picks up the actual window width
  reliably**: the main window refreshes its size from the iced window on open
  and focus, in addition to resize events. Narrow/compact windows always select
  the 64 px icon rail with tooltips (same 900/760 px breakpoints as
  desktop-settings) instead of keeping the wide 244 px sidebar when the initial
  compositor-constrained size event is missed.

## [0.51.3] — 2026-12-30

### Fixed

- **GTK theming is now self-contained**: the theming apply writer generates one
  complete `gtk.css` from the normalized snapshot for GTK3 and GTK4 instead of
  importing `dank-colors.css`. The generated file defines every libadwaita
  named color (including `accent_color`, success/warning/destructive bg/fg/color
  sets, headerbar/sidebar/secondary sidebar/card/dialog/popover/thumbnail/
  overview surfaces, borders, backdrops and shades) plus GTK3 legacy aliases
  (`theme_*`, `insensitive_*`, `content_view_bg`, `panel_*`, `link_*`, `wm_*`).
  Shell palette files are read only for the snapshot and never rewritten, and
  apps no longer fall back to missing default tokens when a shell omits them.

## [0.51.2] — 2026-12-30

### Fixed

- **DMS/Matugen palettes now keep the shell accent**: `iced-headerbar` 0.4.3 / `iced-gtk-theme` 0.1.2 derive missing `success_color` (`primary`) and `warning_color` (`mix(error, primary, 0.5)`) when a palette omits them. Imported `dank-colors.css` palettes without those tokens now produce the custom tinted theme with the shell primary/selection color instead of falling back to stock iced Dark (default blue). Pinned `v0.4.3`.

## [0.51.1] — 2026-12-30

### Fixed

- **Dark theme now follows the GTK4 shell palette**: `iced-headerbar` 0.4.2 / `iced-gtk-theme` 0.1.1 resolve local same-directory `@import`s (DMS/Wayle wrapper palettes) and infer dark mode from the background color when `color-scheme` is absent. Ursine's GTK wrapper now writes `:root { color-scheme: dark|light; }` and the missing `success_color`/`warning_color` aliases so the six-color GTK palette resolves and dark mode survives re-apply.

## [0.51.0] — 2026-12-30

### Changed

- **Desktop GUI moved from libcosmic to upstream iced 0.14** (`iced-headerbar`
  0.4.1 + `iced-gtk-theme` 0.1.0, ADR 0002): one `iced::daemon` owns the main
  window and child windows; `iced-headerbar` draws frameless COSMIC-style
  chrome in every window; `iced-gtk-theme` owns the full GTK4 appearance
  reader, extended palette and widget styles (no local theme/parser and no
  libcosmic fork).
- **Responsive shell** matching desktop-settings ADR 0008: default `1080x720`,
  minimum `640x480`; wide `>= 900 px` (`244 px` text sidebar, `24 px` padding,
  `1040 px` centered card), compact `760..900 px` (`64 px` icon rail with
  tooltips, `16 px` padding), narrow `< 760 px` (same rail, `12 px` padding,
  stacked form rows). Navigation icons are embedded monochrome SVGs tinted
  from the shared palette.
- **Child windows for confirmations, job output, package browsers, search
  results and generations** replace the single-window modal overlay. Child
  resizes never change the main layout mode; failed confirmations keep their
  window open; job output exposes Close only after completion.
- **Errors and job output stay copyable** through explicit Copy controls;
  copy output reads the job buffer on demand.
- Theming appearance is cached and refreshed on focus and after a successful
  theme apply (header buttons follow `Gtk4Appearance.buttons`).
- **License metadata**: Ursine source remains ISC; the distributed `ursine`
  GUI binary links GPL-3.0-or-later `iced-headerbar`/`iced-gtk-theme` and
  ships `THIRD-PARTY-NOTICES.md` + `LICENSES/GPL-3.0-or-later.txt` in the
  release tarball and flake package; daemon and CLI remain ISC.
- `cargo update` refreshed the lockfile to clear new serde_json/yanked-crate
  advisories and removed the old libcosmic advisory exceptions.
- Web frontend stack recorded as **iced** (owner decision 2026-12-30;
  delivery/build design in v3, SPEC-web updated).

## [0.50.0] — 2026-11-29

### Added

- **`tracee` module** (SPEC-tracee, FeralOS complete-security stack): runtime
  detection through the FeralOS `tracee` package, read only. `tracee_status`
  shows the running process, the newest log and the configured `TRACEE_ARGS`;
  `tracee_events` returns the newest detections (or every event) from the log,
  with a filter. Capability `Tracee` (fix `apk add tracee`); GUI screen
  "Runtime detection"; `ursinectl tracee …`, guide and man page. Editing
  `TRACEE_ARGS` is deferred (the init wrapper sources it as root shell code).
- **`auditd` module** (SPEC-auditd): read-only views of the Linux audit
  framework — kernel status and loaded rules (`auditctl`), a log search with
  key, message type, keyword time window, failed-only filter and bounded
  limit (`ausearch`), and the summary, failed-authentication and executable
  tables (`aureport`). Rule editing is deferred (FeralOS locks the rules
  with `-e 2`). Capability `Auditd` (`apk add audit`); parity in the same
  task: "System audit" GUI screen and `ursinectl auditd` actions.

- **`aide` module: file integrity** (`ursine-api`, `ursine-core`, `ursine`, `ursinectl`): status of the AIDE baseline, check, create and update as jobs in the terminal box, with baseline replacement behind confirmation and one rotated backup (SPEC-aide). Capability `Aide` (fix `apk add aide`).
- **Security report** (`lynis` module, SPEC-lynis): the last Lynis report (hardening index, warnings, suggestions) on a new "Security report" screen, a "Run audit now" button that streams the quick audit into the job dialog, and the `lynis_report` and `lynis_audit` actions in `ursinectl` and the daemon.
- **Read-only credentials and client identity** (`ursine-api`, `ursine-core`,
  `ursinectl`, GUI): the `auth` handshake takes optional `read_only` and
  `client` fields, the daemon keeps both on the RAM-only session, and
  dispatch refuses every mutating action of a read-only session with
  `read_only` and a `fix` while reads and `dry_run` previews keep working.
  `ursinectl --read-only` asks for that session, the GUI authenticates as
  `ursine-gui`, and the audit log records the client as `on_behalf_of`
  (#11).
- **Read the host name, the time zone and the zone list** (`ursine-core`,
  `ursine-api`, `ursinectl`): `system_identity` answers the trimmed host name
  and the zone `/etc/localtime` names (`null` when the link is absent or
  points outside the zoneinfo tree), and `list_timezones` answers every zone
  name `set_timezone` accepts, sorted, from the same check that validates a
  zone (#43).
- **Wallpaper** (`ursine-core`, `ursine-api`, `ursinectl`, GUI): the Theming
  section sets the desktop wallpaper through `wayle wallpaper set` as the
  session user, behind a confirmation step. `wallpaper_set path=… [fit=…]
  [monitor=…]` refuses any path that does not resolve to an image file inside
  the user's home folder, and answers whether the matugen palette reads back
  (#45).
- **Package index age in the apk update check** (`ursine-core`, GUI,
  `ursinectl`): `list_apk_updates` also answers `index_refreshed_millis`, the
  time apk last fetched its package index (`null` when never fetched), and
  the GUI shows "index fetched N hours ago" beside the "Packages to update"
  count, so a person can judge whether to press "Check for updates" (#42).

### Fixed

- **A saved Wi-Fi profile names the network it joins** (`ursine-api`,
  `ursine-core`, GUI): `get_network` profiles carry `ssid` for
  `802-11-wireless` profiles, and the Saved connections list shows
  `joins <SSID>` when it differs from the profile name (#44).
- **The fix text for an invalid time zone names a command that exists on
  FeralOS**: the refusal pointed at `timedatectl list-timezones`, a systemd
  tool that FeralOS (dinit) does not ship; it now names
  `ursinectl system list_timezones`, and `set_timezone` refuses a zone file
  that does not start with the compiled zone magic `TZif` (#38).

- **Package searches accept several words**: the apk, Flatpak and Nix
  searches take 1 to 8 space-separated words (each checked on its own) and
  keep only the packages matching every word, so `visual studio` no longer
  fails with `invalid search query` (#46).
- **A change on a read-only session answers `read_only`**: the refusal used
  the `forbidden` code shared with every other refusal, so a client could
  tell "log in again without `read_only`" from "not allowed at all" only by
  reading the fix text. `ErrorCode::ReadOnly` (wire name `read_only`) now
  carries the read-only scope refusal, same exit status as before (#40).
- **A failed package job says why** (`ursine-api`, `ursine-core`, `ursinectl`,
  GUI): `job_output` answers `failure` (`not_found`, `unfree`, `network`,
  `disk_full` or `other`) when a job exits non-zero, classified from the end
  of its log by one pure function; the audit line names the reason; `install_apk`
  refuses a name the apk index does not list with `not_found` and a `fix`
  naming `search_apk`, before any job starts; the GUI shows the reason in
  plain words under the job output and `ursinectl` prints `job failed: <reason>`
  on stderr (#47)
- **The catalogue publishes the argument that turns a read into a write**:
  `ursinectl actions` listed `list_apk_updates` as `read-only`, although
  `refresh=true` runs `apk update`; each row now carries an optional
  `writes_when` list (`["refresh"]` on that row, omitted elsewhere, so the
  schema id stays `ursine.actions/1`), the human table shows the condition,
  and a test checks every named flag against the effect the request really
  has (#39).

- **The log list no longer offers files the reader refuses**: `list_logs`
  answered 50 files on a FeralOS install, among them the binary records
  `btmp`, `wtmp` and `lastlog`, and reading one answered `not a text log
  (binary content)`; the scan now sniffs at most the first 8 KiB of each
  file and leaves out any that holds a NUL byte, through the same pure
  helper (`looks_binary`) the chunk read and the search use, so list and
  reader share one rule. The 8 KiB cap covers the header of every
  `/var/log` record, UTF-16 BOMs included, and costs at most 400 KiB for a
  50-file list (ISSUES.md entry 45).

- **`list_printers` answers an empty list when no printer is configured**: a
  host whose CUPS has no destination makes `lpstat -p -d -l` print
  `lpstat: No destinations added.` and exit 1, which came back as an internal
  error with that text and made "no printer" indistinguishable from a broken
  print service; `list_printers` and `printer_jobs` now read that one notice —
  on stdout or stderr, with or without the `lpstat:` prefix and the trailing
  period — as an empty list, while every other failure keeps its typed error
  (#43).

- **Launcher entry has one main category**: `packaging/org.feralos.Ursine.desktop`
  lists `Settings` alone instead of `System;Settings;`, which named two main
  categories and made `desktop-file-validate` warn that the application might
  appear twice in the menu; the desktop file now validates without output
  (#41).

- **`upgrade_apk_package` upgrades**: the handler runs `apk upgrade
  <package>` instead of `apk add <package>`, which kept the installed
  version and re-solved the world file (an unrelated `apk add` on the
  reporter's machine dropped nine packages it did not name); a package
  that is not installed now answers `not_found` with a `fix` naming
  `install_apk` instead of being installed (#30).

### Changed

- **The workspace version marks main as a development build**: `Cargo.toml`
  now reads `0.50.0-dev`, so a daemon or CLI built from main no longer
  reports the released `0.49.0`; the release commit drops `-dev` and the
  next commit on main moves to the next `-dev` version, as documented in
  `docs/architecture/overview.md` (#41).

- **`search_nix` states what the first search costs**: the action doc and
  `docs/specs/SPEC-packages-nix.md` now say the call is synchronous, that a
  cold Nix cache makes the first search download and evaluate the flake
  (135 s measured on a slow VM, ~103 MiB of cache, 29 results) and that the
  daemon budget is 300s before the child is killed; a test fails when the
  documented number drifts from the constant the handler uses (#44).

- **`list_apk_updates` no longer writes by default**: the new optional
  `refresh` field (`false` when omitted) makes the check a cached-index
  read — no `apk update`, no network, no index rewrite — and only
  `refresh=true` refreshes first. The catalogue row is `read-only` and
  reports the `refresh=true` request as `mutating`; the GUI's "Check for
  updates" button sends `refresh=true` while the automatic check lists
  the cache (#3).

- **scanners edit `airscan.conf` in place**: `set_scanner_device`,
  `remove_scanner_device` and `set_scanner_discovery` rewrite only the line
  they own and keep every comment, the `[blacklist]` section, the other
  `[options]` keys and the section order byte-for-byte; a row and the
  `discovery` key are added only when missing, and an ambiguous file (a
  section twice, two rows for one device, two `discovery` keys) is refused
  with `conflict` and a fix instead of being rewritten (#34).

- **Flatpak pattern previews name the kinds they match**: `flatpak_remove_regex`
  and `flatpak_upgrade_regex` answer `matches` — one row per matched ref with
  `app_id`, `name`, `branch` and `kind` — next to the existing `would_change`
  ids, so a runtime selected by a short pattern and an id installed on several
  branches are told apart; both actions document that runtimes match (#36).

- **Services** (`ursine-core`): the dinit unit lookup searches every directory
  dinit loads units from — `/etc/dinit.d`, `/lib/dinit.d`, `/usr/lib/dinit.d`,
  `/usr/local/lib/dinit.d` (`DINIT_SERVICE_DIRS`) — and falls back to
  `dinitctl list` before answering `not_found`, so a unit outside the two old
  directories no longer fails `enable`/`disable` while `start`/`stop` work
  (#26).
- **ursinectl**: a failed action prints its wire error code on stderr —
  `error[<code>]: <message>` (plus `fix:`), or the `ApiError` object with
  `code`/`message`/`fix` under `--json` — so a script branches on the code
  instead of parsing text. stdout stays reserved for results.
  `ErrorCode::as_str` gives the wire name (`not_found`, `internal`, …) (#18).
- **Action defaults** (`ursine-api`): `system` on the flatpak actions and
  `all` on nix `upgrade` are optional and default to `false` (user
  installation; upgrade the named package); the catalogue reports them as
  `required: false`. `dry_run` stays required on `wipe_history` and
  `prune_generations` and the action docs say why (#9).
- **Services** (`ursine-api`, spec): `service_action` documents the three
  dinit results of `enable`/`disable` — `enable` starts a stopped unit,
  `enable` with an existing boot link is a no-op, `disable` leaves a running
  unit running (#17).

- **`diff_closures` runs the command nix accepts**: with a generation it
  passed `--to N`, a flag that belongs to `nix profile rollback`, so every
  call with a generation ended in `Internal`. The plain command runs now and
  the requested generation is selected from the printed blocks (`Version M ->
  N:`); a generation that is no step in the profile's history answers
  `Invalid` instead of an empty diff. The argv is a pure builder, so the flag
  cannot come back (#37).
- **`prune_generations` reads the profile link through one helper**: the
  second read used to answer `Invalid` when the link disappeared between the
  preview and the apply, while the first read already answered the empty
  plan. Both reads now share `profile_link_generation`, so a missing link is
  an empty preview/apply and only an unusable link stays an error (#29).

- **btrbk**: `set_btrbk_config` drops the end marker of the managed block
  together with the start marker and the blank line that followed it, so
  repeated calls no longer stack one more end marker and a blank run per
  call (#25); a call now keeps the options an earlier call wrote instead of
  deleting every managed option it does not name (#31); a managed option
  that is also set below the first `volume`/`subvolume`/`target` line answers
  a `conflict` error naming the key and line, because btrbk reads the
  section value and silently ignores the managed one — the shipped FeralOS
  layout puts `subvolume /` above its options (#32).
- **snapshots**: `init_btrbk_config` writes one `subvolume` line per
  top-level subvolume `btrfs subvolume list -a /` reports instead of a fixed
  `volume /` + `home`/`@` text, skips nested subvolumes and the snapshot
  store, and falls back to the old single name when nothing can be read;
  every named subvolume is still probed before the file is written (#28).
- **snapshots**: `restore_snapshot` names the tree the capped backup chain
  deletes as `would_delete` in the preview and in the apply answer, and
  `Action::RestoreSnapshot` documents the `backup_configs.copies` limit, so
  a restore beyond the cap no longer drops the oldest saved tree without a
  word (#35). The mount-point check compares paths with trailing slashes
  trimmed, so `target=/home/` is refused like `/home` instead of rotating
  the chain and failing with EBUSY (#24).
- **snapshots**: `create_snapshot` is gated `Gate::Always` and documented as
  destructive — `btrbk snapshot` applies the retention rules afterwards and
  deletes the snapshots they no longer keep (#38).

- **AppArmor leftovers from 0.48.0 leave `/etc/apparmor.d`**: a profile write
  or mode change moves the `*.ursine-backup` / `*.ursine-backup.<n>` files
  that release left next to the profiles into the module's backup root, path
  encoded as for new slots, so the parser stops reporting duplicate profiles.
  The migration is idempotent, touches only slot files, keeps both copies when
  a backup name is taken (`.migrated` suffix) and logs every move.
- **Theming answers `unavailable` for a provider without a palette**: with
  `theme-provider` other than `matugen` and no `[styling.palette]`, and for an
  unparsable Wayle config or a missing `[styling]` section, the answer is
  `Unavailable` with a `fix` naming the provider and what to set instead of
  `Internal`.

- **Users**: accounts created by 0.48.0–0.49.0 were left usable instead of
  locked, and `set_password` left the account rejecting the password it had
  just been given. If you created or reset accounts with those versions, lock
  them (`passwd -l <name>`) and set a fresh password; existing shadow entries
  are not migrated here. Accounts created from this release on stay locked
  until `set_password` runs, and that action stores exactly the password it
  was given.

- **`list_flatpak` no longer runs `flatpak uninstall`**: the read-only
  listing counted unused runtimes by running `flatpak uninstall --unused`
  and answering its prompt with `n`, so a flatpak that ignored standard
  input would have removed runtimes from a listing; flatpak 1.18.4 has no
  option that only reports the plan (`uninstall --help` lists no
  `--dry-run`), so the count and the `orphans` field are gone, the GUI's
  Maintenance row states no count, and `remove_flatpak_orphans` stays the
  explicit gated action that removes them (#40).

- **`validate_niri_config` writes nothing it keeps**: the check still runs
  `niri validate` on a hidden `.niri-validate.XXXXXX` beside the config — a
  relative `include` only resolves there — but it no longer creates
  `~/.config/niri` (a missing folder validates from a temporary folder), and
  the file is removed on failure and on `SIGINT`/`SIGTERM`/`SIGHUP` too, with
  hour-old leftovers from a `SIGKILL` swept by the next run. The catalogue
  comment and the action's documentation now say so instead of claiming nothing
  is written (#39).

- **nix actions name their module in the wire tag**: `list_installed`,
  `search`, `install`, `remove`, `remove_all`, `remove_regex`, `upgrade`,
  `upgrade_regex`, `generations`, `rollback`, `wipe_history`,
  `diff_closures`, `store_gc` and `prune_generations` are now
  `list_installed_nix`, `search_nix`, `install_nix`, `remove_nix`,
  `remove_all_nix`, `remove_regex_nix`, `upgrade_nix`,
  `upgrade_regex_nix`, `generations_nix`, `rollback_nix`,
  `wipe_history_nix`, `diff_closures_nix`, `store_gc_nix` and
  `prune_generations_nix`, so an audit line or a client log says which package
  manager ran. The old names still deserialize (`#[serde(alias)]`) and still
  work from `ursinectl`, so existing clients and scripts keep running; the
  catalogue, `ursinectl --help`, `ursinectl actions` and the guides print the
  new names (#8).

- **Machine power and identity actions** (`ursine-api`, `ursine-core`):
  `reboot` and `poweroff` hand the machine to the running init —
  `dinit-reboot`/`dinit-poweroff` on FeralOS, `/sbin/reboot`/`/sbin/poweroff`
  on an OpenRC box, resolved the way the services module resolves `dinitctl`
  and answered `unavailable` with an install hint when neither is present, so
  a power action never does nothing; both require `--yes`. `set_hostname`
  writes `/etc/hostname` through the backup chain and applies the name with
  `hostname`; `set_timezone` points `/etc/localtime` at
  `/usr/share/zoneinfo/<zone>` atomically and writes `/etc/timezone`. The name
  is validated as an RFC 1123 label, the zone as a regular file inside the
  zoneinfo tree (`..` refused), and both refusals carry a `fix`. Adds
  `docs/specs/SPEC-system.md`, the catalogue rows and the `ursinectl` help
  (#10).

- **The protocol specification matches the wire**: `docs/specs/SPEC-protocol.md`
  states version 7, lists what v6 (Nix repository scopes) and v7
  (`refresh_apk` removed) changed, and says a request whose `v` differs is
  refused with `invalid`; the stale PAM and `Authorization: Bearer` comments in
  `ursine-api` describe the shadow-file check and the `token` request field, and
  a unit test fails when the documented number drifts from
  `PROTOCOL_VERSION` (#42).

## [0.49.0] — 2026-11-23

### Added

- **Action catalogue** (`ursine-api`, `ursinectl`): `ursinectl actions
  --json` prints the stable `ursine.actions/1` document with every action's
  wire name, module, read-only/mutating effect, `--yes` gate and parameters
  (required or optional); `ursinectl actions` prints the same as a table.
  `Action::spec()` is an exhaustive match, so a new action cannot ship
  unclassified. `Action::is_read_only`/`is_destructive` live in
  `ursine-api`, and the CLI delegates to them instead of keeping a second
  destructive list (#1 client metadata, from PR #19).

### Fixed

- **niri writes the KDL dialect it reads**: the config editor used kdl 6
  (KDL v2) while niri 25.11 parses KDL v1, so every write produced a
  document niri rejected. The crate is pinned to kdl 4 and the document is
  formatted once per applied section. Cursor keys are `xcursor-size` and
  `xcursor-theme`, as niri expects (#8, #9).
- **Niri and Flatpak actions honor `as_user`**: the root CLI can retarget
  both; a non-root caller stays on its own account. Flatpak remote and regex
  actions now declare their installation scope (#4, #5).
- **`mkfs.ext4` gets `-F`** (e2fsprogs force flag), not `-f` (#2).
- **`--set-default-zone` is called alone**: firewalld rejects it with
  `--permanent`, and the call already updates both runtime and permanent
  configuration (#3). Predictable firewalld refusals (NAME_CONFLICT,
  BUILTIN_SERVICE, INVALID_ZONE) map to typed errors with fixes (#7).
- **Service disable is idempotent**: OpenRC "is not in the runlevel" and a
  dinit service that is not enabled answer success; a missing dinit unit
  answers `NotFound` instead of success (#6, #15).
- **`prune_generations` on a missing profile** answers an empty preview
  (and an empty apply) instead of `Invalid` (#18).
- **AppArmor profile backups leave `/etc/apparmor.d`**: they move to
  `/var/backups/ursine/apparmor` where the parser does not load them;
  `aa-cleanprof` runs `-s --no-reload` so it cannot block on stdin (#11,
  #12). `aa-easyprof` accepts `template_vars` (`--template-var
  @{NAME}=VALUE`) with up-front validation, so policy groups that declare a
  variable work (#16).
- **btrbk**: `set_btrbk_config` replaces the managed marker instead of
  stacking a new block per call (#14); `init_btrbk_config` reuses an
  existing `/btrbk/snapshots` (or `/.snapshots`), creates `/.snapshots`
  when neither exists, and probes the named subvolume — a layout that
  cannot run is refused instead of written (#17).
- **`restore_snapshot` refuses a mounted target**: a mount point cannot be
  renamed, so the preview answers a typed error with a fix before the
  backup chain rotates; apply re-checks (#13).
- **`list_scanners` is handled**, the misplaced firewalld doc comment is
  back on `ReloadFirewall`, and `list_apk_updates` documents that it runs
  `apk update` (rewrites the index) (#1).

### Changed

- **User actions accept a login name**: `delete_user`, `set_password` and
  `set_groups` take `uid` or `name` (exactly one), resolved from
  `/etc/passwd`; `remove_files` defaults to `false`. Existing uid calls are
  unchanged (#1).

## [0.48.1] — 2026-11-23

### Fixed

- **Wayle + matugen theming**: the FeralOS Wayle seed sets
  `theme-provider = "matugen"` and carries no `[styling.palette]`; Wayle
  writes the generated palette to `~/.cache/wayle/matugen-colors.json`
  (wayle-wallpaper runs `matugen --json hex …`). The parser now reads that
  cache (old/new matugen JSON shapes, `matugen-light` honoured) and keeps the
  static palette path for older configs. A missing cache and unsupported
  providers answer with actionable errors instead of a bare "no palette".

## [0.48.0] — 2026-11-20

### Changed

- **Package search opens its own window**: typing a query and pressing Search
  now shows the results in a half-page dialog (pagination and Install inside,
  Close to dismiss) for nix, apk and flatpak, while the installed list stays
  on the page. Each manager keeps its own page and results; switching tab or
  installation closes the dialog. No wire change.

## [0.47.0] — 2026-11-20

### Changed

- **Wire protocol v7**: `refresh_apk` is gone — it had no GUI control (the
  update check refreshes the indexes first) and was the only action outside
  the job path. The package-manager surface is otherwise unchanged and every
  remaining action has a GUI control.
- **Nix update check on by default**: with the parallel + `git ls-remote`
  path the check costs ~1 s, so "Check updates automatically" now defaults on
  for all three managers. An explicit `[updates] nix = false` in
  `/etc/ursine/config.toml` still wins.

## [0.46.0] — 2026-11-20

### Changed

- **Nix update check is parallel and avoids flake fetches**: the metadata
  lookups for the unique flake references now run in parallel (bounded 4),
  `flake:` aliases resolve through the registry, and a target that parses as
  `github:owner/repo[/ref]` with rev pins uses `git ls-remote` (optional
  `git`, ~0.5 s) instead of `nix flake metadata` (fetch + eval). Comparison
  rules are unchanged: a revision match wins, the narHash is the fallback,
  and an update is only reported when a comparable lock proves it. The count
  and the per-package Upgrade buttons still come from the same response.

## [0.45.0] — 2026-11-20

### Fixed

- **Password field focused on open**: the initial `text_input::focus` ran
  before the first layout, so the cursor was not in the password box. The
  window's first `Opened`/`Resized`/`Focused` event now retries it (one-shot,
  armed again on sign-out), so Ursine opens ready to type the password.

## [0.44.0] — 2026-11-20

### Fixed

- **Dialogs are neutral, not accent-green**: COSMIC paints every dialog with
  `primary.component.base`; the theming target mapped `primary` to the shell
  accent, so package dialogs rendered as a solid green block. `primary` and
  `secondary` are neutral containers again, and the accent stays in
  `accent*`. The browser dialog no longer repeats its title, and the missing
  sidebar icons (Disks, Niri, Theming, Logs) use names present in the Cosmic
  icon theme.
- **Disabled modules leave the sidebar**: an entry is hidden when its module
  is switched off in Settings or its capability is missing; the Home screen
  keeps the install hints.

## [0.43.0] — 2026-11-19

### Added

- **Launcher entry for every install channel**: `packaging/org.feralos.Ursine.desktop`
  (name, comment, `Exec=ursine`, `Icon=org.feralos.Ursine`, System/Settings
  categories) and `packaging/icons/org.feralos.Ursine.svg`. `install.sh`
  installs them under `--datadir` (`share/applications`,
  `share/icons/hicolor/scalable/apps`) for release/package installs, and the
  flake's GUI package carries the same files so a `nix profile install` shows
  Ursine in the launcher. The installer smoke asserts both files, and the CI
  tarball contract lists them.

## [0.42.0] — 2026-11-19

### Added

- **Responsive layout**: the window width drives three classes — compact
  (< 640 px: icon-only rail, stacked package/repository rows, tight padding,
  dialogs clamped to the window), medium (auto icon rail, inline rows) and
  wide (content capped at 1200 px for readability). Package lists and
  repository rows stack their actions under the text on narrow windows, and
  dialogs never exceed `min(720, width - 32)`. Breakpoint helpers are unit
  tested; no wire or config change.

## [0.41.0] — 2026-11-19

### Added

- **Collapsible sidebar with icons** (software-center rail): every screen has
  a symbolic icon, the header toggle collapses the rail to 64 px of icons
  (tooltips name each one), the header carries the FeralOS subtitle, and the
  footer shows the signed-in user plus the version. The expanded rail keeps
  the full labels and the two-line brand.

## [0.40.2] — 2026-11-19

### Fixed

- **Target-user dropdown lists desktop accounts only**: the daemon's user list
  includes service accounts (e.g. `greeter`, uid 1002, home `/var/lib/greetd`);
  the dropdown keeps uid 1000..60000 with a home under `/home` and a real
  shell, and the rule is unit-tested.

## [0.40.1] — 2026-11-19

### Changed

- **Nix scope drives the user choice**: the target user is a dropdown of
  normal login accounts (the plain input stays until the list loads), and the
  `System` scope hides it — the system registry has no target while the
  installed list stays on the signed-in account (root's profile is not
  readable by a non-root user). The installed list names its profile owner
  (`Installed (n) — <user>`), and the screen opens on the user scope.

## [0.40.0] — 2026-11-18

### Changed

- **Nix repositories follow the FeralOS model** (user decision): the section
  now has the same `System | User` scope dropdown as Flatpak and lists only
  *configured* entries — the scope's flake registry plus its `nix-channel`
  channels (a channel fills a name the registry does not define). Rows keep
  the apk shape (name, URL, Remove); `Remove` routes by source
  (`nix registry remove`, the system registry file, `nix-channel --remove`).
  Builtin registry defaults are never listed and can no longer be removed:
  there is no file to edit and no way for a user to restore one.
  Wire protocol v6 (`ListNixRepositories`/`AddNixRepository`/
  `RemoveNixRepository` carry `system`; repositories carry `source`).

## [0.39.3] — 2026-11-18

### Fixed

- **Nix repositories rendered empty in the GUI**: `list_nix_repositories` and
  the add/remove registry actions were missing from the user-scoped action
  list, so any request carrying `as_user` was rejected and the section fell
  back to the empty state (`flake:ursine` included). They are user-scoped now
  (the registry lives in the target's home) and non-root callers may only
  target their own account for registry writes. Rows keep the apk shape:
  name, URL, Remove.

### CI

- **A tag release must be publicly downloadable**: the nix smoke now fetches
  the published tarball anonymously (a draft answers 404 and fails the job)
  and the publish step forces `--draft=false` after the uploads. The 0.39.2
  tag had left the release in draft state, so the flake pinned an asset that
  anonymous users could not fetch; `scripts/test-host.sh` exposed it.

## [0.39.2] — 2026-11-18

### Changed

- **Release acceptance is the only host interaction** (user decision):
  `scripts/test-host.sh` replaces `scripts/build-gui-dev.sh` and
  `nix/dev-flake.nix`, which ran `nix run` on the host and violated the
  container-only rule. The new script runs after the tag is published and
  never reads the repository: it registers/refreshes `flake:ursine`, installs
  the published GitHub flake (or upgrades the profile element), requires the
  installed version to match the published one, runs `sudo ursine-activate`,
  then checks the live service and `ursinectl system status`.
- **Authentication is now the Webmin pattern** (user decision): the
  daemon verifies user+password directly against `/etc/shadow` in-process
  (`pwhash`, pure Rust) — no PAM, no C libraries, no cargo features.
  Locked/expired/unsupported accounts fail closed with timing
  equalization. `ursined` and `ursinectl` link **fully static**
  (CI `readelf`-verified); the GUI stays dynamic musl (`libxkbcommon`).
  `/etc/pam.d/ursine`, the `pam` feature, the dev stub and the
  `--no-pam`/`--skip-pam-check`/`--allow-stub` installer flags are gone.
- **One test job**: `scripts/test-gate.sh` (single pass: clippy lints +
  the whole workspace suite in one compilation) is run by both
  `scripts/dev.sh check` and the CI `test` job — the feature matrix and
  the separate GUI job are gone with the feature flags. `dev.sh fast`
  (scoped iteration gate) removed: every run tests everything.

### CI

- **One image, two jobs** (user decision): `ci/Containerfile` replaces the
  dev/static/docs images. `verify` runs build, tests, static analysis, docs
  and the release build in one job — push/PR discards the binary, a tag skips
  the tests and publishes it. `nix` (nixos/nix) never builds or tests: PR/main
  runs Nix lint + flake evaluation, a tag runs a fast tarball integrity smoke,
  pins `nix/binary.nix` and attaches the flake source.
- **All gates binding, maximum severity** (user decision): no report-only
  layer and no finding threshold. Additions: source clone gate (`jscpd`,
  50 tokens, threshold 0, Rust + shell); dependency duplicates are reported
  into the run directory (`cargo tree -d`), never a committed baseline, since
  every entry comes from the pinned libcosmic/iced graph. Advisories are
  zero-tolerance through `cargo deny` and `cargo audit` (same RustSec DB,
  `deny.toml` is the single source of ignores) with documented upstream-only
  exceptions.
- Dependencies: `rustix 1.1.6` (RUSTSEC-2026-0486), `async-executor 1.14.1`
  and `clipboard-win 5.4.3` (yanked), and `serde_yaml`/`serde_yaml_ng`
  replaced by `saphyr` (pure safe Rust) — the unmaintained `unsafe-libyaml`
  is gone from the graph.
- `scripts/package-release.sh` (release build + static contract + tarball) and
  `scripts/smoke-installer.sh` (installer/activation smoke) extracted from CI;
  `scripts/verify.sh` is the exact push/PR sequence.

### Docs

- Stale PAM references removed from `README.md`, `docs/PROJECT.md`,
  `ROADMAP.md`, `docs/TASKS.md`, `docs/architecture/overview.md`,
  `handoff/latest.md` and `.cargo/config.toml`; the obsolete Go-daemon /
  PAM-helper design (`docs/architecture/go-daemon-future.md`) is deleted.

## [0.39.1] — 2026-11-17

### Changed

- nix repository rows are now **exactly the apk shape** (user
  decision): identity (`flake:ursine`) as the title, the full URL as
  the single detail line, Remove on the right — the `· scope` suffix
  is gone from the row (the confirm still says "system repository"
  for global entries).

## [0.39.0] — 2026-11-16

### Fixed

- **The browser open button now actually appears** (0.38.0 bug): the
  page always renders the compact `Open list…` / `Browse generations…`
  row — the old logic only showed it while the browser was already
  open, so nothing ever changed on screen.
- **apk no longer freezes the UI on big systems**: `parse_installed`
  was O(n²) with a `format!` per candidate (millions of allocations
  per load) — it now uses set lookups with the `name-version` split
  (linear, allocation-free comparisons).

### Added

- **Confirmations and job output moved out of the page into one
  modal** (user decision): every confirm of every section/manager
  renders in a centered dialog instead of the page top, and the
  shell/job output opens in the SAME dialog slot right after
  Confirm (confirm → progress, one window). The page never stacks
  confirm blocks or the terminal panel anymore; browsers keep their
  lower priority. Close on the progress dialog still appears only
  when the job finishes (unchanged package-progress rule).
  This covers ALL modules, not just the package managers: apparmor,
  booster, crontab, disks (format/create/delete flows carry their
  inputs and type-to-confirm field into the dialog), firewall,
  network (forget + IPv4 apply), printers, scanners, services,
  snapshots, theming and users delete.
- **Pagination everywhere it matters** (user decision): installed
  lists (all three managers) and nix generations render 50 rows per
  page (`Previous / Page N of M / Next` in the browser dialog);
  `page_bounds` is the single shared rule.
- **Zero-allocation filtering with NO case folding anywhere**: row
  titles are cached raw when the list changes (`filter_keys`) and the
  filter compares them case-insensitively (`contains_ci`) — the true
  package names are never lowercased; nix generations scan entry
  boundaries without building strings off-page.
- **nix installed rows show the version** (`name version` like the
  others), parsed from the store path
  (`/nix/store/<hash>-<name>-<version>`, best-effort).

## [0.38.0] — 2026-11-16

### Added

- **Half-page browsers** (user decision): the nix Generations list and
  the Installed list of every package manager move into a centered
  half-page dialog with its own scroll (opened from a compact
  "Browse…/Open list…" row; `Application::dialog` renders it over the
  page). Acting from inside the browser closes it first, so the
  confirmation or job panel underneath stays visible.

## [0.37.0] — 2026-11-16

### Changed

- **Installed lists are unlimited** (user decision): the 300-row caps
  are gone from apk/flatpak installed and update parsing, list
  commands now keep their whole output (32 MiB bounded instead of a
  64 KiB silent truncation), and the nix profile list uses the
  complete-output runner — big systems no longer lose the tail of the
  list (or corrupt apk's name/version pairing).
- nix **Generations now render above Installed** in the canonical
  section order (Scope → … → Pattern → Generations → Installed).
- **Search results are unlimited too** (user decision): apk and
  flatpak no longer cap query results at 300 rows (nix keeps its
  documented 200 + "first N of more" notice — nixpkgs evaluation is
  slow by nature).

## [0.36.0] — 2026-11-16

### Added

- **Filter row in the installed list** of every package manager: type
  to narrow the rows (installed or search results) client-side; an
  empty result shows the shared `No matches` note.

### Changed

- Pattern **preview results render inline** under the Preview/
  Upgrade/Remove buttons in all three managers (the result used to
  appear only at the top of the page, out of view), and a blocked
  pattern click (busy, pending confirmation, empty pattern, profile
  not loaded) now answers with a copyable error instead of doing
  nothing silently. Regex matchers are covered by new unit tests.
- Alignment pass across the three package views (user decision):
  list-row buttons (Install/Upgrade/Remove) are guarded against busy
  states everywhere (apk/flatpak used raw presses), Direct install
  arms only with a non-empty input, Search arms only with a query and
  shows `Searching…` while in flight with Enter-to-search (apk/
  flatpak gained nix's submit), Upgrade-all arms against busy on
  apk/flatpak, Add forms share the same guards, every manager shows
  the `No matches` note after an empty search, and the empty-list
  note is one string everywhere (`Result / No packages installed.`),
  and query placeholders share one style (`e.g. …`).
- Repository rows share one shape in all three managers: identity as
  the title (apk gets a daemon-built `label` — `@tag` when masked,
  else `v3.24 main`; nix keeps the flake name) with the full URL in
  the detail line (nix appends `· scope`).
- apk repositories also read **`/etc/apk/repositories.d/`**
  fragments for the list, and Remove rewrites the fragment that owns
  the line.

## [0.35.0] — 2026-11-13

### Changed

- **One GUI code path for every package manager** (user decision,
  full fusion): a single `view()` in `package_ui.rs` renders apk,
  flatpak and nix — section order (`SECTIONS`: Scope → Maintenance →
  Upgrade → Search → Repositories → Pattern → Installed →
  Generations), row shapes (title / description /
  repository / notes) and every confirm block are written once;
  `StoreState`/`PackagesState` only build a `PackageVm` of data.
  Sections a manager lacks are hidden by visibility flags, an
  alignment test asserts that no manager can reorder the canonical
  list, and nix's search results/status now follow the apk pattern
  (results in the bottom list, status in the top busy line).

### Added

- flatpak **orphan count**: the Maintenance row shows
  `Remove orphans… (N)` from a read-only probe
  (`flatpak uninstall --unused` always answered `n` — the plan is
  parsed, nothing is ever removed; `orphans` in the `list_flatpak`
  response, best-effort) and disables itself at zero.
- flatpak search gets a **Preview** button like apk's: fetches the
  ref info (existing `get_flatpak_info`) and shows version/sizes/
  runtime/remote as the copyable top message — the install confirm
  stays a separate step.

### Changed

- Section naming is uniform across the managers (user decision):
  every manager now says **Repositories** (was "Remotes" /
  "Flake repositories"), **Add repository**, and repository
  confirmations/empty notes use the same word. nix's one-off header
  subtitle is removed — header, status and busy lines are now shaped
  identically everywhere.

### Removed

- **Flatpak permissions editor removed everywhere** (user decision):
  the `get_flatpak_permissions`/`set_flatpak_permissions` daemon
  actions, their CLI surface (help, samples, guide, man), the GUI
  editor (Permissions section, "Permissions…" button, override
  messages) and the core override parser are deleted — no code that
  manages flatpak sandbox overrides remains.

## [0.34.0] — 2026-11-13

### Changed

- nix **Flake repositories: every row has Remove** (apk/flatpak
  parity, user decision) — including the global/default entries.
  `remove_nix_repository` gains an optional `scope` (`user`/`default`
  = the target user's registry via `nix registry remove`, `global` =
  the system `/etc/nix/registry.json` edited directly with the
  uniform backup rotation; the atomic writer now preserves the
  original file mode so system files stay world-readable).

- Installed-package rows now share one **3-line layout** in all
  three managers (user decision): title, **description**, then the
  repository line. apk: `@tag v3.24 main · <url>` (mask tag from
  `/etc/apk/repositories`, path from the origin URL); flatpak:
  `app_id · branch · origin · <remote url>` (description from a new
  `flatpak list` column — search rows moved their description from
  `origin` to the new `description` field); nix: `attr
  original_url · <https link>` with `meta.description` fetched
  best-effort (one `nix eval` per flake reference, absent when eval
  is slow — the profile list never fails because of it).

- nix **Upgrade section no longer lists the upgradable package
  names** (user decision): the count, the auto-check toggler and the
  manual Refresh stay; the per-package Upgrade buttons still appear
  only for elements the check reported as outdated.

## [0.33.0] — 2026-11-12

### Fixed

- **nix "Check for updates" works again** on nix builds without
  `profile upgrade --dry-run` (hand-tested on nix 2.31.5, which has no
  such flag): the check now compares each profile element's pinned
  `narHash`/`rev` with the current lock returned by
  `nix flake metadata <ref> --json` (one fetch per unique flake
  reference). The old path could only ever fail with an uncopyable
  error.
- GUI **errors are selectable** everywhere (login and every module):
  copy an error straight from the window.

### Changed

- Installed-package details follow the flatpak format in **all three
  managers** (info line first, repository https link under it): apk
  rows show the full repository URL (was the `main` tail) under the
  description, nix rows show `attr · flake:nixpkgs` with an https link
  resolved from the registry (falling back to the element's locked
  url), flatpak unchanged.
- nix **registry rows** list the flake URL as the title (apk style)
  with `name · scope` under it; user/default entries keep Remove,
  built-in global entries keep the override hint.
- Pattern actions in **apk and flatpak follow the nix schema**: hint
  row, regex input row, one Actions row (`Preview matches`,
  `Upgrade matching`, `Remove matching`); the preview result lands in
  the shared "Last action" line (same wording as nix), and a
  destructive apply opens the shared top "Confirm action" block.

### Added

- Shared GUI builders for the three package managers
  (`src/ursine/src/package_ui.rs`): `status_items` (copyable error +
  last-action result), `pattern_section` (nix schema, used by nix,
  apk and flatpak) and `confirm_section` (top confirmation, used by
  nix and apk/flatpak) — one code path for the sections the managers
  share.

## [0.32.0] — 2026-11-12

### Added

- Regex **Pattern actions for apk and flatpak** (parity with nix, user
  decision): `apk_remove_regex` / `apk_upgrade_regex` /
  `flatpak_remove_regex` / `flatpak_upgrade_regex` — the daemon matches
  installed names/ids itself (neither CLI has regex), dry-run previews
  the `would_change` set, the apply runs ONE job over the matched set
  behind a confirmation (`--yes` in the CLI).

### Changed

- Package-manager UI parity (user decision): section order is now
  Scope → Maintenance → Upgrade → Search → Remotes/Repositories →
  Pattern → Installed everywhere (sections a manager lacks are skipped);
  installed titles carry the package count; apk installed rows show
  `from <repository>` ABOVE the real description (origin from one
  `apk policy` call, description from the apk db); flatpak rows add the
  remote URL; nix details add `repository: <original_url>`; the login
  screen focuses the password field on entry, after sign-out and after
  a failed attempt.

## [0.31.0] — 2026-11-12

### Fixed

- `nix list_nix_updates` on nix builds whose `profile upgrade` has no
  `--dry-run` flag (VM smoke): the raw "command failed" is now an
  `Unavailable` with the fix "upgrade nix — the update check needs the
  dry-run flag".
- **apk "Check for updates" actually runs now** (real e2e test found it):
  `apk version -l '<'` was rejected by the strict argv guard (`<` is
  outside the atom charset) — the check failed with "invalid command
  argument" every time. The fixed argument now rides the quoted-value
  guard, and the check also refreshes the indexes first (`apk update` +
  `apk version -l '<'`) so stale indexes cannot report nothing. The old
  maintenance "Refresh indexes" row is gone (one control doing the job).
- `nix list_nix_updates` classification knows BOTH nix spellings —
  2.31.5 (reference VM, verified by hand) prints "unrecognised flag".
- apk rows no longer print "no description" (empty instead).
- Package list text (nix, apk, flatpak: names, versions, descriptions,
  details, registry rows) is now mouse-selectable.
- nix flake registry: rows printed WITHOUT a scope column (older nix)
  were silently dropped — the GUI then only showed "Only the default
  nixpkgs registry entry" while listing nothing. Those rows parse as
  `default`, are shown and removable; an explicit `global` row (nix's
  built-in) shows an override hint instead of a dead Remove button.

## [0.30.0] — 2026-11-12

### Added

- Update-check UX across the package managers (user decision
  2026-11-11): a prominent **"Packages to update"** number in nix, apk
  and flatpak; a **Refresh ("Check for updates")** button for the manual
  check; and a persisted per-manager **"Check updates automatically"**
  toggler (`[updates]` in `/etc/ursine/config.toml`, default apk/flatpak
  on, nix off — written through the new `config.set_update_auto`, surgical
  TOML edit with rotation). Flatpak now shows the count only (its
  per-package update list is gone); apk shows the number only too —
  its per-package Upgrade buttons stay in the Installed list.
- Flatpak list: the "Show Apps/Runtimes" filter row is gone — apps AND
  runtimes now share one list, and runtimes are listed as **protected**
  (apk-style: no action buttons). Nix has no app/runtime split in its
  profile, so nothing to change there.
- Installed lists (nix, apk, flatpak): the per-package **Upgrade button
  appears only when the update check says that package is outdated** —
  current (or never checked) packages show no Upgrade button; Remove and
  the flatpak Permissions button are unaffected.
- `nix list_nix_updates`: on-demand upgrade check via
  `nix profile upgrade --all --dry-run` (300 s budget; parses the
  `upgrading '<name>'` lines into `{count, packages}`; unlocked flake
  refs only, never touches the profile).

## [0.29.0] — 2026-11-11

### Added

- `apparmor_easyprof` + `apparmor_easyprof_list` (SPEC-apparmor): generate
  an AppArmor profile from templates/policy groups through `aa-easyprof`
  and show it (man + upstream source verified: default output is stdout —
  `--output-directory` is never passed, no profile file is written); list
  templates/policy groups on demand. Persisting the generated profile stays in the deferred
  profile-creation scope.

## [0.28.0] — 2026-11-10

### Added

- `fail2ban` module (SPEC-fail2ban, user decision 2026-11-29): the
  "Login protection" screen. Shows the fail2ban server state and each jail
  with its banned addresses; bans and unbans an address (confirmed) and
  lifts a ban; edits the ban time, find time, max retries and ignored
  addresses in the Ursine-owned `90-ursine.conf`, config-tested before the
  server reloads (a rejected file is restored). Capability `fail2ban`
  (`apk add fail2ban`); parity shipped in the same task: GUI screen +
  `ursinectl fail2ban_*` + guide + man.
- `apparmor` module (SPEC-apparmor, user decision 2026-11-10): AppArmor
  through its full CLI surface — `aa-status` view via a tolerant runner
  (exit 1-3 are data), profile modes (`aa-enforce`/`aa-complain`/
  `aa-disable` + enable = drop the `disable/` symlink and reload),
  load/check/remove/reload through `apparmor_parser`, `aa-unconfined`,
  `aa-remove-unknown`, `aa-cleanprof`/`aa-autodep` with a whole-dir
  `backup_configs` rotation first, read-only `aa-features-abi`/`aa-decode`
  reports. Profile SOURCE editor: save behind confirmation, the new
  content is syntax-checked on stdin BEFORE any write, the file rotates
  first, applying stays a separate Load. Notifications button:
  `show_notifications="yes"` in `/etc/apparmor/notify.conf` + `aa-notify`
  autostart entry for the session user (active from the next login).
  Interactive tools excluded (aa-genprof/aa-logprof/aa-mergeprof,
  aa-exec); aa-easyprof deferred (it is a policy generator — pending
  verification). Capability `AppArmor`
  (`apk add apparmor apparmor-utils`); parity shipped in the same task:
  GUI section (status card, file table, mode action bar, editor,
  confirms, output box) + `ursinectl apparmor …` (15 actions, `--yes`
  for disable/remove_unknown/cleanprof) + guide + man.
- `booster` module (SPEC-booster, user decision 2026-11-10): manage
  `/etc/booster.yaml` (surgical edit of the known keys — comments,
  unknown keys and the installer marker stay byte-identical; uniform
  `backup_configs` rotation before the atomic write; whole-result YAML
  validation) and regenerate the initramfs with one button. The
  regenerate chain runs the distribution's own kernel-update process
  first — `apk fix kernel-hooks` executes every hook in
  `/etc/kernel-hooks.d` (FeralOS' `50-booster.hook` rebuilds the booster
  image + signed UKI + fallbacks) — then `regenerate_images` if present,
  else a direct `booster build` per installed kernel with derived
  `/boot/booster-<flavor>` naming (never a guessed path). Capability
  `Booster` (`apk add booster`) gates the module; parity shipped in the
  same task: GUI section with typed key rows, Save/Regenerate
  confirmations and the hook output box, plus `ursinectl booster
  config_get|config_set|regenerate` with guide + man updates.

## [0.27.0] — 2026-11-09

### Changed

- CLI minimization (user decision, after an inventory): never two tools
  for one job, prefer the basic tools, prefer a CLI over editing a file
  whenever a CLI exists (file edits remain for things with no CLI —
  themes — and are minimized).
  - **flatpak overrides** now go through `flatpak override`:
    `--show` → diff → one invocation with only the changed flags;
    foreign keys/groups survive as before; the override file rotates
    through `backup_configs` slots first; keyfile render/parser removed.
  - **passwords** now go through `chpasswd -e` (hash computed in-process,
    works on shadow and BusyBox, the tool takes the lock files itself);
    the direct `/etc/shadow` writer and its lock are deleted.
  - **disks**: mount/unmount use plain `mount`/`umount` (udisks2 dropped
    from the module and from the capability), listing reads kernel
    sysfs + `/proc/mounts` + `blkid` + `df -P` (lsblk dropped); `UUID=`
    mounts resolve through the blkid reverse map so an unresolvable spec
    is never guessed (mkfs-on-mounted guard stays sound). Capability
    `udisks2` renamed to **`parted`** (`apk add parted`).

### Changed

- **No D-Bus, ever** (invariant 3, Webmin pattern): Ursine no longer
  links `zbus` or runs `gsettings`/session-bus tools. Users module
  rewritten — list from `/etc/passwd` + `/etc/group`, create/delete
  through `useradd`/`userdel` (BusyBox `adduser`/`deluser` fallback),
  passwords written directly into `/etc/shadow` (atomic, owner/group/
  mode preserved); capability `accountsservice` renamed to `shadow`
  (probes the user CLI). Bluetooth loses its custom pairing agent:
  `set_bluetooth_pairing_pin` and `BluetoothView.pairing_pin_set` are
  removed — pairing is `bluetoothctl --agent NoInputNoOutput pair`
  (bluetoothctl owns its agent). Theming stops writing dconf through
  `gsettings`: the eog target and the live `button-layout` mirror are
  removed (`settings.ini` remains the source of truth). Protocol
  bumped to **v5** (breaking removals above).
- Capabilities name the exact CLI their module runs: Disks now also
  requires `parted` (`apk add util-linux udisks2 parted`), BlueZ and
  NetworkManager probe the binary only (no D-Bus socket probes). The
  Home screen prints each unavailable feature's fix command (e.g.
  `apk add parted` on activated features).

### Added

- `[backup_configs] copies = N` in `/etc/ursine/config.toml` (default 3,
  clamped 1..=10): ONE uniform backup rotation now covers every
  configuration file Ursine writes — `<file>.ursine-backup[.N]` slots,
  rotated before the live file is replaced, rotation failure aborts the
  write. Direct writes covered: config.toml, niri, APK repositories,
  Flatpak overrides, every theming target (incl. COSMIC entries and the
  dconf database before `gsettings`), airscan.conf, btrbk.conf (replaces
  `.conf.bak`), snapshot restores (replaces timestamped names; legacy
  ones pruned to the cap).
- CLI-changed files are rotated before the CLI runs: crontab (previous
  content archived under `/var/backups/ursine/`, fail-closed), nix
  flake registry JSON, Flatpak installation `repo/config`, `/etc/apk/world`,
  `/etc/firewalld`, `/etc/NetworkManager/system-connections`,
  `/etc/cups/printers.conf`, and the account files (passwd, shadow,
  group, gshadow).

### Changed

- File backups now rotate with a hard cap of THREE copies per target:
  `run_as_user_write` (niri config) and `run_as_user_atomic_write`
  (apk repositories, Flatpak overrides) keep
  `<name>.ursine-backup[.1|.2]`, and snapshot restores prune older
  `<name>.ursine-backup-<ts>` copies after a successful restore
  (previously unbounded — one new file per restore, never deleted).

### Added

- APK repositories are now editable from the Package manager: new
  `add_apk_repository` (upsert; optional `tag` writes an
  `apk-repositories(5)` `@tag url` line that apk treats as MASKED
  unless a world entry pins `pkg@tag` — the `@edge` pattern) and
  `remove_apk_repository` (destructive). `list_apk_repositories`
  returns structured `{url, tag}` rows; comments and unrelated lines
  are preserved, writes are atomic with a backup, and both mutations
  run `apk update`. The GUI gains a Repositories section with an add
  form (URL + mask tag), per-row Remove and Unmask buttons.

- Nix repositories = the flake registry of the target user: new
  `list_nix_repositories`, `add_nix_repository` and
  `remove_nix_repository` (destructive) manage `nix registry` entries
  (`user` entries editable, `global` read-only — no ursine-side state
  file), and `search` takes `repo=` to query any registry flake with
  bare installables prefixed for install. The nix panel gains a
  repository dropdown for search and a Flake repositories section
  with add/remove (remove confirms).

- Flatpak remotes are editable: new `add_flatpak_remote` (location +
  name on the current scope, errors on duplicates) and
  `remove_flatpak_remote` (destructive, `--yes`; flatpak refuses while
  packages still come from the remote) with an add form and a
  confirming Remove in the GUI Remotes section.

## [0.26.0] — 2026-11-06

### Added

- Printers live job progress: the Printers page re-reads printers and
  queued jobs every 3 seconds while it is visible, so job states
  (queued/processing) update without clicking Refresh.

- Bluetooth pairing agent: `set_bluetooth_pairing_pin` holds a
  PIN/passkey in daemon RAM only (stdin on the CLI, never logged) and
  registers a BlueZ `org.bluez.Agent1` (zbus) that answers
  RequestPinCode/RequestPasskey during `op=pair`; numeric-comparison
  pairings accept when no PIN is set or the passkey matches, and a
  mismatch denies. Without a PIN, pairing keeps the old
  NoInputNoOutput behaviour. The GUI gains a PIN section with a
  status flag only.

- Disk format and partitioning behind explicit enablement: new
  `format_disk` (whitelisted `mkfs.<fstype>`), `partition_create` and
  `partition_delete` (parted) stay disabled until `disks_format = true`
  is set in `/etc/ursine/config.toml` (restart ursined); every action
  also requires `confirm_device` to equal the device path exactly and
  `--yes`. `list_disks` reports `format_enabled`; the GUI shows the
  gated Format…/Partition…/Delete… flows with fstype dropdown and
  typed-device confirmation (input preserved on errors).

- Firewall enable/disable and custom services: `set_firewall_enabled`
  toggles the default-zone target (`REJECT` on / `ACCEPT` off —
  firewalld has no global switch), `create_firewall_service` /
  `delete_firewall_service` manage named service definitions with
  ports, and `get_firewall` now carries the active-rules summary
  (per-zone target, interfaces, rich rules, derived `enabled` flag,
  `custom_services` list from `/etc/firewalld`). The GUI gains a
  Filtering toggle with a disable confirmation, a Custom services
  section and richer zone rows; `enabled=false` and
  `delete_firewall_service` are destructive in `ursinectl`.

- Network IPv4 configuration: `set_network_ipv4` switches a connection
  profile between DHCP and static IPv4 (addresses/gateway/DNS, all
  validated), re-activates the profile when it is active, and reports
  the per-connection settings in `get_network`. The GUI gains an IPv4
  editor per device with a reconnect confirmation; `forget_network`
  deletes a saved profile behind a destructive confirmation and
  `set_network_connection` activates/deactivates one (the VPN
  Connect/Disconnect controls), with every saved profile listed in
  `get_network`; connection names
  with spaces (`Home Wi-Fi`) now pass the argv guard (the atom rule
  rejected them — Wi-Fi passwords/SSIDs already used the stdin runner
  and were unaffected). Destructive: `ursinectl` requires `--yes`.

- Flatpak install confirmation with sizes and remote selection:
  `install_flatpak` accepts a validated `remote` (default `flathub`), the
  new `get_flatpak_info` resolves name/version/download/installed sizes
  via `flatpak remote-info`, `list_flatpak_remotes` can filter by
  installation, and the GUI shows a remote dropdown plus a confirm step
  with the sizes before installing (failed size lookup still allows the
  install; the job log reports its own errors). Flatpak rows now carry
  `kind` (`app`/`runtime` from separate `flatpak list --app/--runtime`
  queries) with a Show dropdown in the GUI. New `list_flatpak_updates`
  reports refs with a newer remote commit (`flatpak remote-ls --updates`,
  apps and runtimes) and the GUI lists them with a per-app Update button
  in the Upgrade section. `get_flatpak_permissions` /
  `set_flatpak_permissions` back a per-app permissions editor (sockets,
  devices, filesystems, env): the daemon edits the override keyfile
  directly so every other key/group (Session Bus policies) survives,
  writes atomically with a backup, and shows the effective sandbox
  read-only. User-installation actions accept `as_user` for root
  (`--as-user`): root targets any existing normal-login account, non-root only its
  own, and system scope rejects the target. CLI guide and man page
  updated.
- Niri compatibility range: `get_niri_config` now reports
  `version_parsed`, `version_supported` and `min_supported` (tested
  floor `25.05`); the GUI shows a Compatibility warning below the
  floor instead of only a raw version string.
- Niri field-level validation errors: `validate_niri_config` returns
  structured `errors` (`message`, `line`, `column`, `section`, `field`)
  mapped from niri's miette diagnostics; the GUI lists them per field,
  `ursinectl` exits 1 on `valid=false`, and the CLI guide and man page
  document both.

## [0.25.4] — 2026-11-02

### Fixed

- Second root-direct sweep: ALL five exec wrappers short-circuit root to
  a direct exec (nix profile list/search/upgrade, theming gsettings,
  niri config read/validate/write were still rejected as root).
- Services: OpenRC tool candidates include /bin (busybox keeps
  rc-status/rc-service/rc-update there on FeralOS) — "OpenRC not found"
  despite a working runtime.

## [0.25.3] — 2026-11-02

### Fixed

- Root-default operations work from the root CLI: the exec chokepoint
  rejected root as a target (`not allowed for this principal`), breaking
  every nix profile / scanner / niri call that defaults to the calling
  principal — found by the first VM smoke run. Root now execs directly
  (no `su`, no shell); foreign root targets stay rejected for non-root
  principals.

## [0.25.2] — 2026-11-02

### Fixed

- Nix-profile installs now ship `ursinectl`: the flake packaged only
  `ursined` from the release tarball, so the documented nix flow never
  got the root CLI. `ursine-activate` also installs it to
  `/usr/local/bin` (on sudo's secure path) when the profile carries it;
  older profiles warn and still activate.

## [0.25.1] — 2026-11-02

### Changed

- Crontab operations now use the portable `crontab -u <user>` form as
  root: no `su` impersonation and no suid bit on the tool (works for the
  GUI session user and for `--as-user` targets alike; payload staged
  root-owned under `/run/ursine`). Busybox's "can't open" wording for a
  user who never had a crontab maps to an empty view; permission errors
  stay errors.

## [0.25.0] — 2026-11-02

### Added

- Root admin cross-user management: `ursinectl` run as root may target any
  EXISTING normal-login account with `--as-user` for theming, crontab and
  nix profile actions (e.g. `ursinectl theming theme_get --as-user gab`).
  A foreign target is validated before any capability gate and must
  exist — a typo yields a typed `NotFound` naming the user. Non-root
  callers remain own-account only.

### Fixed

- "Unknown user" errors now name the account (`user X does not exist`)
  in both the `su` path and the theming identity check.

## [0.24.0] — 2026-10-30

### Added

- `ursinectl` root CLI: every daemon action from the terminal, running
  in-process (no daemon, no socket — works inside a FeralOS chroot during
  installation). Generic `<module> <action> key=value...` surface covering
  every API action, `--json` for scripts, `--yes` for destructive actions,
  live job-output streaming with the job's exit code, secrets read from
  stdin only. Hard root gate: without root it refuses (exit 2) before any
  side effect.
- Parity rule extended: new features ship daemon + GUI + CLI together.

### Fixed

- Concurrent crontab/theming writes staged to a fixed temp path could
  race (ENOENT) or hand the wrong staged payload to the target tool —
  temp file names are now per-process.
- Root's own crontab is manageable again: when the target user is root
  the trusted `crontab` path runs directly (no `su`).
- CLI rejects unknown argument keys instead of silently dropping them,
  and numeric values (`port=8080`) fill string fields.

## [0.23.0] — 2026-10-30

### Added

- Crontab section: view/replace the session user's crontab through the
  `crontab` tool (works on busybox/Alpine, cronie and Debian/vixie),
  editor seeded with the current crontab, save behind confirmation;
  own-account target only, trusted absolute tool path, bounded reads.
- Log viewer search: case-insensitive substring scan with clickable hits
  (line number + jump-to-chunk), 4 MiB scan cap.

## [0.22.1] — 2026-10-29

### Added

- Log viewer: side scrollbar for the body and an Overview card entry
  (Logs reachable from Home).
- Requirement documented and audited: config-first reads work without a
  display (current config wins over a running shell).

## [0.22.0] — 2026-10-29

### Added

- Log viewer: dynamic `/var/log` discovery (fresh scan — drop-in files
  appear on Refresh), plain-text tail with an editable line count
  (default 200), "Load previous" chunks, and a follow toggle (`tail -f`
  polling at ~700 ms with snap-to-bottom); path escapes and binary files
  rejected; sidebar section `Logs`.
- Theming: `galculator` target (display colors from the shell palette) and
  `eog` target (view background via session gsettings).
- GTK3 chrome now follows the palette: `gtk-theme-name=adw-gtk3-dark` when
  the theme is installed, and the GTK css wrapper uses a real `/* */` marker
  (a `#` line made GTK discard the whole stylesheet) with legacy `theme_*`
  aliases onto the shell palette.

## [0.21.1] — 2026-10-28

### Fixed

- GNOME sessions ignored `settings.ini`: the settings portal serves
  `org.gnome.desktop.wm.preferences button-layout` (e.g. `appmenu:close`)
  over GtkSettings, hiding the trio. Apply now mirrors
  `:minimize,maximize,close` into that live key through the user session
  bus (best-effort; `settings.ini` stays as the non-GNOME fallback).

## [0.21.0] — 2026-10-28

### Added

- Uniform theming section (daemon `theming` module + GUI): reads the active
  shell config (Wayle or DankMaterialShell — running shell of the session
  user wins, DMS default; inactive without either) and propagates one
  normalized theme to every toolkit and app: GTK3/4/2 (`settings.ini` + CSS
  without clobbering the shell's own `gtk.css`), qt5ct/qt6ct, KDE
  (`kdeglobals` + color scheme), Flatpak sandbox mounts, COSMIC apps
  (cosmic-config Dark/Light + Mode, systemic), session `environment.d`,
  Firefox (`userChrome.css` + prefs), VSCodium color customizations,
  terminals (alacritty import fix, kitty, ghostty, foot), cava, Electron
  GTK4 flags. Per-target report; application top bar planned (specs pending).

### Fixed

- dinit service starts at boot again: depends on `local.target` and runs
  before `login.target` (the `/var/log` fstab subvol must be mounted before
  the service opens its logfile), matching feralos-aports; `restart = false`;
  wrapper sources the env-file for manual starts.

## [0.20.0] — 2026-10-27

### Added

- Niri output mode/position, animation slowdown and window-open/close timing, and version-gated save.
- APK per-package upgrade, update list, repositories, install preview, protected-package markers.
- Flatpak per-app update and remotes list.
- Network IP/gateway/DNS details and Ethernet connect/disconnect.
- CUPS printer options and job state; disk UUID/usage/SMART; Bluetooth battery.
- Package job-output polling for APK, Flatpak and Nix mutations: daemon job
  log at `/run/ursine/jobs/<id>.log`, live exact terminal output in the GUI,
  no percentage bar, Close button only after completion. Protocol bumped to v3
  (mutation replies return `job_id` instead of `output`).

## [0.19.0] — 2026-10-26

### Added

- Services module supports dinit: list, start/stop/restart, enable/disable,
  `boot.d` enabled state, and idempotent enable/disable.
- Services gate accepts OpenRC or dinit; dinit wins when it is the running init.
- Services GUI identifies the active backend.

### Fixed

- OpenRC capability now requires the OpenRC runtime, not just installed
  `rc-service` tooling on a dinit host.

## [0.18.4] — 2026-10-26

### Security

- Nix activation now copies `ursined` and the PAM policy to root-owned paths
  instead of pointing the root service at the user-writable profile.
- Activation validates staged paths, uses unpredictable temp files, and
  restricts the dinit unit directory to `/lib/dinit.d` or `/etc/dinit.d`.

### Fixed

- Init detection prefers the actual dinit runtime when PID 1 reports `init`,
  including FeralOS hosts that also ship OpenRC.
- Re-running activation is idempotent when the dinit service is already
  enabled; a cached description is reloaded before restart.
- A stale `/etc/dinit.d/ursined` can no longer win over or delete the canonical
  `/lib/dinit.d/ursined` unit.
- Deactivation removes dinit boot links, root-owned activation files, and old
  PAM symlinks; it no longer aborts when `dinitctl` is unavailable.
- `install.sh` defaults dinit to `/lib/dinit.d`, tolerates already-enabled
  services, and reloads changed units before restart.
- `--root /` and empty `--root` are rejected instead of operating on the live
  root.
- CI covers automatic dinit detection, stale-unit cleanup, root-owned assets,
  second-run idempotency, and rejects `--root /`.

## [0.18.3] — 2026-10-26

### Fixed

- Init detection now trusts PID 1, so FeralOS hosts with both OpenRC and dinit
  use the running dinit instead of installing OpenRC units.
- dinit units no longer depend on distribution-specific boot targets; missing
  `local.target`, `dbus` or `login.target` no longer prevents startup.
- `ursine-activate` is idempotent when the dinit service is already enabled and
  reloads a changed unit before restarting. Stale Ursine units from the wrong
  init are removed.
- `ursine-deactivate` removes dinit units from both `/lib/dinit.d` and
  `/etc/dinit.d`.

## [0.18.2] — 2026-10-24

### Changed

- Package rows now use one shared layout for Nix, APK and Flatpak.

## [0.18.1] — 2026-10-24

### Fixed

- Home module-switch test after the unified Package manager entry.

## [0.18.0] — 2026-10-24

### Changed

- Unified **Package manager** screen with Nix/APK/Flatpak tabs.
- APK/Flatpak/Nix now share the same section order: Scope, Maintenance,
  Upgrade all, Pattern actions (Nix only), Search, Installed.
- Nix package descriptions use a consistent column layout and `attr:`/`url:`
  labels.
- btrbk retention accepts custom day/week/month/year expressions.

## [0.17.0] — 2026-10-24

### Changed

- btrbk retention fields now accept custom day/week/month/year expressions in
  addition to presets.
- APK/Flatpak are separate tabs; the source dropdown was removed. Flatpak scope
  is only shown for Flatpak.
- Nix store defaults the target field to the signed-in user and remains editable.
- Flatpak panel can remove unused runtimes with confirmation.

## [0.16.1] — 2026-10-24

### Fixed

- NetworkManager Wi-Fi parser test fixture for the empty `IN-USE` field.

## [0.16.0] — 2026-10-24

### Added

- OpenRC services panel with lifecycle and enable/disable.
- Disks panel with UDisks2 mount/unmount.
- Bluetooth adapter/device setup via BlueZ.
- NetworkManager device and Wi-Fi setup with password on stdin.

## [0.15.0] — 2026-10-24

### Added

- Firewall panel for firewalld: zones, default zone, services, ports,
  permanent changes and reload.

## [0.14.0] — 2026-10-24

### Changed

- Scanners is now a SANE setup page: discovery plus manual `airscan.conf`
  devices. Image scanning and PNG output were removed.
- CUPS manual printer setup: explicit URI, driver/model or PPD, and `-o`
  options in addition to driverless add.

## [0.13.0] — 2026-10-24

### Added

- SANE scanners panel: device discovery and one-page PNG scans to the target
  user's Pictures directory.

## [0.12.0] — 2026-10-24

### Added

- CUPS printers panel: list, default, driverless add, remove, pause/resume,
  queued jobs, cancel all; capability `cups` and module switch.

## [0.11.0] — 2026-10-24

### Added

- Niri key capture for bindings.
- Niri edge-scroll gesture tuning.

## [0.10.1] — 2026-10-24

### Fixed

- Keybind/gesture parser test fixture and CI packaging gate: the package now
  runs only after every test and analyzer job succeeds.

## [0.10.0] — 2026-10-24

### Added

- Niri keybind editor with key combo, action dropdown, arguments and remove/add.
- Niri hot-corner toggles with off switch.

## [0.9.1] — 2026-10-24

### Fixed

- Parse keyboard track-layout and pointer acceleration profiles.

## [0.9.0] — 2026-10-24

### Added

- Niri pointer forms: keyboard track-layout and Num Lock, touchpad and mouse
  acceleration profile/speed, mouse natural scroll.

## [0.8.1] — 2026-10-24

### Fixed

- Clippy failure in the Niri startup-command shell splitter.

## [0.8.0] — 2026-10-24

### Added

- Niri keyboard layout/repeat, layout border/focus-ring/struts, outputs
  (scale/transform/VRR), environment variables, startup commands, screenshot
  path, and hotkey overlay forms.
- GNOME Settings-style sidebar shell; Settings module modes are dropdowns;
  Niri gap/cursor presets and store prune/wipe presets.
- APK packages: list, search, refresh indexes, install, remove, upgrade.
- Flatpak applications: list, search, install, remove, update for system and
  user installations, with a scope dropdown.
- Capabilities for `apk` and `flatpak`; module switches `packages_apk` and
  `packages_flatpak`.

## [0.7.0] — 2026-10-23

### Added

- Users panel backed by accountsservice: list human accounts with group membership, create locked accounts with an optional administrator (`wheel`) flag, set passwords (SHA-512 crypt, hashed off the async worker), replace supplementary groups through runtime-selected `usermod`, `addgroup`/`delgroup` (Alpine/BusyBox), or `gpasswd`, and delete accounts with home cleanup after explicit confirmation. System and nobody-style uids are rejected; removing your own `wheel` membership is blocked.
- Niri config editor for managed sections: layout gaps, animations off, touchpad tap/natural-scroll/dwt, and cursor size/theme. The daemon parses KDL, preserves unknown nodes/comments, runs `niri validate` before writing, and writes atomically with a backup (`.ursine-backup`). All file I/O and validation run as the target user through `su`; the root daemon never opens or replaces a user-controlled path. Missing password entries fail closed.
- Niri validation action for the current or a proposed config; the GUI shows the validation result before saving.

## [0.6.0] — 2026-10-23

### Added

- Snapshots GUI: btrbk global options as dropdowns (retention, schedule, compression), restore source dropdown with in-place target default and backup (`.ursine-backup`), and single/bulk snapshot removal for selected stats sources.

## [0.5.0] — 2026-10-22

### Added

- Snapshots (btrbk): raw list/stats parser, snapshot creation, config read/init, restore via `btrfs subvolume snapshot` with preview + confirmation. Snapshots panel in the GUI.

## [0.4.0] — 2026-10-22

### Added

- Static-analysis gate: strict workspace lints (clippy all/pedantic/nursery/cargo + restriction set, `unsafe_code = forbid`), `cargo-deny`/`cargo-audit`/`cargo-machete`/`cargo-geiger`, gitleaks history scan, `actionlint`/`zizmor`, shell/Nix/TOML linters, SBOM (`cargo-cyclonedx`), and report-only duplicate detection. Alpine 3.24 images: `ursine-ci` (build/test), `ursine-static` (analyzers), `ursine-docs` (Markdown); `scripts/dev.sh` is the local entry point. CI builds `ursine-ci` once and uses it from GHCR for build/test jobs.
- Pinned Rust toolchain (`rust-toolchain.toml`), `clippy.toml`, `rustfmt.toml`, `deny.toml`, `typos.toml`, `taplo.toml`.
- Shipped activation/deactivation tools moved to `src/tools/`; web assets path is `src/web/`.

- Store GUI now reaches parity with the `packages_nix` backend: nixpkgs search + install, direct install, per-package upgrade/remove, upgrade all, regex preview + upgrade/remove, generation rollback, closure diff, history wipe with dry-run preview, generation prune with exact preview, store GC, and a target-user (`asUser`) field. Destructive actions require explicit confirmation; timeouts match the daemon limits (search 300 s, profile mutations 900 s, GC 3600 s).
- Home shows `system.status` (daemon version, protocol, auth mode); Settings can create the default config file when missing (`config.init`).

### Changed

- Workflow is now binding on backend/frontend parity: implement the daemon action first, then the frontend control immediately, in the same feature; no new feature until parity is reached. UI patterns follow cosmic-settings (structure), Webmin (action coverage), and Cockpit (capability gating, status visibility, destructive confirmations).

### Security

- Daemon socket hardening: 64 concurrent connections max, 1 MiB request cap, idle/first-request/write timeouts; whitespace-only lines close the connection.
- PAM handshake runs on a blocking thread pool; oversized credentials get the same generic `unauthorized` and are audited with the kernel peer identity only.
- Store inputs reject option-like values (leading `-`) and wildcard-only search queries; nixpkgs search results are capped at 200.
- Generation prune applies exactly the previewed generations through `nix-env -p <profile> --delete-generations` and validates the profile symlink; `asUser` is rejected for non-profile actions, including store GC.
- GUI reply reader is bounded at 8 MiB with one deadline covering write+read; connect attempts use bounded helper threads.
- Per-uid socket cap (8) and a protocol `daemon busy` reply when the global/per-user limit is hit.
- PAM auth has a 30 s timeout and a bounded 8-permit pool; timed-out tasks keep their permit, so hung NSS/PAM backends cannot accumulate threads. Rate limiting is charged before size checks and limited attempts no longer write an fsynced audit line.
- Command execution streams stdout/stderr with hard caps, kills the whole process group on timeout/overflow, and resolves `su`/root `nix` from trusted absolute paths.
- Generation prune resolves the same XDG/NIX_STATE_HOME profile as `nix profile`, runs as the profile owner, and refuses to apply unless the exact previewed active generation and deletion list still match.
- Regex preview and apply share one match list computed by the daemon; mutation uses exact package names.
- Configuration load and write reject symlinks, group/world-writable files, non-root owners, and files over 1 MiB.
- Target-user installs and every upgrade prompt because the target user's flake registry can redirect `nixpkgs`.
- Search results expose a `truncated` flag; the GUI shows "first 200 of more" instead of silently presenting a partial list.

## [0.3.1] — 2026-10-21

### Added

- Settings screen: capabilities refresh plus manual module modes (`auto`, `manual on`, `manual off`) backed by new `config.get_config` and `config.set_module_switch` daemon actions. Module switches persist atomically and durably, preserve unrelated TOML, and apply live. `config.init` no longer overwrites an existing config.

## [0.3.0] — 2026-10-20

### Added

- `README.md`: Nix flake install/input instructions and project overview.
- Nix package chain: `ursine` depends on `ursined`; the daemon package owns `ursine-activate`/`ursine-deactivate` (`bin/ursine-activate`, `bin/ursine-deactivate`) and the packaging assets. Activation detects systemd/OpenRC/dinit, installs PAM as a profile symlink, renders the init unit against the stable profile, and restarts the daemon. Deactivation stops/disables it and removes PAM/init files. Both are idempotent.
- CI release gate reads the workspace version; the expensive `package` job runs only for a tag or a new version, while PR packaging smoke runs only when build inputs change. Cargo registry and `artifacts/target` use GitHub Actions cache.
- Tag releases update `nix/binary.nix` on `main` and attach `ursine-flake-<tag>.tar.gz`; `nix flake update` follows the release pin.
- Cross-distro release installer (`install.sh`): absolute-path overrides plus `DESTDIR` staging, automatic `/etc/pam.d/ursine` install with `pam_unix.so` detection and distro-specific hints, conflict refusal with `--force` backup, and automatic enable/start. Init units for **systemd, OpenRC and dinit** (FeralOS wrapper/config convention); `--init` forces the target when packaging.
- Release tarballs now include `install.sh` and `packaging/`; CI stages systemd, OpenRC and dinit installs, asserts PAM `0644`, and runs the staged daemon to require `auth: pam`.
- Installer safety: refuses stub-auth daemons unless `--allow-stub`, requires `--allow-unverified-auth` for cross-architecture staging, uses `mktemp` temp files, restricts paths to `[A-Za-z0-9/._+-]` and rejects `.`/`..` components, sets PAM mode on the temp file before rename, and warns on non-root staged ownership.
- PAM service asset `packaging/pam.d/ursine`: auth + account only (`pam_unix.so`), no session, installed root:root 0644.
- v0.3 GUI store view: installed nix profile packages and generation history (`packages_nix.list_installed` / `packages_nix.generations`), Home ↔ Store navigation, capability-gated Open action, busy/empty/error states, 75 s profile-call timeout; expired sessions return to login.
- v0.3 GUI driven by the protocol: login screen (PAM handshake, friendly auth errors) and capability-gated home (module rows with missing-capability reasons/fixes, refresh, sign out). Client is a thin Unix-socket transport with 5 s timeout; session token stays in RAM. 80 tests green; clippy/fmt clean.
- v0.3 libcosmic spike: pinned rev builds on musl; minimal window + real socket round-trip (`capabilities.list`); `URSINE_SOCKET` override; dev image and CI `gui` job updated with libcosmic build deps.

### Changed

- **GUI toolkit: GTK4/relm4 → libcosmic** (COSMIC toolkit, iced-based Rust UI), pinned rev `430f3d48a97d8779f9c1985473912e594ccca1ae`. Reason: security — remove GTK/gdk-pixbuf/librsvg C parsers from the GUI process; visual coherence with the GTK Wayle shell is best-effort (distro already mixes COSMIC apps on niri). UX principles remain toolkit-independent.
- Web frontend (v3): stack still undecided, but **memory-safe is now a binding constraint** (Rust→WASM preferred; TypeScript acceptable fallback) — `docs/specs/SPEC-web.md`.
- CI release publishing split from the build job: build keeps `contents: read`; a separate publish job holds `contents: write` for tags/main, requires the flake job, verifies checksums, and publishes only missing tag assets without overwriting existing ones.
- Audit directory is enforced `0750` (rejects root, symlink and world-writable parent); audit file remains `0600` and rejects symlink/non-regular targets.
- Docs aligned: SPEC-gui, SPEC-users, PROJECT, intent (dated amendment), architecture overview, getting-started, ROADMAP, TASKS, handoff.

## [0.1.0] — 2026-10-19

### Added

- v0.2 packages.nix: new-CLI-only nix profiles (`nix profile`), as-user execution
  with strict validation, 9 operations (list/add/remove/upgrade/search/history/
  rollback/wipe-history/diff-closures), total store GC and keep-last-N
  generation pruning (dry-run plan, root exec, current from symlink), JSON
  parsers, timeouts. remove/removeAll/removeRegex, upgradeRegex. 78 tests.
  Behavior verified against real nix 2.31.5.
- v0.1 skeleton (green): Rust workspace `src/{ursine-api,ursine-core,ursined,ursine}`; protocol types (JSON-lines + Bearer session token), PAM handshake (feature `pam`, dev stub), RAM token store with 10-min sliding TTL, per-uid rate limiting, JSONL audit, unix socket server (0666, peer creds), module dispatch with capability gating; 55 tests; e2e smoke verified.
- `flake.nix` (pkgsMusl dynamic musl, x86_64, `pam` feature) + lock; eval validated in nixos/nix container.
- `.github/workflows/ci.yml` ACTIVE: containerized test matrix (default/pam), clippy/fmt gate, nixos/nix flake check/build, release-on-tag.
- `ci/Containerfile.dev` dev image; dynamic musl build config (`-crt-static` off — static musl cannot link libpam).
- CI gates: cargo-vet (supply chain), cargo-audit (RustSec), Semgrep SAST.
- Nix flake packages the pinned musl release artifact (`nix/binary.nix`): nixpkgs does not cache musl toolchains, and static musl cannot `dlopen` PAM modules — Alpine builds, Nix publishes reproducibly. Release v0.1.0 published.
- PAM via `pam-client 0.2` (replaces `pam 0.7`): fixes RUSTSEC-2025-0040 (`users 0.8` vulnerable/unmaintained) and avoids bindgen.
