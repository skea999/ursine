# ADR 0002 — iced toolkit, shared GTK4 theme, responsive shell and child windows

**Status:** accepted
**Date:** 2026-12-30
**Decision owners:** skea999

## Context

The GUI was built on the pinned `pop-os/libcosmic` git fork. The FeralOS
desktop also uses `desktop-settings`, which moved to upstream iced 0.14 with
two shared crates in the `skea999/iced-headerbar` workspace:

- `iced-headerbar` 0.4.2: frameless COSMIC-style `HeaderBar` widget and
  window-control callbacks;
- `iced-gtk-theme` 0.1.1: pure-Rust GTK4 `settings.ini`/`gtk.css` reader,
  extended palette builder and all generic widget styles.

`desktop-settings` 0.76.0 also defines the responsive layout reference (ADR
0008 there): a wide text sidebar, a compact icon rail, narrow stacked rows,
and embedded monochrome SVG navigation icons tinted from the palette.
Ursine must stay usable in niri tiling and small windows, and its existing
confirmations and long lists must not rely on a single-window modal overlay.

## Decision

- Use upstream crates.io **iced 0.14.0** with `svg`, `wgpu`, `tiny-skia`,
  `wayland`, `tokio`. Remove libcosmic from the GUI crate.
- Use **`iced-headerbar` 0.4.2** and **`iced-gtk-theme` 0.1.1** pinned to git
  tag `v0.4.2`. The GUI imports `iced_gtk_theme as theme`; no local `theme.rs`,
  no custom GTK4 parser, no own palette math.
- Run one `iced::daemon`. `App` owns `BTreeMap<window::Id, WindowKind>` and a
  maximized-state map.
- Windows are frameless and transparent (`decorations: false`,
  `transparent: true`, `exit_on_close_request: false`); close/minimize
  capabilities follow `Gtk4Appearance.buttons`. Every window uses `HeaderBar`.
- Confirmations, job output, package browser/search lists and generations open
  in child windows. Child resizes never change the main layout mode. Closing a
  child cancels its pending flow; failed confirmations keep it open; job output
  exposes Close only after completion.
- Responsive layout follows the desktop-settings breakpoints: main minimum
  `640x480`, default `1080x720`; wide `>= 900 px` (`244 px` text sidebar,
  `24 px` padding, `1040 px` centered content card), compact `760..900 px`
  (`64 px` text-icon rail, `16 px` padding), narrow `< 760 px` (same rail,
  `12 px` padding, stacked form rows).
- Navigation icons are embedded monochrome SVGs under
  `src/ursine/assets/icons/nav/`, tinted with the shared palette; no symbolic
  icon-theme lookup.
- Cache `Gtk4Appearance` and refresh it on focus and after a theme apply.
- Source code and `LICENSE` remain ISC. The GUI binary links GPL-3.0-or-later
  crates, so the combined GUI binary is distributed under GPL-3.0-or-later;
  `deny.toml`, `THIRD-PARTY-NOTICES.md`, `LICENSES/GPL-3.0-or-later.txt` and
  release/flake metadata record this. Daemon and CLI remain ISC.

## Alternatives considered

| Alternative | Why rejected |
|---|---|
| Keep libcosmic git fork | Diverges from desktop-settings; the GUI still needs responsive child-window layout and per-window chrome; fork pin must be maintained by hand |
| Reimplement headerbar/theme inside Ursine | Duplicates `iced-gtk-theme`, forks GTK4 parsing and palette math; prohibited by the shared-library direction |
| Single-window modal overlay | Does not match desktop-settings; modal stacking and browser flows are cleaner as child windows owned by one app |
| Text-only sidebar at every width | Loses navigation access in narrow tiled windows; the icon rail keeps all screens reachable |
| Reimplement symbol lookup from the icon theme | Adds an implicit runtime asset dependency; embedded SVG assets are self-contained and palette-tinted |

## Consequences

- `ursine` links two GPL-3.0-or-later crates; the GUI binary is GPL and ships
  third-party notices. A future dual-license or linking exception in the
  `iced-headerbar` workspace would remove that obligation without code changes.
- Responsive decisions are pure functions (`ui::layout_mode_for_width`) and
  tested at the breakpoints; shared `settings::item` rows stack in narrow mode.
- New screens must use the shared `ui`/`widgets` helpers instead of raw
  fixed-width layouts.
- Removing libcosmic drops the old libcosmic transitive advisory graph from
  the GUI binary; `"svg"` adds `resvg`/`usvg` (documented rustybuzz advisory).
