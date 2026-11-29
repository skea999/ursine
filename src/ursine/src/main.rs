//! `ursine` — the desktop GUI (libcosmic / COSMIC toolkit).
//!
//! Thin client: `ursined` owns every decision. This crate implements the
//! handshake, the capability-gated home and the nix store view, speaking the
//! JSON-lines protocol defined in `ursine-api`.

#![allow(unreachable_pub)] // binary crate: no library surface
mod aide;
mod app;
mod apparmor;
mod auditd;
mod bluetooth;
mod booster;
mod client;
mod crontab;
mod disks;
mod fail2ban;
mod firewall;
mod home;
mod login;
mod logs;
mod lynis;
mod network;
mod niri;
mod package_ui;
mod packages;
mod prelude;
mod printers;
mod scanners;
mod services;
mod settings;
mod snapshots;
mod store;
mod theming;
mod tracee;
mod ui;
mod users;

use cosmic::app::Settings;

fn main() -> cosmic::iced::Result {
    cosmic::app::run::<app::App>(Settings::default(), ())
}
