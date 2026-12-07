//! Map legend decision logic and constants for tropical model guidance.

use crate::adeck_style;

pub const WIDTH: f32 = 196.0;
pub const GAP_PX: f32 = 8.0;
pub const CONTENT_W: f32 = WIDTH - 2.0 * 8.0;
pub const CAVEAT: &str = "May differ from NHC products.";
pub const ATTRIBUTION: &str = "Source: NOAA/NHC ATCF";
pub const CONSULT: &str = "Consult nhc.noaa.gov";
pub const FULL_HEIGHT_BOUND: f32 = 442.0;
pub const COMPACT_HEIGHT_BOUND: f32 = 170.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewKey {
    pub w: f32,
    pub h: f32,
    pub dyslexic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotMetrics {
    pub key: ViewKey,
    pub y: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegendMode {
    Full,
    Compact,
}

pub fn decide(prev: Option<SlotMetrics>, key: ViewKey, is_mobile: bool) -> Option<LegendMode> {
    let prev = prev.filter(|p| p.key == key && p.y.is_finite() && p.h.is_finite() && p.h > 0.0)?;
    let avail = prev.h - 2.0 * GAP_PX;
    if !is_mobile && avail >= FULL_HEIGHT_BOUND {
        Some(LegendMode::Full)
    } else if avail >= COMPACT_HEIGHT_BOUND {
        Some(LegendMode::Compact)
    } else {
        None
    }
}

pub struct LegendDraw {
    pub mode: LegendMode,
    pub cycle_line: String,
    pub cycle_stale: bool,
    pub age_line: String,
    pub fetch_stale: bool,
    pub ofcl_state: adeck_style::OfficialLegendState,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(w: f32, h: f32) -> ViewKey {
        ViewKey {
            w,
            h,
            dyslexic: false,
        }
    }

    #[test]
    fn decisions_reject_stale_or_invalid_metrics_and_honor_edges() {
        let k = key(1200.0, 960.0);
        assert_eq!(decide(None, k, false), None);
        assert_eq!(
            decide(
                Some(SlotMetrics {
                    key: key(1100.0, 960.0),
                    y: 40.0,
                    h: 500.0,
                }),
                k,
                false,
            ),
            None
        );
        assert_eq!(
            decide(
                Some(SlotMetrics {
                    key: k,
                    y: 40.0,
                    h: f32::NAN,
                }),
                k,
                false,
            ),
            None
        );
        assert_eq!(
            decide(
                Some(SlotMetrics {
                    key: k,
                    y: 40.0,
                    h: FULL_HEIGHT_BOUND + 2.0 * GAP_PX,
                }),
                k,
                false,
            ),
            Some(LegendMode::Full)
        );
        assert_eq!(
            decide(
                Some(SlotMetrics {
                    key: k,
                    y: 40.0,
                    h: FULL_HEIGHT_BOUND + 2.0 * GAP_PX,
                }),
                k,
                true,
            ),
            Some(LegendMode::Compact)
        );
        assert_eq!(
            decide(
                Some(SlotMetrics {
                    key: k,
                    y: 40.0,
                    h: COMPACT_HEIGHT_BOUND + 2.0 * GAP_PX - 1.0,
                }),
                k,
                false,
            ),
            None
        );
    }
}
