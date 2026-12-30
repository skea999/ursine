//! Propagation writers: one pass over every target, each result reported.

use std::path::{Path, PathBuf};

use ursine_api::{
    ApiError, ApplyOutcome, TargetResult, TargetStatus, ThemeApplyReport, ThemeSnapshot,
    ThemingTarget,
};

use super::apps;
use super::color::{contrast_on, mix, without_alpha};
use super::cosmic;
use super::write::{
    give_away, merge_filesystems, merge_ini, mkdir_owned, read_or_empty, write_owned,
};
use super::{select_source, snapshot_for, target_statuses};

/// Marker line: files we own carry it so a hand-edited file is never stomped.
pub(super) const MARKER: &str = "# Written by Ursine (uniform theming, SPEC-theming)";

/// CSS files need a real `/* … */` comment: a leading `#` line is parsed as
/// an id selector and GTK discards the whole stylesheet (verified on the VM).
pub(super) const CSS_MARKER: &str = "/* Written by Ursine (uniform theming, SPEC-theming) */";
pub(super) const BEGIN: &str = "#ursine-theme begin";
pub(super) const END: &str = "#ursine-theme end";

pub(super) fn run_blocking(
    home: &Path,
    uid: u32,
    gid: u32,
    show_minimize: bool,
    copies: usize,
) -> Result<ThemeApplyReport, ApiError> {
    let source = select_source(home, uid).ok_or_else(|| {
        ApiError::unavailable(
            "no supported desktop shell config (Wayle or DankMaterialShell)",
            "install wayle or DankMaterialShell and sign in once",
        )
    })?;
    let snapshot = snapshot_for(source, home)?;
    let statuses = target_statuses(home);
    let mut results = Vec::with_capacity(statuses.len());
    for status in &statuses {
        results.push(write_target(
            status,
            home,
            uid,
            gid,
            show_minimize,
            &snapshot,
            &statuses,
            copies,
        ));
    }
    Ok(ThemeApplyReport { results })
}

/// What one writer did: `Wrote` (files changed) or `Kept` (nothing touched —
/// foreign content preserved, tool absent, or derivation-only target).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Applied {
    Wrote(String),
    Kept(String),
}

#[allow(clippy::too_many_arguments)] // one routing helper per target
fn write_target(
    status: &TargetStatus,
    home: &Path,
    uid: u32,
    gid: u32,
    show_minimize: bool,
    snap: &ThemeSnapshot,
    statuses: &[TargetStatus],
    copies: usize,
) -> TargetResult {
    let target = status.target;
    if !status.available {
        return TargetResult {
            target,
            outcome: ApplyOutcome::Skipped,
            detail: status.detail.clone(),
        };
    }
    let outcome = match target {
        ThemingTarget::Gtk3 => gtk_settings(home, uid, gid, show_minimize, snap, "gtk-3.0", copies),
        ThemingTarget::Gtk4 => gtk_settings(home, uid, gid, show_minimize, snap, "gtk-4.0", copies),
        ThemingTarget::Gtk2 => gtk2(home, uid, gid, snap, copies),
        ThemingTarget::Qt5 => qtct(home, uid, gid, snap, "qt5ct", copies),
        ThemingTarget::Qt6 => qtct(home, uid, gid, snap, "qt6ct", copies),
        ThemingTarget::Kde => kde(home, uid, gid, show_minimize, snap, copies),
        ThemingTarget::Flatpak => flatpak(home, uid, gid, copies),
        ThemingTarget::Cosmic => return cosmic::run(home, uid, gid, snap, copies),
        ThemingTarget::Environment => environment(home, uid, gid, snap, statuses, copies),
        ThemingTarget::Portal => Ok(Applied::Kept(
            "settings portal derives color/font from the GTK/Qt/KDE layers".to_string(),
        )),
        ThemingTarget::Electron
        | ThemingTarget::Firefox
        | ThemingTarget::Vscodium
        | ThemingTarget::Alacritty
        | ThemingTarget::Kitty
        | ThemingTarget::Ghostty
        | ThemingTarget::Foot
        | ThemingTarget::Wezterm
        | ThemingTarget::Cava
        | ThemingTarget::Galculator => apps::write_target(target, home, uid, gid, snap, copies),
    };
    match outcome {
        Ok(Applied::Wrote(detail)) => TargetResult {
            target,
            outcome: ApplyOutcome::Written,
            detail: Some(detail),
        },
        Ok(Applied::Kept(detail)) => TargetResult {
            target,
            outcome: ApplyOutcome::Skipped,
            detail: Some(detail),
        },
        Err(error) => TargetResult {
            target,
            outcome: ApplyOutcome::Failed,
            detail: Some(error.message),
        },
    }
}

/// Every config-directory target starts the same way: resolve
/// `~/.config/<dir>` and create it owned by the user.
fn config_dir(home: &Path, dir_name: &str, uid: u32, gid: u32) -> Result<PathBuf, ApiError> {
    let dir = home.join(".config").join(dir_name);
    mkdir_owned(home, &dir, uid, gid)?;
    Ok(dir)
}

/// GTK3/GTK4: `settings.ini` (theme/font/icon/cursor) + colors CSS.
/// An existing `gtk.css` without our marker (shell or hand-written) is never
/// clobbered — no matter which source won.
#[allow(clippy::too_many_arguments)] // follows the shared target signature
fn gtk_settings(
    home: &Path,
    uid: u32,
    gid: u32,
    show_minimize: bool,
    snap: &ThemeSnapshot,
    dir_name: &str,
    copies: usize,
) -> Result<Applied, ApiError> {
    let dir = config_dir(home, dir_name, uid, gid)?;

    // adw-gtk3-dark is the complete GTK3 theme present on FeralOS-like
    // systems and it consumes the window_*/accent_* names our css overrides
    // (verified: without it GTK3 falls back to an unstyled stock look and
    // Adwaita's GTK3 files are not even shipped).
    let gtk3_theme =
        if dir_name == "gtk-3.0" && Path::new("/usr/share/themes/adw-gtk3-dark/gtk-3.0").is_dir() {
            "adw-gtk3-dark"
        } else {
            "Adwaita"
        };
    let mut updates: Vec<(&str, String)> = vec![
        ("gtk-theme-name", gtk3_theme.to_string()),
        // Classic set for every app, GNOME/libadwaita included (SPEC:
        // native three-button baseline). Colon = empty left side, buttons
        // right-aligned like every other stack; minimize is the GUI toggle.
        (
            "gtk-decoration-layout",
            if show_minimize {
                ":minimize,maximize,close".to_string()
            } else {
                ":maximize,close".to_string()
            },
        ),
    ];
    // Empty family = "leave fonts as configured" (Wayle exposes none).
    if !snap.fonts.ui.is_empty() {
        let font = format!("{} {}", snap.fonts.ui, font_point(snap.fonts.scale));
        updates.push(("gtk-font-name", font));
    }
    if let Some(icon) = &snap.icon_theme {
        updates.push(("gtk-icon-theme-name", icon.clone()));
    }
    if let Some(cursor) = &snap.cursor {
        updates.push(("gtk-cursor-theme-name", cursor.name.clone()));
        updates.push(("gtk-cursor-size", cursor.size.to_string()));
    }
    let updates: Vec<(&str, &str)> = updates.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let ini_path = dir.join("settings.ini");
    let merged = merge_ini(&read_or_empty(&ini_path), "Settings", &updates);
    write_owned(home, &ini_path, merged.as_bytes(), uid, gid, copies)?;

    let css_path = dir.join("gtk.css");
    let gtk4 = dir_name == "gtk-4.0";
    // Always write a self-contained palette. Shell files such as DMS's
    // dank-colors.css are read only for the snapshot and never imported: an
    // imported palette can omit tokens (accent_color, success/warning,
    // backdrop/shade colors) and change independently of the snapshot.
    let css_body = gtk_css(snap, gtk4);
    write_owned(home, &css_path, css_body.as_bytes(), uid, gid, copies)?;
    give_away(&css_path, uid, gid).ok();
    Ok(Applied::Wrote("settings.ini + gtk.css written".to_string()))
}

/// Point size for propagated fonts: scaled 11pt, clamped to sane bounds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped 6..=32
fn font_point(scale: f64) -> u32 {
    (11.0 * scale).round().clamp(6.0, 32.0) as u32
}

/// Generated CSS: the complete palette for GTK3/GTK4 applications (all
/// libadwaita named colors + GTK3 legacy aliases) plus the uniform
/// window-control restyle (`gtk4` selects the `windowcontrols` element, GTK3
/// the `.titlebutton` classes).
fn gtk_css(snap: &ThemeSnapshot, gtk4: bool) -> String {
    let dark_word = if snap.dark { "dark" } else { "light" };
    let mut lines = vec![
        CSS_MARKER.to_string(),
        format!("/* Palette source: {} */", snap.source.as_str()),
    ];
    lines.extend(
        gtk_palette_tokens(snap)
            .into_iter()
            .map(|(name, value)| format!("@define-color {name} {value};")),
    );
    lines.push(format!(":root {{ color-scheme: {dark_word}; }}"));
    lines.extend(control_rules(gtk4));
    format!("{}\n", lines.join("\n"))
}

/// Every named color GTK3/libadwaita applications read. The palette is
/// self-contained so apps never fall back to theme defaults for a missing
/// token when the shell palette changes or leaves tokens out.
fn gtk_palette_tokens(snap: &ThemeSnapshot) -> Vec<(&'static str, String)> {
    let c = &snap.colors;
    let on_primary = contrast_on(&c.primary);
    let on_error = contrast_on(&c.error);
    let on_success = contrast_on(&c.success);
    let on_warning = contrast_on(&c.warning);
    let muted = mix(&c.background, &c.foreground, 0.55);
    let shade = if snap.dark {
        "rgba(0, 0, 6, 0.25)"
    } else {
        "rgba(0, 0, 6, 0.07)"
    };
    let headerbar_shade = if snap.dark {
        "rgba(0, 0, 6, 0.36)"
    } else {
        "rgba(0, 0, 6, 0.12)"
    };
    let headerbar_darker_shade = if snap.dark {
        "rgba(0, 0, 12, 0.9)"
    } else {
        "rgba(0, 0, 6, 0.12)"
    };
    let card_shade = if snap.dark {
        "rgba(0, 0, 6, 0.36)"
    } else {
        "rgba(0, 0, 6, 0.07)"
    };
    let scrollbar_outline = if snap.dark {
        "rgba(0, 0, 12, 0.95)"
    } else {
        "#ffffff"
    };
    vec![
        ("accent_color", c.primary.clone()),
        ("accent_bg_color", c.primary.clone()),
        ("accent_fg_color", on_primary.clone()),
        ("destructive_color", c.error.clone()),
        ("destructive_bg_color", c.error.clone()),
        ("destructive_fg_color", on_error.clone()),
        ("success_color", c.success.clone()),
        ("success_bg_color", c.success.clone()),
        ("success_fg_color", on_success),
        ("warning_color", c.warning.clone()),
        ("warning_bg_color", c.warning.clone()),
        ("warning_fg_color", on_warning),
        ("error_color", c.error.clone()),
        ("error_bg_color", c.error.clone()),
        ("error_fg_color", on_error),
        ("window_bg_color", c.background.clone()),
        ("window_fg_color", c.foreground.clone()),
        ("view_bg_color", c.surface.clone()),
        ("view_fg_color", c.foreground.clone()),
        ("headerbar_bg_color", c.background.clone()),
        ("headerbar_fg_color", c.foreground.clone()),
        ("headerbar_border_color", c.outline.clone()),
        ("headerbar_backdrop_color", c.background.clone()),
        ("headerbar_shade_color", headerbar_shade.to_string()),
        (
            "headerbar_darker_shade_color",
            headerbar_darker_shade.to_string(),
        ),
        ("sidebar_bg_color", c.surface.clone()),
        ("sidebar_fg_color", c.foreground.clone()),
        ("sidebar_backdrop_color", c.surface.clone()),
        ("sidebar_shade_color", shade.to_string()),
        ("sidebar_border_color", c.outline.clone()),
        ("secondary_sidebar_bg_color", c.background.clone()),
        ("secondary_sidebar_fg_color", c.foreground.clone()),
        ("secondary_sidebar_backdrop_color", c.background.clone()),
        ("secondary_sidebar_shade_color", shade.to_string()),
        ("secondary_sidebar_border_color", c.outline.clone()),
        ("card_bg_color", c.surface.clone()),
        ("card_fg_color", c.foreground.clone()),
        ("card_shade_color", card_shade.to_string()),
        ("dialog_bg_color", c.surface.clone()),
        ("dialog_fg_color", c.foreground.clone()),
        ("popover_bg_color", c.surface.clone()),
        ("popover_fg_color", c.foreground.clone()),
        ("popover_shade_color", shade.to_string()),
        ("thumbnail_bg_color", c.surface.clone()),
        ("thumbnail_fg_color", c.foreground.clone()),
        ("overview_bg_color", c.surface.clone()),
        ("overview_fg_color", c.foreground.clone()),
        ("shade_color", shade.to_string()),
        ("scrollbar_outline_color", scrollbar_outline.to_string()),
        ("theme_bg_color", c.background.clone()),
        ("theme_fg_color", c.foreground.clone()),
        ("theme_base_color", c.surface.clone()),
        ("theme_text_color", c.foreground.clone()),
        ("theme_selected_bg_color", c.primary.clone()),
        ("theme_selected_fg_color", on_primary),
        ("theme_unfocused_bg_color", c.background.clone()),
        ("theme_unfocused_fg_color", muted.clone()),
        ("theme_unfocused_base_color", c.surface.clone()),
        ("theme_unfocused_text_color", muted.clone()),
        ("theme_unfocused_selected_bg_color", c.outline.clone()),
        ("theme_unfocused_selected_fg_color", c.foreground.clone()),
        ("borders", c.outline.clone()),
        ("unfocused_borders", c.outline.clone()),
        ("insensitive_bg_color", c.background.clone()),
        ("insensitive_fg_color", muted.clone()),
        ("insensitive_base_color", c.surface.clone()),
        ("unfocused_insensitive_color", muted.clone()),
        ("content_view_bg", c.surface.clone()),
        ("text_view_bg", c.surface.clone()),
        ("panel_bg_color", c.background.clone()),
        ("panel_fg_color", c.foreground.clone()),
        ("link_color", c.primary.clone()),
        ("link_visited_color", mix(&c.primary, &c.secondary, 0.5)),
        ("wm_bg_a", c.background.clone()),
        ("wm_bg_b", mix(&c.background, &c.foreground, 0.06)),
        ("wm_border", c.outline.clone()),
        ("wm_borders_edge", mix(&c.background, &c.foreground, 0.5)),
        ("wm_title", c.foreground.clone()),
        ("wm_unfocused_title", muted),
        ("wm_unfocused_border", c.outline.clone()),
        ("wm_highlight", c.primary.clone()),
        ("wm_shadow", shade.to_string()),
        (
            "wm_button_hover_color_a",
            mix(&c.background, &c.foreground, 0.12),
        ),
        (
            "wm_button_hover_color_b",
            mix(&c.background, &c.foreground, 0.16),
        ),
        (
            "wm_button_active_color_a",
            mix(&c.background, &c.foreground, 0.2),
        ),
        (
            "wm_button_active_color_b",
            mix(&c.background, &c.foreground, 0.26),
        ),
        (
            "wm_button_active_color_c",
            mix(&c.background, &c.foreground, 0.32),
        ),
    ]
}

/// Uniform window-control restyle (shared by generated and wrapper CSS).
fn control_rules(gtk4: bool) -> Vec<String> {
    let mut lines =
        vec!["/* Uniform window controls: same size, radius and palette alpha */".to_string()];
    let controls = [
        "  min-width: 24px;",
        "  min-height: 24px;",
        "  padding: 4px;",
        "  border-radius: 999px;",
        "  color: @window_fg_color;",
        "  background-color: alpha(@window_fg_color, 0.10);",
    ];
    let states = [
        (":hover", "background-color: alpha(@window_fg_color, 0.20);"),
        (
            ":active",
            "background-color: alpha(@window_fg_color, 0.30);",
        ),
    ];
    if gtk4 {
        lines.push("windowcontrols > button {".to_string());
        lines.extend(controls.iter().map(ToString::to_string));
        lines.push("}".to_string());
        for (state, body) in states {
            lines.push(format!("windowcontrols > button{state} {{"));
            lines.push(format!("  {body}"));
            lines.push("}".to_string());
        }
    } else {
        lines.push(".titlebar .titlebutton, headerbar .titlebutton {".to_string());
        lines.extend(controls.iter().map(ToString::to_string));
        lines.push("}".to_string());
        for (state, body) in states {
            lines.push(format!(".titlebar .titlebutton{state} {{"));
            lines.push(format!("  {body}"));
            lines.push("}".to_string());
        }
    }
    lines
}

/// GTK2: one color-scheme line (guarded by our marker so hand-edited
/// `.gtkrc-2.0` files are preserved).
fn gtk2(
    home: &Path,
    uid: u32,
    gid: u32,
    snap: &ThemeSnapshot,
    copies: usize,
) -> Result<Applied, ApiError> {
    let path = home.join(".gtkrc-2.0");
    let existing = read_or_empty(&path);
    if !existing.is_empty() && !existing.contains(MARKER) {
        return Ok(Applied::Kept(
            "custom ~/.gtkrc-2.0 preserved (no marker)".to_string(),
        ));
    }
    let c = &snap.colors;
    let on_primary = contrast_on(&c.primary);
    let body = format!(
        "{MARKER}\ngtk-color-scheme = \"bg:{bg}:fg:{fg}:base:{surface}:text:{fg}:selected_bg:{primary}:selected_fg:{on_primary}\"\n",
        bg = c.background,
        fg = c.foreground,
        surface = c.surface,
        primary = c.primary,
    );
    let content = format!("# Ursine uniform theme ({})\n{body}", snap.source.as_str());
    write_owned(home, &path, content.as_bytes(), uid, gid, copies)?;
    Ok(Applied::Wrote(".gtkrc-2.0 written".to_string()))
}

/// qt5ct/qt6ct: scheme file + `color_scheme=` selection.
fn qtct(
    home: &Path,
    uid: u32,
    gid: u32,
    snap: &ThemeSnapshot,
    dir_name: &str,
    copies: usize,
) -> Result<Applied, ApiError> {
    let dir = config_dir(home, dir_name, uid, gid)?;
    let scheme = format!("ursine-{}", snap.source.as_str());
    let colors_path = dir.join("colors").join(format!("{scheme}.conf"));
    let colors_dir = colors_path
        .parent()
        .ok_or_else(|| ApiError::internal("qtct colors path has no parent"))?;
    mkdir_owned(home, colors_dir, uid, gid)?;
    write_owned(
        home,
        &colors_path,
        qtct_colors(snap).as_bytes(),
        uid,
        gid,
        copies,
    )?;

    let conf_path = dir.join(format!("{dir_name}.conf"));
    // Never reset an icon selection the snapshot does not carry.
    let mut updates: Vec<(&str, &str)> = vec![("color_scheme", scheme.as_str())];
    if let Some(icon) = snap.icon_theme.as_deref() {
        updates.push(("icon", icon));
    }
    let merged = merge_ini(&read_or_empty(&conf_path), "Appearance", &updates);
    write_owned(home, &conf_path, merged.as_bytes(), uid, gid, copies)?;
    Ok(Applied::Wrote(format!(
        "{dir_name}: colors/{scheme}.conf selected (qtct palette best-effort)"
    )))
}

/// qtct positional palette (`QPalette` role order, best-effort mapping).
fn qtct_colors(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let bg = c.background.as_str();
    let fg = c.foreground.as_str();
    let roles: Vec<String> = vec![
        fg.to_string(),           // WindowText
        bg.to_string(),           // Window
        c.surface.clone(),        // Base
        mix(&c.surface, bg, 0.5), // AlternateBase
        c.surface.clone(),        // ToolTipBase
        fg.to_string(),           // ToolTipText
        fg.to_string(),           // Text
        bg.to_string(),           // Button
        contrast_on(bg),          // BrightText
        mix(bg, fg, 0.15),        // Light
        mix(bg, fg, 0.08),        // Midlight
        mix(bg, fg, 0.35),        // Dark
        mix(bg, fg, 0.25),        // Mid
        mix(bg, fg, 0.5),         // Shadow
        c.primary.clone(),        // Highlight
        contrast_on(&c.primary),  // HighlightedText
        c.primary.clone(),        // Link
        mix(&c.primary, fg, 0.4), // LinkVisited
        fg.to_string(),           // LinkOverrideText
        fg.to_string(),           // ButtonText
        mix(fg, bg, 0.5),         // PlaceholderText
        mix(bg, fg, 0.02),        // AlternateBase (alt slot)
        fg.to_string(),           // (extra) text
        bg.to_string(),           // (extra) window
        mix(bg, fg, 0.4),         // (extra) disabled body
        fg.to_string(),           // (extra) disabled text
    ];
    let list = roles.join(", ");
    format!(
        "[ColorScheme]\nColorSchemeName=ursine-{}\nactive_colors={list}\ninactive_colors={list}\ndisabled_colors={list}\n",
        snap.source.as_str()
    )
}

/// KDE: write our `.colors` scheme and select it in `kdeglobals` (merged).
fn kde(
    home: &Path,
    uid: u32,
    gid: u32,
    show_minimize: bool,
    snap: &ThemeSnapshot,
    copies: usize,
) -> Result<Applied, ApiError> {
    let scheme = format!("ursine-{}", snap.source.as_str());
    let colors_dir = home.join(".local/share/color-schemes");
    mkdir_owned(home, &colors_dir, uid, gid)?;
    write_owned(
        home,
        &colors_dir.join(format!("{scheme}.colors")),
        kde_colors(snap, &scheme).as_bytes(),
        uid,
        gid,
        copies,
    )?;

    let globals = home.join(".config/kdeglobals");
    let existing = read_or_empty(&globals);
    let mut merged = replace_section_value(&existing, "General", "ColorScheme", &scheme);
    // Classic set on kwin titlebars (KDecoration letters: I=minimize,
    // A=maximize, X=close); left side emptied for right-aligned uniformity.
    merged = replace_section_value(&merged, "WM", "ButtonsOnLeft", "");
    let right_buttons = if show_minimize { "IAX" } else { "AX" };
    merged = replace_section_value(&merged, "WM", "ButtonsOnRight", right_buttons);
    if let Some(icon) = &snap.icon_theme {
        merged = replace_section_value(&merged, "Icons", "Theme", icon);
    }
    if let Some(cursor) = &snap.cursor {
        merged = replace_section_value(&merged, "Mouse", "cursorTheme", &cursor.name);
        merged = replace_section_value(&merged, "Mouse", "cursorSize", &cursor.size.to_string());
    }
    // Empty family = leave the configured font alone (Wayle).
    if !snap.fonts.ui.is_empty() {
        let font = format!(
            "{},{},-1,50,0,0,0,0,0",
            snap.fonts.ui,
            font_point(snap.fonts.scale)
        );
        merged = replace_section_value(&merged, "General", "Font", &font);
    }
    write_owned(home, &globals, merged.as_bytes(), uid, gid, copies)?;
    Ok(Applied::Wrote(format!(
        "kdeglobals + color-schemes/{scheme}.colors"
    )))
}

/// ARGB decimal (`#rrggbb` → `0xAARRGGBB`) for KDE color files.
fn argb(hex: &str) -> u64 {
    let normalized = without_alpha(hex);
    let body = normalized.trim_start_matches('#');
    let v = u64::from_str_radix(body, 16).unwrap_or(0);
    (0xFF << 24) | v
}

fn kde_colors(snap: &ThemeSnapshot, scheme: &str) -> String {
    let c = &snap.colors;
    let section = |name: &str, color: &str, foreground: &str| -> String {
        format!(
            "[Colors:{name}]\nColor={}\nForeground={}\nAlternateBackground={}\nDecorationFocus={}\nDecorationHover={}\n",
            argb(color),
            argb(foreground),
            argb(&mix(color, foreground, 0.15)),
            argb(&c.primary),
            argb(&c.primary),
        )
    };
    format!(
        "[General]\nColorSchemeName={scheme}\nName={scheme}\nshadeSortColumn=true\n\n{}{}{}{}{}",
        section("Window", &c.background, &c.foreground),
        section("View", &c.surface, &c.foreground),
        section("Button", &c.background, &c.foreground),
        section("Selection", &c.primary, &contrast_on(&c.primary)),
        section("ToolTip", &c.surface, &c.foreground),
    )
}

/// Set `key=value` inside INI `section` (created when missing).
fn replace_section_value(existing: &str, section: &str, key: &str, value: &str) -> String {
    let header = format!("[{section}]");
    let updates = [(key, value)];
    if existing.contains(&header) {
        merge_ini(existing, section, &updates)
    } else {
        let mut text = existing.to_string();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        if !text.trim().is_empty() {
            text.push('\n');
        }
        text.push_str(&header);
        text.push('\n');
        text.push_str(key);
        text.push('=');
        text.push_str(value);
        text.push('\n');
        text
    }
}

/// Flatpak: read-only mounts of the host theme config into every sandbox.
fn flatpak(home: &Path, uid: u32, gid: u32, copies: usize) -> Result<Applied, ApiError> {
    let path = home.join(".local/share/flatpak/overrides/global");
    let parent = path
        .parent()
        .ok_or_else(|| ApiError::internal("flatpak override path has no parent"))?;
    mkdir_owned(home, parent, uid, gid)?;
    let existing = read_or_empty(&path);
    let merged = merge_flatpak_context(
        &existing,
        &[
            "xdg-config/gtk-3.0:ro",
            "xdg-config/gtk-4.0:ro",
            "xdg-config/qt5ct:ro",
            "xdg-config/qt6ct:ro",
        ],
    );
    write_owned(home, &path, merged.as_bytes(), uid, gid, copies)?;
    Ok(Applied::Wrote(
        "flatpak overrides/global: host theme dirs mounted ro".to_string(),
    ))
}

fn merge_flatpak_context(existing: &str, add: &[&str]) -> String {
    let header = "[Context]";
    let mut out: Vec<String> = Vec::new();
    let mut in_context = false;
    let mut merged = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_context && !merged {
                out.push(format!("filesystems={}", merge_filesystems("", add)));
                merged = true;
            }
            in_context = trimmed == header;
            out.push(line.to_string());
            continue;
        }
        if in_context && trimmed.starts_with("filesystems=") {
            let current = trimmed.trim_start_matches("filesystems=");
            out.push(format!("filesystems={}", merge_filesystems(current, add)));
            merged = true;
            continue;
        }
        out.push(line.to_string());
    }
    if in_context && !merged {
        out.push(format!("filesystems={}", merge_filesystems("", add)));
    }
    if !in_context && !merged {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(header.to_string());
        out.push(format!("filesystems={}", merge_filesystems("", add)));
    }
    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Session environment: cursor/icon/platform theme for every login.
fn environment(
    home: &Path,
    uid: u32,
    gid: u32,
    snap: &ThemeSnapshot,
    statuses: &[TargetStatus],
    copies: usize,
) -> Result<Applied, ApiError> {
    let dir = home.join(".config/environment.d");
    mkdir_owned(home, &dir, uid, gid)?;
    let available = |target: ThemingTarget| -> bool {
        statuses.iter().any(|s| s.target == target && s.available)
    };
    let mut lines = vec![MARKER.to_string()];
    if let Some(cursor) = &snap.cursor {
        lines.push(format!("XCURSOR_THEME={}", cursor.name));
        lines.push(format!("XCURSOR_SIZE={}", cursor.size));
    }
    if let Some(icon) = &snap.icon_theme {
        lines.push(format!("ICON_THEME={icon}"));
    }
    // Platform theme only where the tool exists; KDE apps read kdeglobals
    // themselves (no plugin guesswork).
    if available(ThemingTarget::Qt6) {
        lines.push("QT_QPA_PLATFORMTHEME=qt6ct".to_string());
    } else if available(ThemingTarget::Qt5) {
        lines.push("QT_QPA_PLATFORMTHEME=qt5ct".to_string());
    }
    let content = format!("{}\n", lines.join("\n"));
    write_owned(
        home,
        &dir.join("95-ursine-theme.conf"),
        content.as_bytes(),
        uid,
        gid,
        copies,
    )?;
    Ok(Applied::Wrote(
        "environment.d/95-ursine-theme.conf written (relogin to apply)".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)] // tests use the host temp dir
    use super::*;
    use ursine_api::ThemeSource;

    fn snapshot(source: ThemeSource) -> ThemeSnapshot {
        let mut snapshot: ThemeSnapshot = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/theme-snapshot.json"
        )))
        .expect("theme fixture parses");
        snapshot.source = source;
        snapshot.icon_theme = Some("Papirus".into());
        snapshot.cursor = Some(ursine_api::CursorTheme {
            name: "Bibata".into(),
            size: 24,
        });
        snapshot
    }

    fn wrote(applied: Applied) -> String {
        match applied {
            Applied::Wrote(detail) => detail,
            Applied::Kept(detail) => panic!("expected Wrote, got Kept: {detail}"),
        }
    }

    fn kept(applied: Applied) -> String {
        match applied {
            Applied::Kept(detail) => detail,
            Applied::Wrote(detail) => panic!("expected Kept, got Wrote: {detail}"),
        }
    }

    fn temp_home(tag: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("ursine-apply-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    #[test]
    fn gtk_settings_writes_ini_and_css_for_wayle_source() {
        let home = temp_home("gtk");
        let detail = wrote(
            gtk_settings(
                &home,
                0,
                0,
                true,
                &snapshot(ThemeSource::Wayle),
                "gtk-3.0",
                3,
            )
            .unwrap(),
        );
        assert!(detail.contains("gtk.css"));
        let ini = std::fs::read_to_string(home.join(".config/gtk-3.0/settings.ini")).unwrap();
        assert!(ini.contains("gtk-theme-name=Adwaita"));
        assert!(ini.contains("gtk-icon-theme-name=Papirus"));
        assert!(ini.contains("gtk-cursor-theme-name=Bibata"));
        assert!(ini.contains("gtk-cursor-size=24"));
        assert!(ini.contains("gtk-font-name=Inter Variable 11"));
        // Native three-button baseline (SPEC): classic trio, right side.
        assert!(ini.contains("gtk-decoration-layout=:minimize,maximize,close"));
        let css = std::fs::read_to_string(home.join(".config/gtk-3.0/gtk.css")).unwrap();
        assert!(css.contains("@define-color theme_bg_color #10140f;"));
        assert!(css.contains("@define-color window_bg_color #10140f;"));
        assert!(css.contains("color-scheme: dark;"));
        // GTK3 uniform restyle targets .titlebutton, not the GTK4 element.
        assert!(css.contains(".titlebar .titlebutton"));
        assert!(!css.contains("windowcontrols >"));
        // GTK4/libadwaita directory gets the element selector instead.
        wrote(
            gtk_settings(
                &home,
                0,
                0,
                true,
                &snapshot(ThemeSource::Wayle),
                "gtk-4.0",
                3,
            )
            .unwrap(),
        );
        let css4 = std::fs::read_to_string(home.join(".config/gtk-4.0/gtk.css")).unwrap();
        assert!(css4.contains("windowcontrols > button"));
        assert!(!css4.contains(".titlebar .titlebutton"));
        let ini4 = std::fs::read_to_string(home.join(".config/gtk-4.0/settings.ini")).unwrap();
        assert!(ini4.contains("gtk-decoration-layout=:minimize,maximize,close"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn gtk_css_generates_complete_palette_without_importing_shell_file() {
        let home = temp_home("gtk-dms");
        let dir = home.join(".config/gtk-3.0");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("dank-colors.css"),
            "@define-color window_bg_color #10140f;\n",
        )
        .unwrap();
        // DMS-style symlink pointing at its palette file.
        std::os::unix::fs::symlink("dank-colors.css", dir.join("gtk.css")).unwrap();
        let detail = wrote(
            gtk_settings(&home, 0, 0, true, &snapshot(ThemeSource::Dms), "gtk-3.0", 3).unwrap(),
        );
        assert!(detail.contains("gtk.css written"), "{detail}");
        // The shell file itself is never rewritten…
        assert_eq!(
            std::fs::read_to_string(dir.join("dank-colors.css")).unwrap(),
            "@define-color window_bg_color #10140f;\n"
        );
        // …while gtk.css becomes a self-contained Ursine palette, never an import.
        let css = std::fs::read_to_string(dir.join("gtk.css")).unwrap();
        assert!(css.contains(CSS_MARKER), "{css}");
        assert!(!css.contains("@import"), "{css}");
        assert!(!css.contains("dank-colors"), "{css}");
        assert!(css.contains(":root { color-scheme: dark; }"), "{css}");
        assert!(
            css.contains("@define-color theme_bg_color #10140f;"),
            "{css}"
        );
        assert!(css.contains("@define-color accent_color #4caf50;"), "{css}");
        for token in [
            "accent_color",
            "accent_bg_color",
            "accent_fg_color",
            "destructive_color",
            "destructive_bg_color",
            "destructive_fg_color",
            "success_color",
            "success_bg_color",
            "success_fg_color",
            "warning_color",
            "warning_bg_color",
            "warning_fg_color",
            "error_color",
            "error_bg_color",
            "error_fg_color",
            "window_bg_color",
            "window_fg_color",
            "view_bg_color",
            "view_fg_color",
            "headerbar_bg_color",
            "headerbar_fg_color",
            "headerbar_border_color",
            "headerbar_backdrop_color",
            "headerbar_shade_color",
            "headerbar_darker_shade_color",
            "sidebar_bg_color",
            "sidebar_fg_color",
            "sidebar_backdrop_color",
            "sidebar_shade_color",
            "sidebar_border_color",
            "secondary_sidebar_bg_color",
            "secondary_sidebar_fg_color",
            "secondary_sidebar_backdrop_color",
            "secondary_sidebar_shade_color",
            "secondary_sidebar_border_color",
            "card_bg_color",
            "card_fg_color",
            "card_shade_color",
            "dialog_bg_color",
            "dialog_fg_color",
            "popover_bg_color",
            "popover_fg_color",
            "popover_shade_color",
            "thumbnail_bg_color",
            "thumbnail_fg_color",
            "overview_bg_color",
            "overview_fg_color",
            "shade_color",
            "scrollbar_outline_color",
            "theme_bg_color",
            "theme_fg_color",
            "theme_base_color",
            "theme_text_color",
            "theme_selected_bg_color",
            "theme_selected_fg_color",
            "theme_unfocused_bg_color",
            "theme_unfocused_fg_color",
            "theme_unfocused_base_color",
            "theme_unfocused_text_color",
            "theme_unfocused_selected_bg_color",
            "theme_unfocused_selected_fg_color",
            "borders",
            "unfocused_borders",
            "insensitive_bg_color",
            "insensitive_fg_color",
            "insensitive_base_color",
            "unfocused_insensitive_color",
            "content_view_bg",
            "text_view_bg",
            "panel_bg_color",
            "panel_fg_color",
            "link_color",
            "link_visited_color",
            "wm_bg_a",
            "wm_bg_b",
            "wm_border",
            "wm_borders_edge",
            "wm_title",
            "wm_unfocused_title",
            "wm_unfocused_border",
            "wm_highlight",
            "wm_shadow",
            "wm_button_hover_color_a",
            "wm_button_hover_color_b",
            "wm_button_active_color_a",
            "wm_button_active_color_b",
            "wm_button_active_color_c",
        ] {
            let needle = format!("@define-color {token} ");
            assert_eq!(css.matches(&needle).count(), 1, "missing {token}:\n{css}");
        }
        assert!(css.contains(".titlebar .titlebutton"), "{css}");
        let ini = std::fs::read_to_string(home.join(".config/gtk-3.0/settings.ini")).unwrap();
        assert!(ini.contains("gtk-decoration-layout=:minimize,maximize,close"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn gtk2_preserves_hand_edited_rc() {
        let home = temp_home("gtk2");
        let path = home.join(".gtkrc-2.0");
        std::fs::write(&path, "my custom style\n").unwrap();
        let detail = kept(gtk2(&home, 0, 0, &snapshot(ThemeSource::Dms), 3).unwrap());
        assert!(detail.contains("preserved"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "my custom style\n");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn environment_writes_platform_theme_for_available_qtct_only() {
        let home = temp_home("env");
        let statuses = vec![
            TargetStatus::available(ThemingTarget::Qt6, "qt6ct"),
            TargetStatus::unavailable(ThemingTarget::Qt5, "missing"),
        ];
        environment(&home, 0, 0, &snapshot(ThemeSource::Dms), &statuses, 3).unwrap();
        let text = std::fs::read_to_string(home.join(".config/environment.d/95-ursine-theme.conf"))
            .unwrap();
        assert!(text.contains("QT_QPA_PLATFORMTHEME=qt6ct"));
        assert!(!text.contains("qt5ct"));
        assert!(text.contains("XCURSOR_THEME=Bibata"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn flatpak_merges_filesystems_and_is_idempotent() {
        let first = merge_flatpak_context("", &["xdg-config/gtk-3.0:ro"]);
        assert!(first.contains("[Context]"));
        assert!(first.contains("xdg-config/gtk-3.0:ro"));
        let second =
            merge_flatpak_context(&first, &["xdg-config/gtk-3.0:ro", "xdg-config/qt6ct:ro"]);
        assert_eq!(second.matches("xdg-config/gtk-3.0:ro").count(), 1);
        assert!(second.contains("xdg-config/qt6ct:ro"));
        // Foreign section preserved.
        let other = "[Context]\nshared=network\n\n[Session]\napps=foo\n";
        let merged = merge_flatpak_context(other, &["xdg-config/gtk-4.0:ro"]);
        assert!(merged.contains("apps=foo"));
        assert!(merged.contains("shared=network"));
        assert!(merged.contains("xdg-config/gtk-4.0:ro"));
    }

    #[test]
    fn kde_writes_scheme_and_selects_it_in_kdeglobals() {
        let home = temp_home("kde");
        std::fs::create_dir_all(home.join(".config")).unwrap();
        std::fs::write(
            home.join(".config/kdeglobals"),
            "[General]\nSomeKey=keep\n\n[Icons]\nTheme=OldIcon\n",
        )
        .unwrap();
        kde(&home, 0, 0, true, &snapshot(ThemeSource::Dms), 3).unwrap();
        let globals = std::fs::read_to_string(home.join(".config/kdeglobals")).unwrap();
        assert!(globals.contains("ColorScheme=ursine-dms"));
        // Native three-button baseline on kwin (I=minimize A=maximize X=close).
        let wm = globals
            .lines()
            .skip_while(|l| l.trim() != "[WM]")
            .skip(1) // consume the header itself
            .take_while(|l| !l.trim().starts_with('['))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(wm.contains("ButtonsOnLeft="), "{globals}");
        assert!(wm.contains("ButtonsOnRight=IAX"), "{globals}");
        assert!(globals.contains("SomeKey=keep"), "foreign key lost");
        assert!(globals.contains("Theme=Papirus"));
        let colors =
            std::fs::read_to_string(home.join(".local/share/color-schemes/ursine-dms.colors"))
                .unwrap();
        assert!(colors.contains("[Colors:Window]"));
        assert!(colors.contains("[Colors:Selection]"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn minimize_toggle_switches_layout_and_kde_buttons() {
        // Off: minimize dropped from GTK settings.ini and kwin letters.
        let home = temp_home("min-off");
        kde(&home, 0, 0, false, &snapshot(ThemeSource::Dms), 3).unwrap();
        let globals = std::fs::read_to_string(home.join(".config/kdeglobals")).unwrap();
        assert!(globals.contains("ButtonsOnRight=AX"), "{globals}");
        assert!(!globals.contains("IAX"), "{globals}");
        gtk_settings(
            &home,
            0,
            0,
            false,
            &snapshot(ThemeSource::Wayle),
            "gtk-3.0",
            3,
        )
        .unwrap();
        let ini = std::fs::read_to_string(home.join(".config/gtk-3.0/settings.ini")).unwrap();
        assert!(ini.contains("gtk-decoration-layout=:maximize,close"));
        assert!(!ini.contains("minimize"));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn portal_target_reports_derivation_not_a_write() {
        let status = TargetStatus::available(ThemingTarget::Portal, "portal");
        let result = write_target(
            &status,
            Path::new("/nonexistent"),
            0,
            0,
            true,
            &snapshot(ThemeSource::Dms),
            std::slice::from_ref(&status),
            3,
        );
        assert_eq!(result.outcome, ApplyOutcome::Skipped);
        assert!(result.detail.unwrap().contains("settings portal derives"));
    }

    #[test]
    fn unavailable_targets_are_skipped_with_detail() {
        let status = TargetStatus::unavailable(ThemingTarget::Kde, "KDE tools not installed");
        let result = write_target(
            &status,
            Path::new("."),
            0,
            0,
            true,
            &snapshot(ThemeSource::Dms),
            &[],
            3,
        );
        assert_eq!(result.outcome, ApplyOutcome::Skipped);
        assert_eq!(result.detail.as_deref(), Some("KDE tools not installed"));
    }

    #[test]
    fn qtct_writes_scheme_file_and_selection() {
        let home = temp_home("qtct");
        qtct(&home, 0, 0, &snapshot(ThemeSource::Dms), "qt5ct", 3).unwrap();
        let scheme = home.join(".config/qt5ct/colors/ursine-dms.conf");
        let text = std::fs::read_to_string(scheme).unwrap();
        let active = text
            .lines()
            .find(|l| l.starts_with("active_colors="))
            .unwrap();
        assert!(
            active.matches(',').count() >= 20,
            "palette too short: {active}"
        );
        let conf = std::fs::read_to_string(home.join(".config/qt5ct/qt5ct.conf")).unwrap();
        assert!(conf.contains("color_scheme=ursine-dms"));
        let _ = std::fs::remove_dir_all(&home);
    }
}
