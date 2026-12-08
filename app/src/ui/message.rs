//! Typed Iced `Message` definitions for `rustywx`.

use crate::model::Product;
use crate::settings::{AnimationLevel, TdbzKernel};
use crate::state::ViewMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerToggle {
    RadarData,
    NhcData,
    Borders,
    Watches,
    Warnings,
    Sweep,
    ScopeRings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NhcOverlayKind {
    Cone,
    Track,
    Points,
    WatchesWarnings,
    WindProbs,
    EarliestArrival,
    MostLikelyArrival,
}

#[derive(Debug, Clone)]
pub enum SettingsMsg {
    ToggleBorders,
    ToggleWatches,
    ToggleWarnings,
    ToggleNhc,
    ToggleModelTracks,
    CycleAnimation,
    CycleTdbz,
    UseCurrentSite,
    ToggleDyslexicFont,
    ToggleSweep,
    ToggleScopeRings,
    ToggleCcGate,
    AdjustCcGate(f32),
    ToggleReflFloor,
    AdjustReflFloor(f32),
    ToggleVelSd,
    AdjustVelSd(f32),
    ToggleVelDealias,
    ToggleNonmetFuzzy,
    AdjustNonmetThreshold(f32),
    ToggleGapFill,
    ToggleMultiScaleTexture,
    ToggleSunSpike,
    ToggleMeltingLayer,
    ToggleCenterOnLocation,
    SetAnimation(AnimationLevel),
    SetTdbz(TdbzKernel),
}

#[derive(Debug, Clone)]
pub enum Message {
    // Navigation & top-bar chrome
    SetViewMode(ViewMode),
    ToggleRadarPanel,
    ToggleNhcPanel,
    ToggleSettingsPanel,
    ToggleShortcuts,
    ToggleFullscreen,
    ToggleShowLocation,
    RefreshAll,

    // Radar site, product, tilt
    ToggleSiteDropdown,
    SiteFilterChanged(String),
    SelectSite(usize),
    SelectProduct(Product),
    ToggleTiltDropdown,
    SelectTilt(usize),
    ToggleLayer(LayerToggle),

    // Scope interactions
    PanBy(f32, f32),
    ZoomAt {
        factor: f32,
        cursor: (f32, f32),
        viewport: (f32, f32),
    },
    ResetView,
    ScopeDoubleClick {
        pos: (f32, f32),
        viewport: (f32, f32),
    },
    ScopeClick {
        pos: (f32, f32),
        viewport: (f32, f32),
    },

    // NHC & spaghetti models
    ToggleStormDropdown,
    StormFilterChanged(String),
    SelectNhcStorm(usize),
    ToggleNhcOverlay(NhcOverlayKind),
    ToggleModelTrack(String),
    ToggleAllModelTracks(bool),

    // Modals & toasts
    OpenAlertModal(usize),
    OpenNhcText {
        title: String,
        content: String,
        url: String,
    },
    OpenNhcImage {
        title: String,
        url: String,
    },
    OpenExternalUrl(String),
    CloseModal,
    DismissToast,

    // Settings & location
    Settings(SettingsMsg),
    LocationInputChanged(String),
    SubmitLocationInput,
    DetectLocation,
    SettingsPointerPressed,
    LocationInputFocusChanged(bool),

    // Forecast view
    ForecastSearchChanged(String),
    SubmitForecastSearch,
    SelectGeoHit(usize),

    // System / subscriptions
    Tick,
    KeyPressed(iced::keyboard::Key, iced::keyboard::Modifiers),
    WindowResized(f32, f32),
    Noop,
}
