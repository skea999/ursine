# Ursine

Ursine is the control center for FeralOS: a root `ursined` daemon and an
iced desktop client (`iced-headerbar` + `iced-gtk-theme`). The daemon reads
system state live, runs package operations, and exposes a newline-delimited
JSON protocol over a Unix socket. Authentication is a one-time shadow
handshake (Webmin pattern); session tokens stay in RAM.

## Install with Nix

Requirements: Nix with flakes enabled, on Alpine Linux or FeralOS.

```bash
# 1. Add the flake
nix registry add ursine github:skea999/ursine

# 2. Install in the default profile
nix profile add ursine#ursine

# 3. Bootstrap the service (detects systemd, OpenRC or dinit)
sudo "$HOME/.nix-profile/bin/ursine-activate"
```

The last command copies `ursined` to `/usr/local/sbin/ursined`, installs the
init unit, then starts `ursined`. Root-owned copies are used so the
user-writable Nix profile cannot replace the live root service.
It needs root; the Nix package itself only writes to the Nix store.

Packages are layered: `ursine` depends on `ursined`, and `ursined` includes the
versioned activation/deactivation tools it needs.

After sign-in, use the settings icon in the top-right corner to refresh system
capabilities or set a module to Auto, Manual on, or Manual off.

## Update

```bash
nix profile upgrade ursine
sudo "$HOME/.nix-profile/bin/ursine-activate"
```

The activation command is part of the daemon package, so it is versioned and
updated with the profile. It is idempotent: it applies changed unit files and
restarts the daemon after every upgrade.

## Deactivate

```bash
sudo "$HOME/.nix-profile/bin/ursine-deactivate"
```

This stops/disables the service and removes the init files plus any legacy
`/etc/pam.d/ursine` left by pre-shadow releases. The Nix package stays
installed; `/etc/ursine` and logs are kept (`--purge` removes them).

## Project overview

- `ursined` — root daemon; owns the Unix socket, shadow auth, audit log, and
  privileged module actions.
- `ursine-core` — module implementations: apk, flatpak, nix, shadow auth,
  btrfs, and runtime capability detection.
- `ursine-api` — shared protocol and configuration types.
- `ursine` — iced desktop client; login, capability-gated home, and store
  views. Responsive text-sidebar/icon-rail shell, GTK4-themed window chrome
  and child windows for confirmations and long lists.
- `src/web/` — static web assets served by the daemon.
- `tests/` — integration tests.
- `packaging/` and `install.sh` — systemd/OpenRC/dinit units, release staging,
  and cross-distro installation.
- `ursine-activate` — versioned Nix package with activation/deactivation tools;
  detects the init, installs/removes unit files (and legacy PAM files), and
  restarts/stops the daemon. `ursined` depends on it; `ursine` depends on
  `ursined`.

Architecture decisions live in
[docs/architecture/overview.md](docs/architecture/overview.md). Build and test
instructions are in [docs/guides/getting-started.md](docs/guides/getting-started.md).
Release installation is covered in
[docs/guides/installation.md](docs/guides/installation.md).

License: Ursine source code is ISC (see `LICENSE`). The distributed `ursine`
GUI binary links GPL-3.0-or-later `iced-headerbar` and `iced-gtk-theme`, so the
combined GUI binary is distributed under GPL-3.0-or-later; see
`THIRD-PARTY-NOTICES.md` and `LICENSES/GPL-3.0-or-later.txt`. The `ursined`
daemon and `ursinectl` CLI remain ISC.
