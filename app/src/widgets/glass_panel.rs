//! Frosted-glass panel styling and Observatory visual theme for Iced.

use iced::widget::container;
use iced::{Border, Color, Theme};

/// Teal/cyan accent colour used on all interactive elements.
pub const ACCENT: Color = Color::from_rgb(
    0x0d as f32 / 255.0,
    0xc5 as f32 / 255.0,
    0xb8 as f32 / 255.0,
);

/// Accent colour at reduced opacity (for glow backgrounds / hovers).
pub const ACCENT_GLOW: Color = Color::from_rgba(
    0x0d as f32 / 255.0,
    0xc5 as f32 / 255.0,
    0xb8 as f32 / 255.0,
    0.25,
);

/// Semi-transparent dark glass background: rgba(18, 22, 30, 0.88).
pub const GLASS_BG: Color = Color::from_rgba(18.0 / 255.0, 22.0 / 255.0, 30.0 / 255.0, 0.88);

/// Subtle light glass border: rgba(255, 255, 255, 0.08).
pub const GLASS_BORDER: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.08);

/// Dark panel background (solid, for inner cards).
pub const PANEL_BG: Color = Color::from_rgb(18.0 / 255.0, 22.0 / 255.0, 30.0 / 255.0);

/// Inner card background (slightly lighter than panels).
pub const CARD_BG: Color = Color::from_rgb(
    0x17 as f32 / 255.0,
    0x1a as f32 / 255.0,
    0x1f as f32 / 255.0,
);

/// Muted text colour (secondary labels).
pub const TEXT_MUTED: Color = Color::from_rgb(
    0x9e as f32 / 255.0,
    0x95 as f32 / 255.0,
    0x90 as f32 / 255.0,
);

/// Primary text colour.
pub const TEXT_PRIMARY: Color = Color::from_rgb(
    0xe8 as f32 / 255.0,
    0xe0 as f32 / 255.0,
    0xdc as f32 / 255.0,
);

/// Subtle dark button background.
pub const BUTTON_BG: Color = Color::from_rgb(
    0x1e as f32 / 255.0,
    0x1b as f32 / 255.0,
    0x1b as f32 / 255.0,
);

/// Container style for frosted-glass floating panels.
pub fn glass_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(GLASS_BG.into()),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: GLASS_BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

/// Container style for inner cards.
pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(CARD_BG.into()),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            color: GLASS_BORDER,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}
