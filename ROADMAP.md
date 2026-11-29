# Roadmap

**Status**: Intent confirmed — see `docs/intent/ursine.md` (source of truth for versions)
**Distribution**: FeralOS (Alpine/musl/dinit/apk)
**Updated**: 2026-10-24
**Detailed inventory**: `docs/planning/features-v1-v2.md`

## Milestones

| Ver | Target | Status | What |
|-----|--------|--------|------|
| v0.1 | Skeleton | Released | Workspace, ursine-api types, ursined skeleton (socket, shadow handshake, capabilities, audit), flake.nix musl, CI (flake build/publish) |
| v0.2 | nix module | Planned | install/remove/search/list via nix profiles per asUser |
| v0.3 | Store GUI | Planned | ursine GUI: nix store + snapshots panel |
| v0.4 | Users + niri | Baseline in 0.7.0 | passwd/shadow user panel (no D-Bus), niri config.kdl editor with `niri validate`; remaining niri form groups tracked in TASKS |
| **v1.0** | **v1 release** | — | **backend + GUI complete (nix, users, snapshots, niri), packaged in feralos-aports** |
| v2 | Full coverage | Planned | runtime detection (Tracee, FeralOS complete-security stack) read-only, see SPEC-tracee; apk + flatpak; printers (CUPS), scanners (SANE), bluetooth (BlueZ), network (NetworkManager), firewall (firewalld), disks (parted) — all via system CLIs and files, capability-gated; **uniform theming** section (shell theme → every toolkit, SPEC-theming) + uniform application top bar (specs pending); **booster** module (SPEC-booster: `/etc/booster.yaml` editor + initramfs regenerate via `/etc/kernel-hooks.d`, FeralOS-first); **apparmor** module (SPEC-apparmor: full CLI surface — status, modes, profile editor with syntax check, notifications); **auditd** module (SPEC-auditd: read-only audit status, rules, log search and summary reports; rule editing deferred); **aide** module (SPEC-aide: file integrity baseline, check, create, update); **lynis** module (SPEC-lynis: security report + audit job) |
| v3 | OIDC + web + CLI | Planned | OIDC auth, web interface (LAST GUI frontend), thin CLI client (`ursinectl`, scriptable/headless admin + smoke tests; reuses `ursine-api` over the same socket), same UX model; **memory-safe stack required** (Rust→WASM preferred for web; see SPEC-web) |
| v4 | Incus UI | Planned | Incus management UI in the same product |
| v5 | ZFS + Pirateus | Planned | ZFS + LINSTOR/Pirateus storage management (FeralOS hyperconverged stack) |
| Security | Login protection (fail2ban) | Built, VM smoke pending | fail2ban bans, jails and `90-ursine.conf` settings through `fail2ban-client` (SPEC-fail2ban); FeralOS jail set stays package-owned |
| v6 | Multi-distro | Planned | package-manager/init abstraction for other distros; glibc revisited |

## Pipeline (v0.1 sprint)

| Feature | Prio | Status | Notes |
|---------|------|--------|-------|
| Workspace + ursine-api | P0 | Next | serde JSON-lines protocol, Capability, tri-state config |
| ursined skeleton | P0 | Done | unix socket, peer creds, shadow handshake, capabilities scan, JSONL audit |
| flake.nix (musl static) | P0 | Planned | pkgsMusl/pkgsStatic, never glibc |
| CI: single-pass gate | P0 | Done | Alpine container, `RUSTC_WORKSPACE_WRAPPER=clippy-driver CLIPPY_ARGS="-Dwarnings" cargo test` (clippy + all tests in one compilation) |
| CI: build+publish nix flake | P0 | Planned | nix flake check + nix build per push; Release artifacts on tag |
| Local build via Docker Alpine | P0 | Planned | rust:alpine container |
| UI consistency baseline | P1 | Planned | one design language for all UIs (see docs/intent/ursine.md#ui-principles) |

## Timeline

*Schedule TBD — driven by contribution velocity.*

---

**Next review**: at v0.1 (skeleton) completion
