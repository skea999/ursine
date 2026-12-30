# SPEC-gui (ursine)

## Objective

The native frontend `ursine`: **iced** app, thin client of `ursined`. Responsive desktop-settings-style shell (wide text sidebar, compact/narrow icon rail); login, one navigation shell, capability-gated panels (nix store, snapshots, users, niri forms), and a Settings screen for capabilities and module modes. UX principles (toolkit-independent): one navigation structure, terminology from `CONTEXT.md`, no jargon, no broken panels, confirmation before destructive actions, keyboard-first, empty/error states designed.

## Tech Stack

- **Upstream iced 0.14** (crates.io; `svg`, `wgpu`, `tiny-skia`, `wayland`, `tokio` features).
- **`iced-headerbar` 0.4.1** (git tag `v0.4.1`) for the COSMIC-style window chrome and **`iced-gtk-theme` 0.1.0** for the complete app theme, GTK4 appearance reader and widget styles. Pinned in `src/ursine/Cargo.toml`.
- Decided 2026-12-30 (ADR 0002): upstream iced replaces the libcosmic git fork. No GTK/gdk-pixbuf/librsvg C parsers or D-Bus in the GUI process.
- Responsive layout follows desktop-settings ADR 0008: main minimum `640x480`, default `1080x720`; wide `>= 900 px` (244 px text sidebar, 24 px padding, 1040 px centered card), compact `760..900 px` (64 px icon rail, 16 px padding, horizontal rows), narrow `< 760 px` (same rail, 12 px padding, stacked rows). Main width comes from iced `Opened`/`Resized` events; child windows never change the main mode.
- Navigation uses embedded monochrome SVG icons in `src/ursine/assets/icons/nav/`, tinted from the shared palette; no icon-theme lookup.
- Child windows via iced `window::open`/`close`: confirmations, job output, package browser/search lists and generations. Main window stays the owner of all state.
- Async daemon calls via iced tasks/subscriptions (tokio underneath); UI thread never blocked.
- Client types ONLY from `ursine-api`.

## Screens (v1)

| Screen | Content |
|---|---|
| Login | password prompt (user pre-filled from session, password field); on success token kept in process memory only |
| Home/Overview | module cards: enabled (green, opens panel) / disabled (grey + reason + fix command + "Run fix" if trivial) — from `capabilities.list` |
| Store (nix) | search field (a Search opens its own results window with description, pagination and Install; the installed list stays untouched), installed list, install/remove/upgrade buttons with progress, per-user selector (asUser dropdown) |
| APK | installed rows, install/remove/upgrade, repository management; a Search opens its own results window |
| Flatpak | installed rows, system/user dropdown, install/remove/update; a Search opens its own results window |
| Snapshots | btrbk list (source, timestamp), "Create snapshot", restore flow (preview diff/stats → confirm dialog typing the snapshot name), btrbk config summary, retention info |
| Users | list (avatar placeholder, name, admin badge), create dialog (name, full name, admin toggle), set password, delete (confirm), groups editor |
| Niri | dynamic form pages rendered from `niri.schema` (sections sidebar: Input, Outputs, Layout, Animations, Keybinds, Gestures, Autostart, Env); Apply bar with validate state; keybind capture widget |
| Settings | detected capabilities with refresh, module modes (`auto` / manual on / manual off) from `config.get_config` and `config.set_module_switch`, configuration file path |

- Destructive actions (restore snapshot, delete user, remove packages): child-window confirmation, stating EXACTLY what will happen
- Capability-gated: disabled modules render as cards with reason + `fix` (e.g. `apk add btrbk`) — never a broken screen

## Commands

```text
cargo build -p ursine
cargo run -p ursine
cargo clippy -p ursine -- -D warnings
```

## Project Structure

```text
src/ursine/src/
├─ main.rs           iced::daemon setup
├─ app.rs            App state, window map, update/view/subscription
├─ widgets.rs        thin widget compatibility layer over iced + iced-gtk-theme
├─ ui.rs             shared chrome, responsive classes, copyable text
├─ client.rs         socket client: connect, auth, Bearer calls (tokio)
├─ state.rs          shared app model: token, capabilities, asUser selection
└─ pages/            one module per screen, mapped from iced widgets
   ├─ login.rs, home.rs, store.rs, snapshots.rs, users.rs, niri/, settings.rs
```

## Code Style

```rust
iced::daemon(App::new, App::update, App::view)
    .title(App::window_title)
    .theme(App::theme)
    .subscription(App::subscription)
    .run()
```

- One module per screen; `App` owns the iced daemon/window map and screens are plain functions returning `Element`. Theme and GTK4 appearance come from `iced-gtk-theme`; no local theme module.
- Async work goes through `Task`/subscriptions (never blocking the UI thread)
- UI strings: user-friendly English v1, collected in one module for future i18n; terminology from CONTEXT.md (never "server", always "daemon"; never "backup", always "snapshot")
- No logic: business decisions (what to run, validation beyond form constraints) come from the daemon; GUI only renders + collects

## Web frontend (v3)

Not part of v1. Same API, same UX model (navigation, terminology, capability
gating, confirmations). **Binding constraint: the web GUI must be memory-safe**
— Rust→WASM preferred, TypeScript acceptable fallback. Stack decision deferred
to v3: see `docs/specs/SPEC-web.md`.

## Testing Strategy

- Unit: `client.rs` protocol handling against a mock socket (dev); state transitions
- UI: manual test checklist per screen in PR template (GUI testing infra is not worth it v1); screenshots in docs for UX review
- Consistency check: every panel uses the same header/layout components (enforced in review)

## Boundaries

- Always: capability check before showing an action; confirm dialog before destructive ops; spinner/progress for any op >100ms; error toasts with actionable text
- Ask first: new screen; new dependency (any crate beyond iced/iced-headerbar/iced-gtk-theme/tokio); changing navigation structure
- Never: business logic in GUI; storing the token outside process memory; launching commands directly (NO subprocess calls from GUI — daemon only); raw KDL text input

## Success Criteria

- Non-expert user: logs in, installs a nix package, restores a snapshot, creates a user, changes a niri setting — all by selection, all with clear confirmations
- On a machine missing btrbk: store works, snapshots panel shows reason+fix instead of errors
- Visual language identical across panels (same spacing, headers, button styles)

## Open Questions

- App id + desktop entry: `org.feralos.Ursine`? (assumed yes)
- Theme: GTK4 appearance via `iced-headerbar::read_gtk4_appearance` + `iced-gtk-theme::theme_for_appearance`; cache and refresh on focus/theme apply
