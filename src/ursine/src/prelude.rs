//! Shared widget prelude for the screen modules: one widget set, one `Message`.

#![allow(clippy::redundant_pub_crate)] // private module: pub(crate) is the real visibility

pub(crate) use iced::widget::{column, container, row, scrollable, toggler};
pub(crate) use iced::{Element, Length};

pub(crate) use crate::widgets::{button, dropdown, selectable_text, settings, text, text_input};

pub(crate) use crate::app::Message;
pub(crate) use crate::ui;
