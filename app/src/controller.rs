//! Pure application-state controller helpers shared across UI backends and tests.

use crate::alerts::Alert;
use crate::geo;
use crate::model::{Product, format_nyquist_velocity, vcp_mode_label};
use crate::parse_frame::FrameEffect;
use crate::state::AppState;
use crate::widgets::toast as toast_widget;

pub const NHC_MODAL_TEXT_COLUMNS: usize = 82;

/// Build the full alert-detail modal body: headline, full NWS description, and
/// precautionary instruction, skipping any part the feed left empty.
pub fn alert_modal_body(alert: &Alert) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !alert.headline.is_empty() {
        parts.push(alert.headline.clone());
    }
    if !alert.description.is_empty() {
        parts.push(alert.description.clone());
    }
    if !alert.instruction.is_empty() {
        parts.push(format!(
            "PRECAUTIONARY/PREPAREDNESS ACTIONS:\n\n{}",
            alert.instruction
        ));
    }
    parts.join("\n\n")
}

/// Wrap modal text to `NHC_MODAL_TEXT_COLUMNS` while preserving explicit newlines.
pub fn wrap_modal_text(content: &str) -> Vec<String> {
    let mut output = Vec::new();
    for source_line in content.lines() {
        if source_line.is_empty() {
            output.push(String::new());
            continue;
        }

        let mut remaining = source_line;
        while remaining.chars().count() > NHC_MODAL_TEXT_COLUMNS {
            let byte_limit = remaining
                .char_indices()
                .nth(NHC_MODAL_TEXT_COLUMNS)
                .map(|(index, _)| index)
                .unwrap_or(remaining.len());
            let candidate = &remaining[..byte_limit];
            let split = candidate
                .rfind(char::is_whitespace)
                .filter(|&index| index > 0)
                .unwrap_or(byte_limit);
            output.push(remaining[..split].trim_end().to_string());
            remaining = remaining[split..].trim_start();
        }
        output.push(remaining.to_string());
    }
    output
}

/// Shared gate for rebuilding and drawing spaghetti model tracks.
pub fn model_tracks_enabled(show_model_tracks: bool, guidance_is_empty: bool) -> bool {
    show_model_tracks && !guidance_is_empty
}

pub fn select_product(state: &mut AppState, product: Product) {
    if state.product != product {
        state.product = product;
        state.tilt_index = 0;
        state.needs_reraster = true;
        update_scan_status(state, "");
    }
}

pub fn select_tilt(state: &mut AppState, index: usize) {
    let tilt_count = state
        .scan
        .as_ref()
        .map(|scan| scan.sweeps(state.product).len())
        .unwrap_or(0);
    if index < tilt_count && state.tilt_index != index {
        state.tilt_index = index;
        state.needs_reraster = true;
        update_scan_status(state, "");
    }
}

/// Surface a short, friendly error banner.
pub fn apply_frame_effects(state: &mut AppState, now: f64, effects: Vec<FrameEffect>) {
    for effect in effects {
        match effect {
            FrameEffect::Log(line) => eprintln!("{line}"),
            FrameEffect::Toast => show_toast(state, now, toast_widget::ErrorKind::Network),
        }
    }
}

pub fn show_toast(state: &mut AppState, now: f64, kind: toast_widget::ErrorKind) {
    state.toast = Some(toast_widget::Toast::new(
        toast_widget::friendly_message(kind),
        now,
    ));
}

/// Set pan so the user's location sits at screen center. No-op if unknown.
pub fn recenter_on_user(state: &mut AppState) {
    if let Some(user) = state.user_location {
        let site = &geo::RADAR_SITES[state.site_index];
        let off = geo::point_to_km_offset(site.lat, site.lon, (user.lat, user.lon));
        state.pan_km = (-off.x, -off.y);
    }
}

pub fn select_site(state: &mut AppState, index: usize) {
    if index >= geo::RADAR_SITES.len() || index == state.site_index {
        return;
    }
    state.site_index = index;
    // Switching sites exits demo mode — the worker resumes live polling.
    state.demo = None;
    state.pending_demo = None;
    state.tilt_index = 0;
    state.tilt_dropdown.close();
    let site_id = geo::RADAR_SITES[index].id.to_string();
    let _ = state.site_tx.send(site_id.clone());
    // Persist the selection so the last-chosen site is restored on next launch.
    state.cache.save_site(&site_id);
    state.scan = None;
    state.needs_reraster = true;
    state.status_text = format!("Switching to {site_id}…");
    state.pending_load = Some(state.cache.load_scan(&site_id));
}

pub fn update_scan_status(state: &mut AppState, suffix: &str) {
    if let Some(scan) = &state.scan {
        let sweeps = scan.sweeps(state.product);
        let elevation = sweeps
            .get(state.tilt_index)
            .map(|sweep| format!(" — {:.1}°", sweep.elevation_deg))
            .unwrap_or_default();
        let vcp_num_enum = nexrad_model::data::VCPNumber::from_number(scan.vcp_number);
        let vcp_mode = vcp_mode_label(vcp_num_enum);
        let nyquist_ms = sweeps
            .get(state.tilt_index)
            .and_then(|sweep| {
                scan.sweeps(Product::Velocity).iter().min_by(|a, b| {
                    (a.elevation_deg - sweep.elevation_deg)
                        .abs()
                        .total_cmp(&(b.elevation_deg - sweep.elevation_deg).abs())
                })
            })
            .map(|sweep| sweep.nyquist_ms)
            .unwrap_or(0.0);
        let nyquist = format_nyquist_velocity(nyquist_ms);
        state.status_text = format!(
            "{} — {} — {} tilt(s){} — VCP {} — {} — {}{}",
            scan.timestamp.format("%Y-%m-%d %H:%M UTC"),
            geo::RADAR_SITES[state.site_index].id,
            sweeps.len(),
            elevation,
            scan.vcp_number,
            vcp_mode,
            nyquist,
            suffix,
        );
    }
    if let Some(label) = &state.demo
        && !state.status_text.starts_with("DEMO — ")
    {
        state.status_text = format!("DEMO — {label} — {}", state.status_text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alert_modal_body_skips_empty_sections() {
        let alert = Alert {
            event: "Tornado Warning".into(),
            headline: "Tornado Warning issued".into(),
            description: String::new(),
            instruction: "Take cover now.".into(),
            color: [255, 0, 0, 255],
            rings: vec![],
        };
        let body = alert_modal_body(&alert);
        assert_eq!(
            body,
            "Tornado Warning issued\n\nPRECAUTIONARY/PREPAREDNESS ACTIONS:\n\nTake cover now."
        );
    }

    #[test]
    fn wrap_modal_text_respects_column_limit_and_blank_lines() {
        let long = "word ".repeat(25);
        let wrapped = wrap_modal_text(&format!("{long}\n\nshort"));
        assert!(wrapped.len() >= 3);
        assert!(
            wrapped
                .iter()
                .all(|l| l.chars().count() <= NHC_MODAL_TEXT_COLUMNS)
        );
        assert!(wrapped.iter().any(|l| l.is_empty()));
        assert_eq!(wrapped.last().map(String::as_str), Some("short"));
    }

    #[test]
    fn model_tracks_gate_requires_setting_and_nonempty_guidance() {
        assert!(model_tracks_enabled(true, false));
        assert!(!model_tracks_enabled(true, true));
        assert!(!model_tracks_enabled(false, false));
        assert!(!model_tracks_enabled(false, true));
    }

    fn test_scan() -> crate::model::ScanData {
        use crate::model::{RadialData, ScanData, SweepData};
        let sweep = |elev: f32, nyq: f32| SweepData {
            elevation_deg: elev,
            nyquist_ms: nyq,
            first_gate_km: 2.0,
            gate_spacing_km: 0.25,
            radials: vec![RadialData {
                azimuth_deg: 0.0,
                gates: vec![Some(20.0)],
                range_folded: vec![],
            }],
        };
        ScanData {
            timestamp: chrono::Utc::now(),
            reflectivity: vec![sweep(0.5, 0.0), sweep(1.5, 0.0)],
            velocity: vec![sweep(0.5, 25.0)],
            spectrum_width: vec![],
            differential_reflectivity: vec![],
            correlation_coefficient: vec![],
            differential_phase: vec![],
            specific_differential_phase: vec![],
            vcp_number: 212,
        }
    }

    #[test]
    fn select_product_tilt_site_and_recenter_update_state() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _guard = rt.enter();
        let dir = std::env::temp_dir().join(format!("rustywx-ctrl-test-{}", std::process::id()));
        let (mut state, site_rx, _worker_tx) = AppState::for_test(dir.clone());
        state.scan = Some(test_scan());

        select_tilt(&mut state, 1);
        assert_eq!(state.tilt_index, 1);
        assert!(state.needs_reraster);
        assert!(state.status_text.contains("1.5°"));

        // Out-of-bounds tilt is ignored.
        state.needs_reraster = false;
        select_tilt(&mut state, 99);
        assert_eq!(state.tilt_index, 1);
        assert!(!state.needs_reraster);

        // Switching product resets tilt_index to 0 and marks reraster.
        select_product(&mut state, Product::Velocity);
        assert_eq!(state.product, Product::Velocity);
        assert_eq!(state.tilt_index, 0);
        assert!(state.needs_reraster);
        assert!(state.status_text.contains("VCP 212"));

        // Recenter on user location sets pan_km to -offset.
        let site = &geo::RADAR_SITES[state.site_index];
        state.user_location = Some(crate::location::Coords {
            lat: site.lat + 0.5,
            lon: site.lon,
        });
        recenter_on_user(&mut state);
        assert!(state.pan_km.1 > 0.0);

        // Selecting a new site clears scan, notifies worker, and queues load.
        select_site(&mut state, 1);
        assert_eq!(state.site_index, 1);
        assert!(state.scan.is_none());
        assert!(state.needs_reraster);
        assert_eq!(site_rx.try_recv().unwrap(), geo::RADAR_SITES[1].id);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn show_toast_sets_friendly_message() {
        let dir = std::env::temp_dir().join("rustywx-ctrl-toast-test");
        let (mut state, _site_rx, _worker_tx) = AppState::for_test(dir);
        show_toast(&mut state, 42.0, toast_widget::ErrorKind::RadarData);
        let toast = state.toast.as_ref().unwrap();
        assert_eq!(toast.message, "Radar data unavailable — retrying…");
        assert_eq!(toast.opacity(42.0), Some(1.0));
    }
}
