//! `wallpaper_set`: change the desktop wallpaper through Wayle's own command
//! line (`wayle wallpaper set`), run as the session user (SPEC-theming).
//!
//! The daemon runs as root, so the image path is a trust boundary: it must
//! resolve inside the user's home, be a regular file and carry an image
//! extension before anything runs.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ursine_api::{ApiError, ThemeSource};

use super::{snapshot_for, wayle_process};
use crate::modules::packages_nix::exec;

/// Upper bound for one `wayle wallpaper set` run.
const SET_TIMEOUT: Duration = Duration::from_secs(30);

/// The fit modes `wayle wallpaper set --fit` accepts (Wayle v0.7.0,
/// `wayle/src/cli/wallpaper/commands.rs` `FitModeArg`).
const FIT_MODES: [&str; 5] = ["fill", "fit", "center", "tile", "stretch"];

/// Image extensions the wallpaper action accepts (compared lowercase).
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// Environment variables of the running Wayle process that its command line
/// needs to reach the session bus and the compositor.
const SESSION_VARIABLES: [&str; 3] = [
    "DBUS_SESSION_BUS_ADDRESS",
    "XDG_RUNTIME_DIR",
    "WAYLAND_DISPLAY",
];

/// Check that `requested` is an absolute path to an existing image file
/// inside `home`, and return its canonical path. Symlinks and `..` are
/// resolved before the containment check, and the containment check compares
/// path components, so `/home/u2` never counts as inside `/home/u`.
pub(super) fn image_in_home(requested: &str, home: &Path) -> Result<PathBuf, ApiError> {
    let requested = Path::new(requested);
    if !requested.is_absolute() {
        return Err(ApiError::invalid("wallpaper path must be absolute").with_fix(
            "pass the full path, for example ursinectl theming wallpaper_set path=/home/<you>/pictures/a.png",
        ));
    }
    // The daemon resolves paths as root, so a path outside home is refused
    // before any file system access, and a missing file and a symlink leading
    // out of home answer the same error without the resolved path: neither
    // may tell the caller what exists where they cannot read.
    let not_in_home = || {
        ApiError::invalid(format!(
            "wallpaper {} is not an existing file inside the home folder",
            requested.display()
        ))
        .with_fix("copy the image into your home folder and pass that path")
    };
    let lexically_inside = requested.starts_with(home)
        && !requested
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir));
    if !lexically_inside {
        return Err(not_in_home());
    }
    let canonical = std::fs::canonicalize(requested).map_err(|_| not_in_home())?;
    let home = std::fs::canonicalize(home)
        .map_err(|e| ApiError::internal(format!("resolve home folder: {e}")))?;
    if !canonical.starts_with(&home) {
        return Err(not_in_home());
    }
    let is_file = std::fs::metadata(&canonical).is_ok_and(|m| m.is_file());
    if !is_file {
        return Err(ApiError::invalid(format!(
            "wallpaper {} is not a regular file",
            canonical.display()
        ))
        .with_fix("pass the path of an image file, not a folder"));
    }
    let extension = canonical
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if !extension
        .as_deref()
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e))
    {
        return Err(ApiError::invalid(format!(
            "wallpaper {} is not an image",
            canonical.display()
        ))
        .with_fix("use a png, jpg, jpeg, webp, gif or bmp file"));
    }
    Ok(canonical)
}

/// Accept only the fit modes Wayle knows.
pub(super) fn validate_fit(fit: &str) -> Result<(), ApiError> {
    if FIT_MODES.contains(&fit) {
        Ok(())
    } else {
        Err(ApiError::invalid(format!("unknown fit mode {fit}"))
            .with_fix("use one of fill, fit, center, tile, stretch"))
    }
}

/// Accept an output name of 1 to 64 characters from `[A-Za-z0-9._-]`.
pub(super) fn validate_monitor(monitor: &str) -> Result<(), ApiError> {
    let well_formed = (1..=64).contains(&monitor.len())
        && monitor
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if well_formed {
        Ok(())
    } else {
        Err(
            ApiError::invalid(format!("invalid monitor name {monitor:?}"))
                .with_fix("use the output name, for example DP-1 or eDP-1"),
        )
    }
}

/// Pick the session variables out of a NUL-separated `environ` dump of the
/// running Wayle process. `None` when the bus address or the runtime folder
/// is missing: without them the command line cannot reach the shell.
pub(super) fn session_env(environ: &[u8]) -> Option<Vec<String>> {
    let entries: Vec<&[u8]> = environ.split(|b| *b == 0).collect();
    let mut picked = Vec::new();
    for name in SESSION_VARIABLES {
        let prefix = format!("{name}=");
        let value = entries
            .iter()
            .find_map(|entry| entry.strip_prefix(prefix.as_bytes()));
        match value {
            Some(value) => picked.push(format!("{name}={}", String::from_utf8_lossy(value))),
            None if name == "WAYLAND_DISPLAY" => {}
            None => return None,
        }
    }
    Some(picked)
}

/// Set the wallpaper for `user` and report whether Wayle's matugen palette
/// reads back (the same reader `theme_get` uses). Validation runs before any
/// process starts; the command runs only when a Wayle shell of the user is up.
pub(super) async fn set(
    user: &str,
    home: &Path,
    uid: u32,
    path: &str,
    fit: Option<&str>,
    monitor: Option<&str>,
) -> Result<serde_json::Value, ApiError> {
    if let Some(fit) = fit {
        validate_fit(fit)?;
    }
    if let Some(monitor) = monitor {
        validate_monitor(monitor)?;
    }
    let image = image_in_home(path, home)?;
    let image = image.to_str().ok_or_else(|| {
        ApiError::invalid("wallpaper path is not valid UTF-8")
            .with_fix("rename the image to a name made of UTF-8 characters")
    })?;
    let unavailable = || {
        ApiError::unavailable(
            format!("no running Wayle shell for {user}"),
            "log in to the desktop first",
        )
    };
    let process = wayle_process(uid).ok_or_else(unavailable)?;
    // The environment of the running shell carries the session bus address
    // and the runtime folder; `su -l` would drop them, so `env` sets them.
    let environ = std::fs::read(process.join("environ")).unwrap_or_default();
    let env = session_env(&environ).ok_or_else(unavailable)?;
    let argv = command_argv(&env, image, fit, monitor);
    exec::run_as_user_argv(user, "env", &argv, SET_TIMEOUT).await?;
    let palette_ready = snapshot_for(ThemeSource::Wayle, home).is_ok();
    Ok(serde_json::json!({ "palette_ready": palette_ready }))
}

/// Argument vector for the session user: `env` sets the session variables,
/// then `wayle wallpaper set <path> [--fit <fit>] [--monitor <monitor>]`.
/// Every element is one argv entry, never a shell string.
pub(super) fn command_argv<'a>(
    env: &'a [String],
    path: &'a str,
    fit: Option<&'a str>,
    monitor: Option<&'a str>,
) -> Vec<&'a str> {
    let mut argv: Vec<&str> = env.iter().map(String::as_str).collect();
    argv.extend(["wayle", "wallpaper", "set", path]);
    if let Some(fit) = fit {
        argv.extend(["--fit", fit]);
    }
    if let Some(monitor) = monitor {
        argv.extend(["--monitor", monitor]);
    }
    argv
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)] // tests use the host temp dir
    use super::*;
    use std::fs;
    use ursine_api::ErrorCode;

    /// A fresh folder under the system temp folder holding `home/`. The name
    /// keeps parallel tests apart; the caller removes it.
    fn fixture(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("ursine-wallpaper-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home/pictures")).unwrap();
        root
    }

    fn assert_invalid<T: std::fmt::Debug>(result: Result<T, ApiError>) {
        let error = result.expect_err("request must be refused");
        assert_eq!(error.code, ErrorCode::Invalid, "{}", error.message);
        assert!(error.fix.is_some(), "a refusal names its fix");
    }

    #[test]
    fn accepts_image_inside_home_with_any_extension_case() {
        let root = fixture("accepts");
        let home = root.join("home");
        fs::write(home.join("pictures/a.PNG"), b"x").unwrap();
        let found = image_in_home(home.join("pictures/a.PNG").to_str().unwrap(), &home).unwrap();
        assert!(found.ends_with("pictures/a.PNG"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_symlink_that_escapes_home() {
        let root = fixture("symlink");
        let home = root.join("home");
        fs::create_dir_all(root.join("outside")).unwrap();
        fs::write(root.join("outside/secret.png"), b"x").unwrap();
        std::os::unix::fs::symlink(
            root.join("outside/secret.png"),
            home.join("pictures/link.png"),
        )
        .unwrap();
        let requested = home.join("pictures/link.png");
        assert_invalid(image_in_home(requested.to_str().unwrap(), &home));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_file_and_escaping_link_give_the_same_error() {
        let root = fixture("oracle");
        let home = root.join("home");
        fs::create_dir_all(root.join("outside")).unwrap();
        fs::write(root.join("outside/secret.png"), b"x").unwrap();
        std::os::unix::fs::symlink(root.join("outside/secret.png"), home.join("pictures/e.png"))
            .unwrap();
        std::os::unix::fs::symlink(root.join("outside/absent.png"), home.join("pictures/m.png"))
            .unwrap();
        let message = |name: &str| {
            let path = home.join("pictures").join(name);
            let error = image_in_home(path.to_str().unwrap(), &home).unwrap_err();
            assert!(!error.message.contains("outside/"), "{}", error.message);
            error.message.replace(name, "")
        };
        assert_eq!(message("e.png"), message("m.png"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_dot_dot_escape_from_home() {
        let root = fixture("dotdot");
        let home = root.join("home");
        fs::create_dir_all(root.join("outside")).unwrap();
        fs::write(root.join("outside/secret.png"), b"x").unwrap();
        let requested = format!("{}/../outside/secret.png", home.display());
        assert_invalid(image_in_home(&requested, &home));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_sibling_whose_name_only_starts_with_home() {
        let root = fixture("sibling");
        let home = root.join("home");
        fs::create_dir_all(root.join("home2")).unwrap();
        fs::write(root.join("home2/a.png"), b"x").unwrap();
        let requested = root.join("home2/a.png");
        assert_invalid(image_in_home(requested.to_str().unwrap(), &home));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_directory_named_like_an_image() {
        let root = fixture("directory");
        let home = root.join("home");
        fs::create_dir_all(home.join("pictures/dir.png")).unwrap();
        let requested = home.join("pictures/dir.png");
        assert_invalid(image_in_home(requested.to_str().unwrap(), &home));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_non_image_extension() {
        let root = fixture("text");
        let home = root.join("home");
        fs::write(home.join("pictures/notes.txt"), b"x").unwrap();
        let requested = home.join("pictures/notes.txt");
        assert_invalid(image_in_home(requested.to_str().unwrap(), &home));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn refuses_relative_and_missing_paths() {
        let root = fixture("missing");
        let home = root.join("home");
        assert_invalid(image_in_home("pictures/a.png", &home));
        let missing = home.join("pictures/none.png");
        assert_invalid(image_in_home(missing.to_str().unwrap(), &home));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn accepts_only_wayle_fit_modes() {
        for fit in ["fill", "fit", "center", "tile", "stretch"] {
            assert!(validate_fit(fit).is_ok(), "{fit} is a Wayle fit mode");
        }
        assert_invalid(validate_fit("Fill"));
        assert_invalid(validate_fit("zoom"));
        assert_invalid(validate_fit("fill --monitor x"));
    }

    #[test]
    fn accepts_monitor_names_within_the_pattern() {
        assert!(validate_monitor("DP-1").is_ok());
        assert!(validate_monitor("eDP-1.2_x").is_ok());
        assert!(validate_monitor(&"a".repeat(64)).is_ok());
        assert_invalid(validate_monitor(""));
        assert_invalid(validate_monitor(&"a".repeat(65)));
        assert_invalid(validate_monitor("a b"));
        assert_invalid(validate_monitor("a;rm"));
        assert_invalid(validate_monitor("a'b"));
    }

    #[test]
    fn session_env_picks_the_session_variables_only() {
        let environ = b"PATH=/usr/bin\0DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus,guid=ab=\0HOME=/home/u\0XDG_RUNTIME_DIR=/run/user/1000\0WAYLAND_DISPLAY=wayland-1\0\0";
        assert_eq!(
            session_env(environ),
            Some(vec![
                "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus,guid=ab=".to_string(),
                "XDG_RUNTIME_DIR=/run/user/1000".to_string(),
                "WAYLAND_DISPLAY=wayland-1".to_string(),
            ])
        );
    }

    #[test]
    fn session_env_needs_bus_and_runtime_folder() {
        assert_eq!(
            session_env(b"HOME=/home/u\0XDG_RUNTIME_DIR=/run/user/1000\0"),
            None
        );
        assert_eq!(
            session_env(b"DBUS_SESSION_BUS_ADDRESS=unix:x\0XDG_RUNTIME_DIR=/run/user/1000\0"),
            Some(vec![
                "DBUS_SESSION_BUS_ADDRESS=unix:x".to_string(),
                "XDG_RUNTIME_DIR=/run/user/1000".to_string(),
            ])
        );
    }

    #[test]
    fn command_argv_is_env_then_wayle_set() {
        let env = vec!["XDG_RUNTIME_DIR=/run/user/1000".to_string()];
        assert_eq!(
            command_argv(&env, "/home/u/a.png", Some("fill"), Some("DP-1")),
            [
                "XDG_RUNTIME_DIR=/run/user/1000",
                "wayle",
                "wallpaper",
                "set",
                "/home/u/a.png",
                "--fit",
                "fill",
                "--monitor",
                "DP-1",
            ]
        );
        assert_eq!(
            command_argv(&env, "/home/u/a.png", None, None),
            [
                "XDG_RUNTIME_DIR=/run/user/1000",
                "wayle",
                "wallpaper",
                "set",
                "/home/u/a.png"
            ]
        );
    }
}
