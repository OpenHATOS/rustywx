//! Settings modal constants and helpers.
//! The Iced view for settings lives in `crate::ui::views`.

use crate::ui::message::{Message, SettingsMsg};
use iced::widget::Id;

/// Widget ID for the Settings modal's location `text_input`.
pub fn location_input_id() -> Id {
    Id::new("settings-location-input")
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
}
