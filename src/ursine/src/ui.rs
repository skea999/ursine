//! Shared screen chrome: responsive layout mode, title row and status lines.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::prelude::*;

/// Responsive layout mode selected from the main-window width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Wide,
    Compact,
    Narrow,
}

/// Wide at 900 px and up: full text sidebar with 24 px content padding.
pub const RAIL_BREAKPOINT_WIDTH: f32 = 900.0;
/// Compact between 760 and 900 px: icon rail with 16 px padding.
pub const STACK_BREAKPOINT_WIDTH: f32 = 760.0;
/// Default main-window size.
pub const MAIN_WINDOW_WIDTH: f32 = 1080.0;
pub const MAIN_WINDOW_HEIGHT: f32 = 720.0;
/// Minimum main-window size.
pub const MAIN_MIN_WIDTH: f32 = 640.0;
pub const MAIN_MIN_HEIGHT: f32 = 480.0;
pub const SIDEBAR_WIDTH: f32 = 244.0;
pub const NAV_RAIL_WIDTH: f32 = 64.0;
pub const CONTENT_MAX_WIDTH: f32 = 1040.0;

const MODE_WIDE: u8 = 0;
const MODE_COMPACT: u8 = 1;
const MODE_NARROW: u8 = 2;
static LAYOUT_MODE: AtomicU8 = AtomicU8::new(MODE_WIDE);

/// Select the responsive layout mode for `width` logical pixels.
#[must_use]
pub fn layout_mode_for_width(width: f32) -> LayoutMode {
    if width < STACK_BREAKPOINT_WIDTH {
        LayoutMode::Narrow
    } else if width < RAIL_BREAKPOINT_WIDTH {
        LayoutMode::Compact
    } else {
        LayoutMode::Wide
    }
}

/// Update the layout mode read by shared widget helpers.
pub fn set_window_width(width: f32) {
    let mode = match layout_mode_for_width(width) {
        LayoutMode::Wide => MODE_WIDE,
        LayoutMode::Compact => MODE_COMPACT,
        LayoutMode::Narrow => MODE_NARROW,
    };
    LAYOUT_MODE.store(mode, Ordering::Relaxed);
}

/// Current layout mode for the main window.
#[must_use]
pub fn layout_mode() -> LayoutMode {
    match LAYOUT_MODE.load(Ordering::Relaxed) {
        MODE_COMPACT => LayoutMode::Compact,
        MODE_NARROW => LayoutMode::Narrow,
        _ => LayoutMode::Wide,
    }
}

/// Responsive content padding for the current mode.
#[must_use]
pub fn content_padding(mode: LayoutMode) -> u16 {
    match mode {
        LayoutMode::Wide => 24,
        LayoutMode::Compact => 16,
        LayoutMode::Narrow => 12,
    }
}

/// Horizontal control row on wide/compact windows; stacked in narrow windows.
pub fn responsive_row(items: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    if layout_mode() == LayoutMode::Narrow {
        column(items).spacing(6).width(Length::Fill).into()
    } else {
        row(items)
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
    }
}

/// Title row with a trailing Refresh button.
pub fn header(title: &str, refresh: Option<Message>) -> Element<'_, Message> {
    header_with(
        title,
        vec![button::text("Refresh").on_press_maybe(refresh).into()],
    )
}

/// Title row with caller-provided trailing widgets (Refresh, Scan, …).
pub fn header_with<'a>(title: &'a str, tail: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = vec![
        text::title2(title).into(),
        text("").width(Length::Fill).into(),
    ];
    items.extend(tail);
    row(items).spacing(12).width(Length::Fill).into()
}

/// Copyable line: text plus a Copy button that writes the full value to the
/// clipboard. Used for errors and job output.
pub fn copyable_text<'a>(value: impl Into<String>) -> Element<'a, Message> {
    let value = value.into();
    let copy = value.clone();
    row![
        text(value).width(Length::Fill),
        button::text("Copy").on_press(Message::CopyText(copy)),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill)
    .into()
}

/// Error, message and busy lines, in the one order every screen uses.
pub fn status<'a>(
    error: Option<&'a String>,
    message: Option<&'a str>,
    busy: Option<&'a str>,
    action_busy: Option<&'a str>,
) -> Vec<Element<'a, Message>> {
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    if let Some(error) = error {
        items.push(copyable_text(error.clone()));
    }
    if let Some(message) = message {
        items.push(text(message).into());
    }
    if let Some(busy) = busy {
        items.push(text(busy).into());
    }
    if let Some(action_busy) = action_busy {
        items.push(text(action_busy).into());
    }
    items
}
