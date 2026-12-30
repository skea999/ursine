# SPEC-web (v3 — stub)

## Status

**Stack decided 2026-12-30 (owner): iced.** The web frontend uses iced,
matching the desktop GUI stack. How iced is delivered to the browser and built
in CI is specified in v3; the memory-safe constraint below remains binding.

## Objective

Web frontend for Ursine (v3, AFTER the desktop GUI): same API, same UX model,
served as static assets by `ursined` itself. Login via shadow auth today, OIDC later
(see SPEC-daemon-core / SPEC-protocol seam). Web is the LAST frontend.

## Binding constraint: memory-safe frontend

The web GUI must be memory-safe, like the rest of Ursine.

| Option | Status |
|---|---|
| **iced** (Rust UI) | **chosen** (owner decision 2026-12-30) |
| Rust → WebAssembly (Leptos / Yew / Dioxus / Sycamore) | not chosen |
| TypeScript / JavaScript | not chosen |
| C/C++ compiled to WASM, native npm addons, NAPI, JNI-style bridges | **not allowed** |

The chosen stack must justify bundle size, build reproducibility, no CDN
dependencies, and no telemetry in its v3 design.

## UX (binding, same as desktop)

- Capability-gated panels: disabled module shows `reason` + `fix` from the API.
- Same navigation structure and terminology as the desktop GUI (`CONTEXT.md`).
- Explicit confirmation for destructive actions (restore, delete user, prune).
- Keyboard navigable, accessible (WCAG basics), light/dark follows system.
- All actions audited daemon-side (frontend adds no policy).

## Security requirements

- Token kept in memory only (no `localStorage`/cookies for the session token);
  OIDC flow uses PKCE.
- Strict CSP, no third-party scripts/fonts, no inline eval.
- All state changes go through the daemon API; zero server logic in the web layer.
- WebSocket used only for progress streams (long nix operations).

## Project structure (expected)

```text
src/web/        static assets (build output committed or produced in CI)
```

Build toolchain TBD with the iced browser delivery design.

## Testing strategy (expected)

- Unit tests in Rust/iced.
- E2E via the `webapp-testing` skill (Playwright) against a daemon in a container.
- Security: CSP check, dependency scan in CI.

## Boundaries

- Always: memory-safe stack, capability gating, confirmations, CSP.
- Ask first: any additional frontend dependency, any CDN, OIDC provider assumptions.
- Never: server-side rendering logic in the daemon, secrets in frontend code,
  session token on disk/localStorage, third-party trackers.

## Open Questions (v3)

1. How iced is delivered to the browser and built in CI (v3 technical design).
2. Size budget for the static bundle.
3. Token transport in browser (in-memory + refresh strategy).
4. OIDC client library and provider-agnostic configuration.
