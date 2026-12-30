//! Thin widget compatibility layer over iced and `iced-gtk-theme`.
//!
//! The screen modules keep small call sites while every visual style comes
//! from the shared `iced-gtk-theme` crate.

#![allow(clippy::redundant_pub_crate)]

use iced::widget::{column, container, pick_list, row, text as iced_text};
use iced::{Alignment, Element, Fill, Length};
use iced_gtk_theme as theme;

use crate::app::Message;

/// Themed button constructors matching the screen-module calls.
pub(crate) mod button {
    use super::Message;
    use iced::widget::button as iced_button;
    use iced_gtk_theme as theme;

    pub(crate) type Button<'a> = iced::widget::Button<'a, Message>;

    #[must_use]
    pub(crate) fn text<'a>(label: impl Into<String>) -> Button<'a> {
        iced_button(super::text::text(label.into())).style(theme::sidebar_button)
    }

    #[must_use]
    pub(crate) fn standard<'a>(label: impl Into<String>) -> Button<'a> {
        text(label)
    }

    #[must_use]
    pub(crate) fn suggested<'a>(label: impl Into<String>) -> Button<'a> {
        iced_button(super::text::text(label.into())).style(theme::primary_button)
    }

    #[must_use]
    pub(crate) fn destructive<'a>(label: impl Into<String>) -> Button<'a> {
        iced_button(super::text::text(label.into())).style(theme::danger_button)
    }
}

/// Text helpers with the shared heading and muted styles.
pub(crate) mod text {
    use super::iced_text;

    #[must_use]
    pub(crate) fn text<'a>(
        value: impl iced::widget::text::IntoFragment<'a>,
    ) -> iced::widget::Text<'a> {
        iced_text(value)
    }

    #[must_use]
    pub(crate) fn title1<'a>(
        value: impl iced::widget::text::IntoFragment<'a>,
    ) -> iced::widget::Text<'a> {
        text(value).size(30).font(iced_gtk_theme::HEADING_FONT)
    }

    #[must_use]
    pub(crate) fn title2<'a>(
        value: impl iced::widget::text::IntoFragment<'a>,
    ) -> iced::widget::Text<'a> {
        text(value).size(20).font(iced_gtk_theme::HEADING_FONT)
    }

    #[must_use]
    pub(crate) fn title3<'a>(
        value: impl iced::widget::text::IntoFragment<'a>,
    ) -> iced::widget::Text<'a> {
        text(value).size(16).font(iced_gtk_theme::HEADING_FONT)
    }

    #[must_use]
    pub(crate) fn heading<'a>(
        value: impl iced::widget::text::IntoFragment<'a>,
    ) -> iced::widget::Text<'a> {
        title3(value)
    }

    #[must_use]
    pub(crate) fn monotext<'a>(
        value: impl iced::widget::text::IntoFragment<'a>,
    ) -> iced::widget::Text<'a> {
        text(value).size(13).font(iced::Font::MONOSPACE)
    }
}

pub(crate) use text::text;

/// `settings::section` / `settings::item` helpers.
pub(crate) mod settings {
    use super::{column, container, row, Alignment, Element, Fill, Length, Message};

    pub(crate) struct Section<'a> {
        title: Option<String>,
        items: Vec<Element<'a, Message>>,
    }

    #[must_use]
    pub(crate) fn section<'a>() -> Section<'a> {
        Section {
            title: None,
            items: Vec::new(),
        }
    }

    impl<'a> Section<'a> {
        #[must_use]
        pub(crate) fn title(mut self, title: impl Into<String>) -> Self {
            self.title = Some(title.into());
            self
        }

        #[must_use]
        pub(crate) fn add(mut self, item: impl Into<Element<'a, Message>>) -> Self {
            self.items.push(item.into());
            self
        }
    }

    impl<'a> From<Section<'a>> for Element<'a, Message> {
        fn from(section: Section<'a>) -> Self {
            let mut children: Vec<Element<'a, Message>> = Vec::new();
            if let Some(title) = section.title {
                children.push(super::text::title3(title).into());
            }
            if !section.items.is_empty() {
                children.push(column(section.items).spacing(6).width(Fill).into());
            }
            column(children).spacing(8).width(Fill).into()
        }
    }

    /// One label/control row. Stacks under the narrow breakpoint.
    pub(crate) fn item<'a>(
        label: impl Into<String>,
        control: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let label = super::text::text(label.into()).size(14);
        let control: Element<'a, Message> = control.into();
        if crate::ui::layout_mode() == crate::ui::LayoutMode::Narrow {
            column![label, control].spacing(4).width(Fill).into()
        } else {
            row![
                container(label).width(Length::Fixed(200.0)),
                container(control).width(Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Fill)
            .into()
        }
    }
}

/// Index-based dropdown matching the screen-module calls.
#[derive(Clone, PartialEq, Eq)]
struct DropdownChoice {
    index: usize,
    label: String,
}

impl std::fmt::Display for DropdownChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub(crate) fn dropdown<'a, T, I>(
    options: I,
    selected: Option<usize>,
    on_selected: impl Fn(usize) -> Message + 'a,
) -> Element<'a, Message>
where
    I: IntoIterator<Item = T>,
    T: ToString,
{
    let choices: Vec<DropdownChoice> = options
        .into_iter()
        .enumerate()
        .map(|(index, option)| DropdownChoice {
            index,
            label: option.to_string(),
        })
        .collect();
    let selected_choice = selected.and_then(|index| choices.get(index).cloned());
    pick_list(choices, selected_choice, move |choice: DropdownChoice| {
        on_selected(choice.index)
    })
    .style(theme::pick_list_style)
    .into()
}

/// Text replacement for the old selectable text widget.
#[must_use]
pub(crate) fn selectable_text<'a>(value: impl Into<String>) -> iced::widget::Text<'a> {
    iced_text(value.into())
}

/// Text input accepting owned or borrowed values; iced copies the value into
/// its own widget state, so the temporary lifetime is safe.
#[must_use]
pub(crate) fn text_input<'a, Message: Clone>(
    placeholder: impl AsRef<str>,
    value: impl AsRef<str>,
) -> iced::widget::TextInput<'a, Message> {
    iced::widget::text_input(placeholder.as_ref(), value.as_ref())
}
