//! Observatory theme helpers and font selection for Iced 0.14.

use crate::widgets::{DYSLEXIC_FONT, INTER_FONT, glass_panel};
use iced::widget::{button, container, text_input};
use iced::{Border, Color, Font, Theme};

pub fn body_font(dyslexic: bool) -> Font {
    if dyslexic { DYSLEXIC_FONT } else { INTER_FONT }
}

pub fn app_theme() -> Theme {
    Theme::Dark
}

pub fn top_bar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.06, 0.08, 0.11, 0.94).into()),
        text_color: Some(glass_panel::TEXT_PRIMARY),
        border: Border {
            color: glass_panel::GLASS_BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn modal_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.72).into()),
        ..Default::default()
    }
}

pub fn chip_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    chip_button_style_focused(active, false)
}

pub fn chip_button_style_focused(
    active: bool,
    focused: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let base_bg = if active {
            Color::from_rgb(
                0x23 as f32 / 255.0,
                0x4b as f32 / 255.0,
                0x45 as f32 / 255.0,
            )
        } else {
            glass_panel::BUTTON_BG
        };
        let bg = match status {
            button::Status::Hovered => {
                Color::from_rgba(base_bg.r + 0.06, base_bg.g + 0.06, base_bg.b + 0.06, 1.0)
            }
            _ if focused => {
                Color::from_rgba(base_bg.r + 0.04, base_bg.g + 0.04, base_bg.b + 0.04, 1.0)
            }
            _ => base_bg,
        };
        let border_color = if active || focused {
            glass_panel::ACCENT
        } else {
            glass_panel::GLASS_BORDER
        };
        button::Style {
            background: Some(bg.into()),
            text_color: glass_panel::TEXT_PRIMARY,
            border: Border {
                color: border_color,
                width: if focused { 2.0 } else { 1.0 },
                radius: 4.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn dark_input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => glass_panel::ACCENT,
        _ => glass_panel::GLASS_BORDER,
    };
    text_input::Style {
        background: glass_panel::CARD_BG.into(),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 4.0.into(),
        },
        icon: glass_panel::TEXT_MUTED,
        placeholder: glass_panel::TEXT_MUTED,
        value: glass_panel::TEXT_PRIMARY,
        selection: glass_panel::ACCENT_GLOW,
    }
}
