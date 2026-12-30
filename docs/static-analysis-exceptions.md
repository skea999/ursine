# Static analysis exceptions

Active exceptions (owner + expiry required; max 90 days). `deny.toml` is the
machine-readable source of truth; this table explains each entry.

| Item | Reason | Owner | Expiry |
|---|---|---|---|
| `apply`, `cosmic-config`, `cosmic-config-derive`, `cosmic-theme`, `mime 0.1.0` (and other git crates with no license field) | Upstream git crates ship no license field; source is MIT (COSMIC/iced ecosystem). `cargo-deny` clarifies them as MIT. The COSMIC crates remain only as the theming target for COSMIC applications; the GUI itself uses iced. | skea999 | 2027-01-21 |
| `iced-headerbar` 0.4.1 / `iced-gtk-theme` 0.1.0 | GPL-3.0-or-later crates linked into the `ursine` GUI binary. Ursine source stays ISC; the combined GUI binary is distributed under GPL-3.0-or-later with `THIRD-PARTY-NOTICES.md` and `LICENSES/GPL-3.0-or-later.txt` in the release tarball and flake package. | skea999 | 2027-03-30 |
| Unmaintained advisories in the pinned iced graph (`ttf-parser` RUSTSEC-2026-0192, `rustybuzz` RUSTSEC-2026-0206) | Pulled by `iced` (SVG feature uses `resvg`/`usvg`) and font shaping; no maintained release exists at the current pin. Reviewed monthly with the toolchain update. Any advisory outside this list fails CI. | skea999 | 2027-01-21 |
| Unsound advisory `lru 0.16.4` (RUSTSEC-2026-0253) | Reached through `cryoglyph` inside the pinned iced graph; fixed only in 0.18.2, incompatible with the pin. Reviewed monthly. | skea999 | 2027-01-21 |
| `cargo audit` also reports `paste` (RUSTSEC-2024-0436) and platform-only crates | Windows-only backends in the lockfile; the musl target never compiles them (cargo-deny's target filter proves it). Ignored in the audit invocation only, never in `deny.toml`. | skea999 | 2027-01-21 |

A new exception requires: rule/tool, file/line, reason, owner, expiry date
(max 90 days), and the compensating control. Expired entries fail the review.

`unsafe-libyaml` is no longer in the graph: YAML validation uses `saphyr`
(pure safe Rust), and `serde_yaml`/`serde_yaml_ng` were removed.
