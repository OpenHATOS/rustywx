//! Settings modal constants and helpers.
//! The Iced view for settings lives in `crate::ui::views`.

use crate::ui::message::{Message, SettingsMsg};
use iced::widget::Id;

/// Widget ID for the Settings modal's location `text_input`.
pub fn location_input_id() -> Id {
    Id::new("settings-location-input")
}

/// Widget ID for the Settings modal's `scrollable` container.
pub fn scrollable_id() -> Id {
    Id::new("settings-modal-scrollable")
}

/// Sentinel ID used with `iced::widget::operation::focus` to clear focus from
/// any active `Focusable` text input when focus moves to a Settings button or
/// when the modal closes.
pub fn unfocus_id() -> Id {
    Id::new("settings-modal-unfocus")
}

/// Ordered focus ring of all interactive controls in the Settings modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsFocus {
    Close,
    ShowBorders,
    ShowWatches,
    ShowWarnings,
    ShowNhc,
    SpaghettiModelTracks,
    SweepLine,
    RangeRings,
    DyslexicFont,
    Animation,
    TdbzKernel,
    CcGateToggle,
    CcGateDec,
    CcGateInc,
    ReflFloorToggle,
    ReflFloorDec,
    ReflFloorInc,
    VelSdToggle,
    VelSdDec,
    VelSdInc,
    VelDealias,
    NonmetFuzzyToggle,
    NonmetFuzzyDec,
    NonmetFuzzyInc,
    ReflGapFill,
    MultiScaleTexture,
    SunSpikeRemoval,
    MeltingLayerHint,
    LocationInput,
    DetectLocation,
    UseCurrentSite,
}

impl SettingsFocus {
    /// All 31 interactive controls in exact visual order.
    pub const ALL: &'static [SettingsFocus] = &[
        Self::Close,
        Self::ShowBorders,
        Self::ShowWatches,
        Self::ShowWarnings,
        Self::ShowNhc,
        Self::SpaghettiModelTracks,
        Self::SweepLine,
        Self::RangeRings,
        Self::DyslexicFont,
        Self::Animation,
        Self::TdbzKernel,
        Self::CcGateToggle,
        Self::CcGateDec,
        Self::CcGateInc,
        Self::ReflFloorToggle,
        Self::ReflFloorDec,
        Self::ReflFloorInc,
        Self::VelSdToggle,
        Self::VelSdDec,
        Self::VelSdInc,
        Self::VelDealias,
        Self::NonmetFuzzyToggle,
        Self::NonmetFuzzyDec,
        Self::NonmetFuzzyInc,
        Self::ReflGapFill,
        Self::MultiScaleTexture,
        Self::SunSpikeRemoval,
        Self::MeltingLayerHint,
        Self::LocationInput,
        Self::DetectLocation,
        Self::UseCurrentSite,
    ];

    pub const FIRST: SettingsFocus = Self::Close;
    pub const LAST: SettingsFocus = Self::UseCurrentSite;
    /// Number of rows inside `view_settings_modal` (0-indexed `0..22`).
    pub const ROW_COUNT: usize = 22;

    /// Zero-based row index of this control inside `view_settings_modal`.
    pub fn row_index(self) -> usize {
        match self {
            Self::Close => 0,
            Self::ShowBorders => 1,
            Self::ShowWatches => 2,
            Self::ShowWarnings => 3,
            Self::ShowNhc => 4,
            Self::SpaghettiModelTracks => 5,
            Self::SweepLine => 6,
            Self::RangeRings => 7,
            Self::DyslexicFont => 8,
            Self::Animation => 9,
            Self::TdbzKernel => 10,
            Self::CcGateToggle | Self::CcGateDec | Self::CcGateInc => 11,
            Self::ReflFloorToggle | Self::ReflFloorDec | Self::ReflFloorInc => 12,
            Self::VelSdToggle | Self::VelSdDec | Self::VelSdInc => 13,
            Self::VelDealias => 14,
            Self::NonmetFuzzyToggle | Self::NonmetFuzzyDec | Self::NonmetFuzzyInc => 15,
            Self::ReflGapFill => 16,
            Self::MultiScaleTexture => 17,
            Self::SunSpikeRemoval => 18,
            Self::MeltingLayerHint => 19,
            Self::LocationInput | Self::DetectLocation => 20,
            Self::UseCurrentSite => 21,
        }
    }

    /// Relative vertical scroll offset (`0.0..=1.0`) for `snap_to` so the
    /// focused control is scrolled into view inside the Settings modal.
    pub fn scroll_offset(self) -> iced::widget::operation::RelativeOffset<Option<f32>> {
        let denom = (Self::ROW_COUNT - 1) as f32;
        iced::widget::operation::RelativeOffset {
            x: None,
            y: Some(self.row_index() as f32 / denom),
        }
    }

    /// Advance focus forward, wrapping from `LAST` to `FIRST`.
    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&item| item == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Move focus backward, wrapping from `FIRST` to `LAST`.
    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&item| item == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    /// Returns `true` when this focus target is a `text_input`.
    pub fn is_text_input(self) -> bool {
        matches!(self, Self::LocationInput)
    }

    /// Returns the `Message` dispatched when activating this control with
    /// `Enter` or `Space`, or `None` for the text input (which handles typing
    /// and `on_submit` natively).
    pub fn activate_message(self) -> Option<Message> {
        match self {
            Self::Close => Some(Message::CloseModal),
            Self::ShowBorders => Some(Message::Settings(SettingsMsg::ToggleBorders)),
            Self::ShowWatches => Some(Message::Settings(SettingsMsg::ToggleWatches)),
            Self::ShowWarnings => Some(Message::Settings(SettingsMsg::ToggleWarnings)),
            Self::ShowNhc => Some(Message::Settings(SettingsMsg::ToggleNhc)),
            Self::SpaghettiModelTracks => Some(Message::Settings(SettingsMsg::ToggleModelTracks)),
            Self::SweepLine => Some(Message::Settings(SettingsMsg::ToggleSweep)),
            Self::RangeRings => Some(Message::Settings(SettingsMsg::ToggleScopeRings)),
            Self::DyslexicFont => Some(Message::Settings(SettingsMsg::ToggleDyslexicFont)),
            Self::Animation => Some(Message::Settings(SettingsMsg::CycleAnimation)),
            Self::TdbzKernel => Some(Message::Settings(SettingsMsg::CycleTdbz)),
            Self::CcGateToggle => Some(Message::Settings(SettingsMsg::ToggleCcGate)),
            Self::CcGateDec => Some(Message::Settings(SettingsMsg::AdjustCcGate(-0.02))),
            Self::CcGateInc => Some(Message::Settings(SettingsMsg::AdjustCcGate(0.02))),
            Self::ReflFloorToggle => Some(Message::Settings(SettingsMsg::ToggleReflFloor)),
            Self::ReflFloorDec => Some(Message::Settings(SettingsMsg::AdjustReflFloor(-1.0))),
            Self::ReflFloorInc => Some(Message::Settings(SettingsMsg::AdjustReflFloor(1.0))),
            Self::VelSdToggle => Some(Message::Settings(SettingsMsg::ToggleVelSd)),
            Self::VelSdDec => Some(Message::Settings(SettingsMsg::AdjustVelSd(-0.5))),
            Self::VelSdInc => Some(Message::Settings(SettingsMsg::AdjustVelSd(0.5))),
            Self::VelDealias => Some(Message::Settings(SettingsMsg::ToggleVelDealias)),
            Self::NonmetFuzzyToggle => Some(Message::Settings(SettingsMsg::ToggleNonmetFuzzy)),
            Self::NonmetFuzzyDec => {
                Some(Message::Settings(SettingsMsg::AdjustNonmetThreshold(-0.05)))
            }
            Self::NonmetFuzzyInc => {
                Some(Message::Settings(SettingsMsg::AdjustNonmetThreshold(0.05)))
            }
            Self::ReflGapFill => Some(Message::Settings(SettingsMsg::ToggleGapFill)),
            Self::MultiScaleTexture => {
                Some(Message::Settings(SettingsMsg::ToggleMultiScaleTexture))
            }
            Self::SunSpikeRemoval => Some(Message::Settings(SettingsMsg::ToggleSunSpike)),
            Self::MeltingLayerHint => Some(Message::Settings(SettingsMsg::ToggleMeltingLayer)),
            Self::LocationInput => None,
            Self::DetectLocation => Some(Message::DetectLocation),
            Self::UseCurrentSite => Some(Message::Settings(SettingsMsg::UseCurrentSite)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_ring_has_31_controls_and_wraps_cleanly() {
        assert_eq!(SettingsFocus::ALL.len(), 31);
        assert_eq!(
            SettingsFocus::ALL.first().copied(),
            Some(SettingsFocus::FIRST)
        );
        assert_eq!(
            SettingsFocus::ALL.last().copied(),
            Some(SettingsFocus::LAST)
        );

        assert_eq!(SettingsFocus::LAST.next(), SettingsFocus::FIRST);
        assert_eq!(SettingsFocus::FIRST.prev(), SettingsFocus::LAST);

        for &item in SettingsFocus::ALL {
            assert_eq!(item.next().prev(), item);
            assert_eq!(item.prev().next(), item);
        }
    }

    #[test]
    fn focus_ring_activation_and_text_input_flags() {
        for &item in SettingsFocus::ALL {
            if item == SettingsFocus::LocationInput {
                assert!(item.is_text_input());
                assert!(item.activate_message().is_none());
            } else {
                assert!(!item.is_text_input());
                assert!(item.activate_message().is_some());
            }
        }
        assert!(matches!(
            SettingsFocus::Close.activate_message(),
            Some(Message::CloseModal)
        ));
    }

    #[test]
    fn focus_ring_entries_are_unique_and_row_offsets_monotonic() {
        let mut seen = Vec::with_capacity(SettingsFocus::ALL.len());
        let mut prev_row = 0;
        for (idx, &item) in SettingsFocus::ALL.iter().enumerate() {
            assert!(!seen.contains(&item), "duplicate SettingsFocus: {item:?}");
            seen.push(item);

            let row = item.row_index();
            assert!(row < SettingsFocus::ROW_COUNT);
            if idx == 0 {
                assert_eq!(row, 0);
            } else {
                assert!(row >= prev_row, "{item:?} row {row} < prev {prev_row}");
            }
            prev_row = row;

            let y = item.scroll_offset().y.expect("vertical scroll offset");
            assert!((0.0..=1.0).contains(&y));
        }
        assert_eq!(prev_row, SettingsFocus::ROW_COUNT - 1);
        assert_eq!(SettingsFocus::FIRST.scroll_offset().y, Some(0.0));
        assert_eq!(SettingsFocus::LAST.scroll_offset().y, Some(1.0));

        assert_eq!(
            SettingsFocus::CcGateToggle.row_index(),
            SettingsFocus::CcGateInc.row_index()
        );
        assert_eq!(
            SettingsFocus::ReflFloorToggle.row_index(),
            SettingsFocus::ReflFloorInc.row_index()
        );
        assert_eq!(
            SettingsFocus::VelSdToggle.row_index(),
            SettingsFocus::VelSdInc.row_index()
        );
        assert_eq!(
            SettingsFocus::NonmetFuzzyToggle.row_index(),
            SettingsFocus::NonmetFuzzyInc.row_index()
        );
        assert_eq!(
            SettingsFocus::LocationInput.scroll_offset(),
            SettingsFocus::DetectLocation.scroll_offset()
        );
    }
}
