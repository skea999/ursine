# Third-party notices

Ursine's own source code is licensed under the ISC License (see `LICENSE`).

The distributed `ursine` desktop GUI binary incorporates the following
third-party crates:

- `iced-headerbar` v0.4.1 — Copyright (C) 2026 skea999 — GPL-3.0-or-later
  <https://github.com/skea999/iced-headerbar>
- `iced-gtk-theme` v0.1.0 — Copyright (C) 2026 skea999 — GPL-3.0-or-later
  <https://github.com/skea999/iced-headerbar>

Because the GUI binary links these GPL-3.0-or-later crates, the combined
`ursine` GUI binary is distributed under the terms of the GNU General Public
License, version 3 or (at your option) any later version. The full license
text is in `LICENSES/GPL-3.0-or-later.txt`.

The `ursined` daemon and `ursinectl` CLI do not link the GPL crates and remain
ISC-licensed. Other dependencies (iced, wgpu, tokio, and the Rust ecosystem
crates listed in `Cargo.lock`) retain their own licenses; `cargo-deny` checks
that every dependency license is allowed by `deny.toml`.
