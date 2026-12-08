//! Iced 0.14 application state machine (`RustyWxApp`).

use crate::adeck_fetch::HttpNet;
use crate::adeck_style;
use crate::alerts;
use crate::background_work::{
    BackgroundWorkers, ImageDecodeRequest, ImageSubmitError, OrderedImageResults, OwnedQcConfig,
    ParsedData, RasterRequest, raster_result_is_current,
};
use crate::borders;
use crate::cache::Cache;
use crate::colors;
use crate::controller;
use crate::data::{self, WorkerMessage};
use crate::demo;
use crate::forecast;
use crate::geo;
use crate::melting_layer;
use crate::model::{Product, ScanData};
use crate::nhc;
use crate::parse_frame::ParseFrame;
use crate::scope::{self, MAX_RANGE_KM, RASTER_SIZE_PX};
use crate::settings::Settings;
use crate::state::{AlertModal, AppState, NhcModal, ViewMode};
use crate::ui::message::{LayerToggle, Message, NhcOverlayKind, SettingsMsg};
use crate::ui::theme;
use crate::ui::views;
use crate::widgets::dropdown::DropdownState;
use crate::widgets::settings::{self as settings_widget, SettingsFocus};
use crate::widgets::toast as toast_widget;
use iced::keyboard::{self, Key};
use iced::widget::image::Handle as ImageHandle;
use iced::{Element, Subscription, Task, Theme, window};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub struct RustyWxApp {
    pub state: AppState,
    background: Option<BackgroundWorkers>,
    parse_frame: ParseFrame,
    raster_next_generation: u64,
    raster_generation: u64,
    raster_in_flight: bool,
    nhc_image_generation: u64,
    nhc_image_submit: VecDeque<(usize, String, Vec<u8>)>,
    nhc_image_results: OrderedImageResults,
    poll_interval_atomic: Arc<AtomicU64>,
    started_at: Instant,
    last_tick_secs: f64,
    dbz_lut: [u8; 256 * 4],
}

impl RustyWxApp {
    /// Construct a headless-testable instance backed by an explicit cache dir,
    /// without spawning network or background worker threads.
    #[doc(hidden)]
    pub fn new_for_test(dir: std::path::PathBuf) -> Self {
        let (state, _site_rx, _worker_tx) = AppState::for_test(dir);
        Self {
            state,
            background: None,
            parse_frame: ParseFrame::new(),
            raster_next_generation: 1,
            raster_generation: 0,
            raster_in_flight: false,
            nhc_image_generation: 0,
            nhc_image_submit: VecDeque::new(),
            nhc_image_results: OrderedImageResults::new(0),
            poll_interval_atomic: Arc::new(AtomicU64::new(120)),
            started_at: Instant::now(),
            last_tick_secs: 0.0,
            dbz_lut: colors::dbz_lut(),
        }
    }

    pub fn boot(demo_arg: Option<String>, rt: tokio::runtime::Handle) -> (Self, Task<Message>) {
        let _guard = rt.enter();
        let cache = rt
            .block_on(Cache::new())
            .expect("failed to initialize local storage cache");
        let background = BackgroundWorkers::new(&rt);

        let initial_site_id = "KJGX".to_string();
        let initial_site_index = geo::RADAR_SITES
            .iter()
            .position(|s| s.id == initial_site_id)
            .unwrap_or(0);

        let (worker_tx, worker_rx) = mpsc::channel::<WorkerMessage>();
        let (site_tx, site_rx) = mpsc::channel::<String>();
        let poll_interval_atomic = Arc::new(AtomicU64::new(Settings::default().poll_interval_secs));

        if demo_arg.is_none() {
            data::spawn_worker(
                worker_tx,
                initial_site_id.clone(),
                site_rx,
                Arc::clone(&poll_interval_atomic),
            );
        }

        let pending_load = if demo_arg.is_none() {
            Some(cache.load_scan(&initial_site_id))
        } else {
            None
        };
        let pending_site_load = if demo_arg.is_none() {
            Some(cache.load_site())
        } else {
            None
        };
        let pending_settings_load = Some(cache.load_settings());

        let (demo_label, pending_demo, status_text) = if let Some(arg) = demo_arg {
            match demo::parse_args(std::iter::once(arg.clone())) {
                Ok(Some(req)) => {
                    let label = req.label();
                    let storage = cache.storage();
                    let (tx, rx) = tokio::sync::oneshot::channel();
                    rt.spawn(async move {
                        let res = data::fetch_demo_scan(&req, Some(&storage))
                            .await
                            .map_err(|e| format!("{e:#}"));
                        let _ = tx.send(res);
                    });
                    (
                        Some(label.clone()),
                        Some(rx),
                        format!("Loading demo {label}…"),
                    )
                }
                Ok(None) => (None, None, format!("Connecting to {initial_site_id}…")),
                Err(e) => {
                    eprintln!("Invalid --demo argument {arg:?}: {e}");
                    (None, None, format!("Invalid --demo: {e}"))
                }
            }
        } else {
            (None, None, format!("Connecting to {initial_site_id}…"))
        };

        let state = AppState {
            site_index: initial_site_index,
            product: Product::Reflectivity,
            pan_km: (0.0, 0.0),
            zoom: 1.0,
            radar_image: None,
            radar_version: 0,
            needs_reraster: false,
            melting_layer_hint: None,
            qc_report: scope::QcReport::default(),
            cache,
            pending_load,
            pending_site_load,
            demo: demo_label,
            pending_demo,
            scan: None,
            tilt_index: 0,
            status_text,
            worker_rx,
            site_tx,
            site_dropdown: DropdownState::default(),
            tilt_dropdown: DropdownState::default(),
            borders: Vec::new(),
            borders_loaded: false,
            borders_fetch_fired: false,
            alerts: Vec::new(),
            alerts_loaded: false,
            alerts_fetch_fired: false,
            last_alert_poll: 0.0,
            radar_panel_open: Settings::default().show_radar,
            radar_anim_start: 0.0,
            show_radar_data: Settings::default().show_radar_data,
            show_nhc_data: Settings::default().show_nhc_data,
            show_borders: Settings::default().show_borders,
            show_watches: Settings::default().show_watches,
            show_warnings: Settings::default().show_warnings,
            user_location: None,
            show_location: false,
            location_resolver: crate::location::LocationResolver::new(),
            location_input_focused: false,
            location_error_shown: false,
            center_pending: false,
            fullscreen: false,
            nhc_bundle: None,
            nhc_fetch: nhc::NhcFetchState::default(),
            nhc_fetch_fired: false,
            nhc_last_poll: 0.0,
            nhc_show_panel: false,
            nhc_selected_storm: 0,
            nhc_storm_dropdown: DropdownState::default(),
            nhc_image_textures: HashMap::new(),
            nhc_overlays: scope::NhcOverlayState::default(),
            nhc_modal: NhcModal::None,
            nhc_modal_scroll: 0.0,
            alert_modal: None,
            alert_modal_scroll: 0.0,
            adeck_fetch: crate::adeck_fetch::AdeckFetcher::new(),
            model_guidance: crate::adeck::GuidanceStore::default(),
            model_projection: None,
            last_mouse_pos: None,
            start_time: 0.0,
            nhc_anim_start: 0.0,
            nhc_anim_from: 0.0,
            pulse_time: 0.0,
            sweep_angle: 0.0,
            last_click_time: 0.0,
            last_click_pos: (0.0, 0.0),
            settings: Settings::default(),
            pending_settings_load,
            show_settings_panel: false,
            settings_focus: None,
            show_shortcuts: false,
            toast: None,
            view_mode: ViewMode::Radar,
            forecast: None,
            forecast_coords: None,
            forecast_fetch_fired: false,
            forecast_error: None,
            forecast_place: String::new(),
            fc_search_text: String::new(),
            fc_search_focused: false,
            fc_geo_hits: Vec::new(),
            fc_geo_fired: false,
        };

        let app = Self {
            state,
            background: Some(background),
            parse_frame: ParseFrame::new(),
            raster_next_generation: 1,
            raster_generation: 0,
            raster_in_flight: false,
            nhc_image_generation: 0,
            nhc_image_submit: VecDeque::new(),
            nhc_image_results: OrderedImageResults::new(0),
            poll_interval_atomic,
            started_at: Instant::now(),
            last_tick_secs: 0.0,
            dbz_lut: colors::dbz_lut(),
        };

        (app, Task::none())
    }

    pub fn title(&self) -> String {
        let site = &geo::RADAR_SITES[self.state.site_index];
        format!("rustywx — {} ({})", site.id, site.name)
    }

    pub fn theme(&self) -> Theme {
        theme::app_theme()
    }

    fn now_secs(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }

    fn sync_settings_focus(&mut self) -> Task<Message> {
        self.state.location_input_focused =
            self.state.settings_focus == Some(SettingsFocus::LocationInput);
        let focus_task = if self.state.location_input_focused {
            iced::widget::operation::focus(settings_widget::location_input_id())
        } else {
            iced::widget::operation::focus(settings_widget::unfocus_id())
        };
        if let Some(focus) = self.state.settings_focus {
            Task::batch([
                focus_task,
                iced::widget::operation::snap_to(
                    settings_widget::scrollable_id(),
                    focus.scroll_offset(),
                ),
            ])
        } else {
            focus_task
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let now = self.now_secs();
        match message {
            Message::SetViewMode(mode) => {
                self.state.view_mode = mode;
                self.state.site_dropdown.close();
                self.state.tilt_dropdown.close();
            }
            Message::ToggleRadarPanel => {
                self.state.radar_panel_open = !self.state.radar_panel_open;
                self.state.settings.show_radar = self.state.radar_panel_open;
                self.state.cache.save_settings(&self.state.settings);
            }
            Message::ToggleNhcPanel => {
                self.state.nhc_show_panel = !self.state.nhc_show_panel;
            }
            Message::ToggleSettingsPanel => {
                self.state.show_settings_panel = !self.state.show_settings_panel;
                if self.state.show_settings_panel {
                    self.state.show_shortcuts = false;
                    self.state.site_dropdown.close();
                    self.state.tilt_dropdown.close();
                    self.state.settings_focus = Some(SettingsFocus::FIRST);
                } else {
                    self.state.settings_focus = None;
                }
                return self.sync_settings_focus();
            }
            Message::ToggleShortcuts => {
                self.state.show_shortcuts = !self.state.show_shortcuts;
                if self.state.show_shortcuts && self.state.show_settings_panel {
                    self.state.show_settings_panel = false;
                    self.state.settings_focus = None;
                    return self.sync_settings_focus();
                }
            }
            Message::ToggleFullscreen => {
                self.state.fullscreen = !self.state.fullscreen;
                let mode = if self.state.fullscreen {
                    window::Mode::Fullscreen
                } else {
                    window::Mode::Windowed
                };
                return window::oldest().and_then(move |id| window::set_mode(id, mode));
            }
            Message::ToggleShowLocation => {
                self.state.show_location = !self.state.show_location;
                self.state.settings.show_location = self.state.show_location;
                self.state.cache.save_settings(&self.state.settings);
                if self.state.show_location && self.state.user_location.is_none() {
                    let input = self.state.settings.location_input.clone();
                    if let Some(coords) = self.state.location_resolver.detect(&input, now) {
                        self.state.user_location = Some(coords);
                        controller::recenter_on_user(&mut self.state);
                    }
                }
            }
            Message::RefreshAll => {
                self.state.alerts_fetch_fired = false;
                let mut http_net = HttpNet;
                self.parse_frame.reset_nhc_cycle(
                    &mut self.state.nhc_fetch,
                    &mut http_net,
                    &mut self.state.nhc_fetch_fired,
                );
                self.state.needs_reraster = true;
            }
            Message::ToggleSiteDropdown => {
                self.state.site_dropdown.toggle();
                self.state.tilt_dropdown.close();
            }
            Message::SiteFilterChanged(s) => {
                self.state.site_dropdown.set_filter(s);
            }
            Message::SelectSite(idx) => {
                controller::select_site(&mut self.state, idx);
                self.state.site_dropdown.close();
            }
            Message::SelectProduct(product) => {
                controller::select_product(&mut self.state, product);
            }
            Message::ToggleTiltDropdown => {
                self.state.tilt_dropdown.toggle();
                self.state.site_dropdown.close();
            }
            Message::SelectTilt(idx) => {
                controller::select_tilt(&mut self.state, idx);
                self.state.tilt_dropdown.close();
            }
            Message::ToggleLayer(layer) => match layer {
                LayerToggle::RadarData => {
                    self.state.show_radar_data = !self.state.show_radar_data;
                    self.state.settings.show_radar_data = self.state.show_radar_data;
                    self.state.cache.save_settings(&self.state.settings);
                }
                LayerToggle::NhcData => {
                    self.state.show_nhc_data = !self.state.show_nhc_data;
                    self.state.settings.show_nhc_data = self.state.show_nhc_data;
                    self.state.cache.save_settings(&self.state.settings);
                }
                LayerToggle::Borders => {
                    self.state.show_borders = !self.state.show_borders;
                    self.state.settings.show_borders = self.state.show_borders;
                    self.state.cache.save_settings(&self.state.settings);
                }
                LayerToggle::Watches => {
                    self.state.show_watches = !self.state.show_watches;
                    self.state.settings.show_watches = self.state.show_watches;
                    self.state.cache.save_settings(&self.state.settings);
                }
                LayerToggle::Warnings => {
                    self.state.show_warnings = !self.state.show_warnings;
                    self.state.settings.show_warnings = self.state.show_warnings;
                    self.state.cache.save_settings(&self.state.settings);
                }
                LayerToggle::Sweep => {
                    self.state.settings.show_sweep = !self.state.settings.show_sweep;
                    self.state.cache.save_settings(&self.state.settings);
                }
                LayerToggle::ScopeRings => {
                    self.state.settings.show_scope_rings = !self.state.settings.show_scope_rings;
                    self.state.cache.save_settings(&self.state.settings);
                }
            },
            Message::PanBy(dx, dy) => {
                // Convert pixel delta to km using a nominal 720px side when viewport unknown
                let px_per_km = (360.0 / MAX_RANGE_KM) * self.state.zoom;
                self.state.pan_km.0 += dx / px_per_km;
                self.state.pan_km.1 += dy / px_per_km;
            }
            Message::ZoomAt {
                factor,
                cursor,
                viewport,
            } => {
                let side = viewport.0.min(viewport.1).max(1.0);
                let old_zoom = self.state.zoom;
                let new_zoom = (old_zoom * factor).clamp(0.3, 12.0);
                let old_px_per_km = (side / 2.0) / MAX_RANGE_KM * old_zoom;
                let new_px_per_km = (side / 2.0) / MAX_RANGE_KM * new_zoom;
                let old_cx = viewport.0 / 2.0 + self.state.pan_km.0 * old_px_per_km;
                let old_cy = viewport.1 / 2.0 + self.state.pan_km.1 * old_px_per_km;
                let km_x = (cursor.0 - old_cx) / old_px_per_km;
                let km_y = (cursor.1 - old_cy) / old_px_per_km;
                let new_cx = cursor.0 - km_x * new_px_per_km;
                let new_cy = cursor.1 - km_y * new_px_per_km;
                self.state.pan_km.0 = (new_cx - viewport.0 / 2.0) / new_px_per_km;
                self.state.pan_km.1 = (new_cy - viewport.1 / 2.0) / new_px_per_km;
                self.state.zoom = new_zoom;
            }
            Message::ResetView => {
                self.state.pan_km = (0.0, 0.0);
                self.state.zoom = 1.0;
            }
            Message::ScopeDoubleClick { pos, viewport } => {
                let site = &geo::RADAR_SITES[self.state.site_index];
                let mut best: Option<(usize, f32)> = None;
                for (i, other) in geo::RADAR_SITES.iter().enumerate() {
                    if i == self.state.site_index {
                        continue;
                    }
                    let (sx, sy) = scope::project_site(
                        other.lat,
                        other.lon,
                        site,
                        self.state.pan_km,
                        self.state.zoom,
                        viewport,
                    );
                    let dist = (sx - pos.0).hypot(sy - pos.1);
                    if dist < 24.0 && best.is_none_or(|(_, d)| dist < d) {
                        best = Some((i, dist));
                    }
                }
                if let Some((idx, _)) = best {
                    controller::select_site(&mut self.state, idx);
                }
            }
            Message::ScopeClick { pos, viewport } => {
                // Hit-test alert polygons if any are visible
                if self.state.show_watches || self.state.show_warnings {
                    let site = &geo::RADAR_SITES[self.state.site_index];
                    let side = viewport.0.min(viewport.1).max(1.0);
                    let px_per_km = (side / 2.0) / MAX_RANGE_KM * self.state.zoom;
                    let cx = viewport.0 / 2.0 + self.state.pan_km.0 * px_per_km;
                    let cy = viewport.1 / 2.0 + self.state.pan_km.1 * px_per_km;
                    for (idx, alert) in self.state.alerts.iter().enumerate() {
                        let is_warn = !alerts::is_watch(&alert.event);
                        if (is_warn && !self.state.show_warnings)
                            || (!is_warn && !self.state.show_watches)
                        {
                            continue;
                        }
                        if alert.rings.iter().any(|ring| {
                            let pts: Vec<(f32, f32)> = ring
                                .iter()
                                .map(|&pt| {
                                    let km = geo::point_to_km_offset(site.lat, site.lon, pt);
                                    (cx + km.x * px_per_km, cy + km.y * px_per_km)
                                })
                                .collect();
                            point_in_polygon(pos, &pts)
                        }) {
                            return self.update(Message::OpenAlertModal(idx));
                        }
                    }
                }
            }
            Message::ToggleStormDropdown => {
                self.state.nhc_storm_dropdown.toggle();
            }
            Message::StormFilterChanged(s) => {
                self.state.nhc_storm_dropdown.set_filter(s);
            }
            Message::SelectNhcStorm(idx) => {
                self.state.nhc_selected_storm = idx;
                self.state.nhc_storm_dropdown.close();
            }
            Message::ToggleNhcOverlay(kind) => {
                let ov = &mut self.state.nhc_overlays;
                match kind {
                    NhcOverlayKind::Cone => ov.show_cone = !ov.show_cone,
                    NhcOverlayKind::Track => ov.show_track = !ov.show_track,
                    NhcOverlayKind::Points => ov.show_points = !ov.show_points,
                    NhcOverlayKind::WatchesWarnings => {
                        ov.show_watches_warnings = !ov.show_watches_warnings
                    }
                    NhcOverlayKind::WindProbs => ov.show_wind_probs = !ov.show_wind_probs,
                    NhcOverlayKind::EarliestArrival => {
                        ov.show_earliest_arrival = !ov.show_earliest_arrival
                    }
                    NhcOverlayKind::MostLikelyArrival => {
                        ov.show_most_likely_arrival = !ov.show_most_likely_arrival
                    }
                }
            }
            Message::ToggleModelTrack(_) | Message::ToggleAllModelTracks(_) => {}
            Message::OpenAlertModal(idx) => {
                if let Some(alert) = self.state.alerts.get(idx) {
                    self.state.alert_modal = Some(AlertModal {
                        title: alert.event.clone(),
                        content: controller::alert_modal_body(alert),
                    });
                }
            }
            Message::OpenNhcText {
                title,
                content,
                url,
            } => {
                self.state.nhc_modal = NhcModal::Text {
                    title,
                    content,
                    url,
                };
            }
            Message::OpenNhcImage { title, url } => {
                self.state.nhc_modal = NhcModal::Image { title, url };
            }
            Message::OpenExternalUrl(url) => {
                let _ = webbrowser::open(&url);
            }
            Message::CloseModal => {
                let was_settings = self.state.show_settings_panel;
                self.state.show_settings_panel = false;
                self.state.settings_focus = None;
                self.state.show_shortcuts = false;
                self.state.alert_modal = None;
                self.state.nhc_modal = NhcModal::None;
                if was_settings {
                    return self.sync_settings_focus();
                }
            }
            Message::DismissToast => {
                self.state.toast = None;
            }
            Message::Settings(smsg) => {
                self.apply_settings_msg(smsg);
            }
            Message::LocationInputChanged(s) => {
                self.state.settings.location_input = s;
                if self.state.show_settings_panel {
                    self.state.settings_focus = Some(SettingsFocus::LocationInput);
                    self.state.location_input_focused = true;
                }
            }
            Message::SubmitLocationInput | Message::DetectLocation => {
                let input = self.state.settings.location_input.clone();
                if let Some(coords) = self.state.location_resolver.detect(&input, now) {
                    self.state.user_location = Some(coords);
                    self.state.show_location = true;
                    self.state.settings.show_location = true;
                    self.state.settings.user_lat = Some(coords.lat);
                    self.state.settings.user_lon = Some(coords.lon);
                    controller::recenter_on_user(&mut self.state);
                }
                self.state.cache.save_settings(&self.state.settings);
            }
            Message::SettingsPointerPressed => {
                if self.state.show_settings_panel {
                    return iced::widget::operation::is_focused(
                        settings_widget::location_input_id(),
                    )
                    .map(Message::LocationInputFocusChanged);
                }
            }
            Message::LocationInputFocusChanged(focused) => {
                self.state.location_input_focused = focused;
                if self.state.show_settings_panel {
                    if focused {
                        self.state.settings_focus = Some(SettingsFocus::LocationInput);
                    } else if self.state.settings_focus == Some(SettingsFocus::LocationInput) {
                        self.state.settings_focus = None;
                    }
                }
            }
            Message::ForecastSearchChanged(s) => {
                self.state.fc_search_text = s;
            }
            Message::SubmitForecastSearch => {
                let q = self.state.fc_search_text.trim().to_string();
                if !q.is_empty() {
                    forecast::fire_geo(&q);
                    self.state.fc_geo_fired = true;
                }
            }
            Message::SelectGeoHit(idx) => {
                if let Some(hit) = self.state.fc_geo_hits.get(idx).cloned() {
                    self.state.forecast_place = hit.label;
                    self.state.forecast_coords = Some(hit.coords);
                    self.state.fc_geo_hits.clear();
                    self.state.forecast_error = None;
                    forecast::fire_forecast(hit.coords);
                    self.state.forecast_fetch_fired = true;
                }
            }
            Message::Tick => {
                self.poll_background(now);
            }
            Message::KeyPressed(key, mods) => {
                return self.handle_key(key, mods);
            }
            Message::WindowResized(_, _) | Message::Noop => {}
        }
        Task::none()
    }

    fn apply_settings_msg(&mut self, msg: SettingsMsg) {
        let s = &mut self.state.settings;
        let mut reraster = false;
        match msg {
            SettingsMsg::ToggleBorders => {
                s.show_borders = !s.show_borders;
                self.state.show_borders = s.show_borders;
            }
            SettingsMsg::ToggleWatches => {
                s.show_watches = !s.show_watches;
                self.state.show_watches = s.show_watches;
            }
            SettingsMsg::ToggleWarnings => {
                s.show_warnings = !s.show_warnings;
                self.state.show_warnings = s.show_warnings;
            }
            SettingsMsg::ToggleNhc => {
                s.show_nhc = !s.show_nhc;
                self.state.show_nhc_data = s.show_nhc;
            }
            SettingsMsg::ToggleModelTracks => {
                s.show_model_tracks = !s.show_model_tracks;
            }
            SettingsMsg::CycleAnimation => {
                s.animation_level = s.animation_level.next();
            }
            SettingsMsg::SetAnimation(v) => {
                s.animation_level = v;
            }
            SettingsMsg::CycleTdbz => {
                s.tdbz_kernel = s.tdbz_kernel.next();
                reraster = true;
            }
            SettingsMsg::SetTdbz(v) => {
                s.tdbz_kernel = v;
                reraster = true;
            }
            SettingsMsg::UseCurrentSite => {
                s.default_site = geo::RADAR_SITES[self.state.site_index].id.to_string();
            }
            SettingsMsg::ToggleDyslexicFont => {
                s.dyslexic_font = !s.dyslexic_font;
            }
            SettingsMsg::ToggleSweep => {
                s.show_sweep = !s.show_sweep;
            }
            SettingsMsg::ToggleScopeRings => {
                s.show_scope_rings = !s.show_scope_rings;
            }
            SettingsMsg::ToggleCcGate => {
                s.cc_gate_enabled = !s.cc_gate_enabled;
                reraster = true;
            }
            SettingsMsg::AdjustCcGate(d) => {
                s.cc_gate_threshold = (s.cc_gate_threshold + d).clamp(0.3, 0.99);
                reraster = true;
            }
            SettingsMsg::ToggleReflFloor => {
                s.refl_floor_enabled = !s.refl_floor_enabled;
                reraster = true;
            }
            SettingsMsg::AdjustReflFloor(d) => {
                s.refl_floor_dbz = (s.refl_floor_dbz + d).clamp(-10.0, 40.0);
                reraster = true;
            }
            SettingsMsg::ToggleVelSd => {
                s.vel_sd_censor_enabled = !s.vel_sd_censor_enabled;
                reraster = true;
            }
            SettingsMsg::AdjustVelSd(d) => {
                s.vel_sd_threshold = (s.vel_sd_threshold + d).clamp(1.0, 20.0);
                reraster = true;
            }
            SettingsMsg::ToggleVelDealias => {
                s.vel_dealias_enabled = !s.vel_dealias_enabled;
                reraster = true;
            }
            SettingsMsg::ToggleNonmetFuzzy => {
                s.nonmet_fuzzy_enabled = !s.nonmet_fuzzy_enabled;
                reraster = true;
            }
            SettingsMsg::AdjustNonmetThreshold(d) => {
                s.nonmet_threshold = (s.nonmet_threshold + d).clamp(0.1, 0.95);
                reraster = true;
            }
            SettingsMsg::ToggleGapFill => {
                s.refl_gap_fill_enabled = !s.refl_gap_fill_enabled;
                reraster = true;
            }
            SettingsMsg::ToggleMultiScaleTexture => {
                s.multi_scale_texture_enabled = !s.multi_scale_texture_enabled;
                reraster = true;
            }
            SettingsMsg::ToggleSunSpike => {
                s.sun_spike_removal_enabled = !s.sun_spike_removal_enabled;
                reraster = true;
            }
            SettingsMsg::ToggleMeltingLayer => {
                s.melting_layer_hint_enabled = !s.melting_layer_hint_enabled;
                reraster = true;
            }
            SettingsMsg::ToggleCenterOnLocation => {
                s.center_on_location = !s.center_on_location;
            }
        }
        if reraster {
            self.state.needs_reraster = true;
        }
        self.state.cache.save_settings(&self.state.settings);
    }

    fn handle_key(&mut self, key: Key, mods: keyboard::Modifiers) -> Task<Message> {
        // Settings uses an app-managed focus ring because iced's
        // `operation::focus_next`/`focus_previous` only traverse `Focusable`
        // widgets (`text_input`), not `button`.
        if self.state.show_settings_panel {
            match key {
                Key::Named(keyboard::key::Named::Escape) => {
                    return self.update(Message::CloseModal);
                }
                Key::Named(keyboard::key::Named::Tab) => {
                    let next = if mods.shift() {
                        self.state
                            .settings_focus
                            .map_or(SettingsFocus::LAST, SettingsFocus::prev)
                    } else {
                        self.state
                            .settings_focus
                            .map_or(SettingsFocus::FIRST, SettingsFocus::next)
                    };
                    self.state.settings_focus = Some(next);
                    return self.sync_settings_focus();
                }
                Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::Space) => {
                    if !self.state.location_input_focused
                        && let Some(msg) = self
                            .state
                            .settings_focus
                            .and_then(SettingsFocus::activate_message)
                    {
                        return self.update(msg);
                    }
                }
                _ => {}
            }
            return Task::none();
        }
        // Don't steal single-letter shortcuts while a dropdown search is open.
        if self.state.site_dropdown.is_open() {
            if matches!(key, Key::Named(keyboard::key::Named::Escape)) {
                self.state.site_dropdown.close();
            }
            return Task::none();
        }
        match key {
            Key::Named(keyboard::key::Named::Escape) => {
                if self.state.show_shortcuts
                    || self.state.alert_modal.is_some()
                    || !matches!(self.state.nhc_modal, NhcModal::None)
                {
                    return self.update(Message::CloseModal);
                } else if self.state.fullscreen {
                    return self.update(Message::ToggleFullscreen);
                }
            }
            Key::Named(keyboard::key::Named::F11) => {
                return self.update(Message::ToggleFullscreen);
            }
            Key::Named(keyboard::key::Named::ArrowLeft) => {
                return self.update(Message::PanBy(40.0, 0.0));
            }
            Key::Named(keyboard::key::Named::ArrowRight) => {
                return self.update(Message::PanBy(-40.0, 0.0));
            }
            Key::Named(keyboard::key::Named::ArrowUp) => {
                let next = self.state.tilt_index + 1;
                controller::select_tilt(&mut self.state, next);
            }
            Key::Named(keyboard::key::Named::ArrowDown) => {
                let prev = self.state.tilt_index.saturating_sub(1);
                controller::select_tilt(&mut self.state, prev);
            }
            Key::Character(c) => match c.as_str() {
                "1" => controller::select_product(&mut self.state, Product::Reflectivity),
                "2" => controller::select_product(&mut self.state, Product::Velocity),
                "3" => controller::select_product(&mut self.state, Product::SpectrumWidth),
                "4" => {
                    controller::select_product(&mut self.state, Product::DifferentialReflectivity)
                }
                "5" => controller::select_product(&mut self.state, Product::CorrelationCoefficient),
                "6" => controller::select_product(&mut self.state, Product::DifferentialPhase),
                "7" => {
                    controller::select_product(&mut self.state, Product::SpecificDifferentialPhase)
                }
                "r" | "R" => return self.update(Message::ResetView),
                "f" | "F" => {
                    let next = match self.state.view_mode {
                        ViewMode::Radar => ViewMode::Forecast,
                        ViewMode::Forecast => ViewMode::Radar,
                    };
                    return self.update(Message::SetViewMode(next));
                }
                "n" | "N" => return self.update(Message::ToggleNhcPanel),
                "b" | "B" => return self.update(Message::ToggleLayer(LayerToggle::Borders)),
                "a" | "A" => return self.update(Message::ToggleLayer(LayerToggle::Warnings)),
                "l" | "L" => return self.update(Message::ToggleShowLocation),
                "?" => return self.update(Message::ToggleShortcuts),
                "+" | "=" => {
                    return self.update(Message::ZoomAt {
                        factor: 1.2,
                        cursor: (640.0, 360.0),
                        viewport: (1280.0, 720.0),
                    });
                }
                "-" | "_" => {
                    return self.update(Message::ZoomAt {
                        factor: 1.0 / 1.2,
                        cursor: (640.0, 360.0),
                        viewport: (1280.0, 720.0),
                    });
                }
                _ => {}
            },
            _ => {}
        }
        Task::none()
    }

    fn poll_background(&mut self, now: f64) {
        let dt = (now - self.last_tick_secs).max(0.0) as f32;
        self.last_tick_secs = now;

        if self.state.settings.show_sweep {
            self.state.sweep_angle = (self.state.sweep_angle + dt * 45.0) % 360.0;
        }

        // Auto-expire toast
        if let Some(toast) = &self.state.toast
            && toast.opacity(now).is_none()
        {
            self.state.toast = None;
        }

        // Poll settings load
        if let Some(rx) = &mut self.state.pending_settings_load
            && let Ok(loaded) = rx.try_recv()
        {
            self.state.pending_settings_load = None;
            if let Some(s) = loaded {
                self.state.show_borders = s.show_borders;
                self.state.show_watches = s.show_watches;
                self.state.show_warnings = s.show_warnings;
                self.state.show_nhc_data = s.show_nhc_data;
                self.state.show_radar_data = s.show_radar_data;
                self.state.radar_panel_open = s.show_radar;
                self.state.show_location = s.show_location;
                if let (Some(lat), Some(lon)) = (s.user_lat, s.user_lon) {
                    self.state.user_location = Some(crate::location::Coords { lat, lon });
                }
                self.poll_interval_atomic
                    .store(s.poll_interval_secs, Ordering::Relaxed);
                self.state.settings = s;
                self.state.needs_reraster = true;
            }
        }

        // Poll site load
        if let Some(rx) = &mut self.state.pending_site_load
            && let Ok(loaded) = rx.try_recv()
        {
            self.state.pending_site_load = None;
            if let Some(site_id) = loaded
                && let Some(idx) = geo::RADAR_SITES.iter().position(|s| s.id == site_id)
                && idx != self.state.site_index
            {
                controller::select_site(&mut self.state, idx);
            }
        }

        // Poll cached scan load
        if let Some(rx) = &mut self.state.pending_load
            && let Ok(loaded) = rx.try_recv()
        {
            self.state.pending_load = None;
            if let Some(scan) = loaded
                && self.state.scan.is_none()
            {
                self.accept_scan(scan, " (cached)");
            }
        }

        // Poll demo scan load
        if let Some(rx) = &mut self.state.pending_demo
            && let Ok(res) = rx.try_recv()
        {
            self.state.pending_demo = None;
            match res {
                Ok(scan) => self.accept_scan(scan, ""),
                Err(e) => {
                    eprintln!("Demo load failed: {e}");
                    self.state.status_text = format!("Demo load failed: {e}");
                    controller::show_toast(
                        &mut self.state,
                        now,
                        toast_widget::ErrorKind::RadarData,
                    );
                }
            }
        }

        // Drain live radar worker messages (when not in demo mode)
        if self.state.demo.is_none() {
            while let Ok(msg) = self.state.worker_rx.try_recv() {
                match msg {
                    WorkerMessage::NewScan { site, scan } => {
                        let active_id = geo::RADAR_SITES[self.state.site_index].id;
                        if site == active_id {
                            self.state.cache.save_scan_compressed(&site, &scan);
                            self.accept_scan(*scan, "");
                        }
                    }
                    WorkerMessage::Status(s) => {
                        if self.state.scan.is_none() {
                            self.state.status_text = s;
                        }
                    }
                    WorkerMessage::Error(e) => {
                        eprintln!("Radar worker error: {e}");
                        controller::show_toast(
                            &mut self.state,
                            now,
                            toast_widget::ErrorKind::RadarData,
                        );
                    }
                }
            }
        }

        // Poll location resolver
        if let Some(coords) = self.state.location_resolver.poll(now) {
            self.state.user_location = Some(coords);
            self.state.settings.user_lat = Some(coords.lat);
            self.state.settings.user_lon = Some(coords.lon);
            self.state.cache.save_settings(&self.state.settings);
            if self.state.center_pending || self.state.settings.center_on_location {
                self.state.center_pending = false;
                controller::recenter_on_user(&mut self.state);
            }
        }

        // Poll forecast & geocoding
        if self.state.fc_geo_fired
            && let Some(res) = forecast::poll_geo(self.state.fc_search_text.trim())
        {
            self.state.fc_geo_fired = false;
            match res {
                Ok(hits) => self.state.fc_geo_hits = hits,
                Err(e) => self.state.forecast_error = Some(format!("{e}")),
            }
        }
        if self.state.forecast_fetch_fired
            && let Some(coords) = self.state.forecast_coords
            && let Some(res) = forecast::poll_forecast(coords)
        {
            self.state.forecast_fetch_fired = false;
            match res {
                Ok(mut fc) => {
                    fc.place = self.state.forecast_place.clone();
                    self.state.forecast = Some(fc);
                    self.state.forecast_error = None;
                }
                Err(e) => self.state.forecast_error = Some(format!("{e}")),
            }
        } else if !self.state.forecast_fetch_fired
            && self.state.forecast.is_none()
            && let Some(coords) = self.state.user_location
        {
            self.state.forecast_coords = Some(coords);
            self.state.forecast_place = format!("{:.2}, {:.2}", coords.lat, coords.lon);
            forecast::fire_forecast(coords);
            self.state.forecast_fetch_fired = true;
        }

        let Some(background) = self.background.as_mut() else {
            return;
        };

        // Background parse results + supervision + network polls
        let drained = self.parse_frame.drain(background);
        for parsed in drained.results {
            match parsed.result {
                Ok(ParsedData::Borders(rings))
                    if self.parse_frame.claim_borders(parsed.generation) =>
                {
                    borders::save_cached(&self.state.cache.storage(), &rings);
                    self.state.borders = rings;
                    self.state.borders_loaded = true;
                }
                Ok(ParsedData::Alerts(list))
                    if self.parse_frame.claim_alerts(parsed.generation) =>
                {
                    self.state.alerts = list;
                    self.state.alerts_loaded = true;
                }
                Ok(ParsedData::NhcMetadata(meta))
                    if self.parse_frame.claim_nhc(parsed.generation) =>
                {
                    self.state.nhc_fetch.accept_metadata(
                        meta.metas,
                        meta.gis_cone,
                        meta.gis_track,
                        meta.gis_points,
                        meta.gis_ww,
                    );
                }
                Ok(ParsedData::NhcPhase2(output))
                    if self.parse_frame.claim_nhc_phase2(parsed.generation) =>
                {
                    self.state
                        .nhc_fetch
                        .accept_phase2(*output, self.state.nhc_bundle.as_ref());
                }
                Ok(ParsedData::ADeck(guidance)) => {
                    let fetched_at = chrono::Utc::now().timestamp();
                    let _ = crate::adeck_fetch::apply_parse_result(
                        &mut self.state.adeck_fetch,
                        &mut self.state.model_guidance,
                        parsed.generation,
                        guidance,
                        fetched_at,
                    );
                }
                Ok(_) => {}
                Err(err) => {
                    if self.state.adeck_fetch.owns_generation(parsed.generation) {
                        if self
                            .state
                            .adeck_fetch
                            .parse_finished(
                                parsed.generation,
                                crate::adeck_fetch::ParseResult::Failed,
                            )
                            .is_some_and(|o| o.show_toast)
                        {
                            controller::show_toast(
                                &mut self.state,
                                now,
                                toast_widget::ErrorKind::Network,
                            );
                        }
                    } else {
                        let b = self.parse_frame.claim_borders(parsed.generation);
                        let a = self.parse_frame.claim_alerts(parsed.generation);
                        let n = self.parse_frame.claim_nhc(parsed.generation);
                        let n2 = self.parse_frame.claim_nhc_phase2(parsed.generation);
                        if n {
                            self.state.nhc_fetch.reject_metadata(err.clone());
                        }
                        if n2 {
                            self.state.nhc_fetch.reject_phase2(err.clone());
                        }
                        if b || a || n || n2 {
                            controller::show_toast(
                                &mut self.state,
                                now,
                                toast_widget::ErrorKind::Network,
                            );
                        }
                    }
                }
            }
        }

        let mut http_net = HttpNet;
        let now_inst = Instant::now();
        let fx = self.parse_frame.supervise(
            drained.disconnected,
            background,
            &mut self.state.adeck_fetch,
            &mut http_net,
            &mut self.state.nhc_fetch,
            &mut self.state.borders_fetch_fired,
            &mut self.state.alerts_fetch_fired,
            &mut self.state.nhc_fetch_fired,
            now_inst,
            now,
        );
        controller::apply_frame_effects(&mut self.state, now, fx);

        let parse_avail = self.parse_frame.availability(background);

        let fx = self.parse_frame.borders_step(
            background,
            &mut http_net,
            self.state.borders_loaded,
            &mut self.state.borders_fetch_fired,
            parse_avail,
            Instant::now(),
            now,
        );
        controller::apply_frame_effects(&mut self.state, now, fx);

        let fx = self.parse_frame.alerts_step(
            background,
            &mut http_net,
            self.state.alerts_loaded,
            &mut self.state.alerts_fetch_fired,
            &mut self.state.last_alert_poll,
            parse_avail,
            Instant::now(),
            now,
        );
        controller::apply_frame_effects(&mut self.state, now, fx);

        let (nhc_fx, nhc_result) = self.parse_frame.nhc_step(
            background,
            &mut self.state.nhc_fetch,
            &mut http_net,
            self.state.nhc_bundle.is_some(),
            &mut self.state.nhc_fetch_fired,
            &mut self.state.nhc_last_poll,
            self.state.settings.nhc_refresh_secs as f64,
            parse_avail,
            Instant::now(),
            now,
        );
        controller::apply_frame_effects(&mut self.state, now, nhc_fx);
        if let Some(Ok(nhc::NhcPoll::Complete(mut bundle))) = nhc_result {
            self.nhc_image_generation += 1;
            self.nhc_image_results.reset(self.nhc_image_generation);
            self.nhc_image_submit.clear();
            self.state.nhc_image_textures.clear();
            let mut seq = 0;
            for (storm_id, images) in &mut bundle.image_products {
                for img in images {
                    if let Some(bytes) = img.data.take() {
                        self.nhc_image_submit.push_back((
                            seq,
                            format!("{}:{}", storm_id, img.title),
                            bytes,
                        ));
                        seq += 1;
                    }
                }
            }
            if self.state.nhc_selected_storm >= bundle.metas.len() && !bundle.metas.is_empty() {
                self.state.nhc_selected_storm = 0;
            }
            self.state.nhc_bundle = Some(bundle);
        }

        if background.image_queue_has_capacity()
            && let Some((sequence, key, bytes)) = self.nhc_image_submit.pop_front()
        {
            let req = ImageDecodeRequest {
                generation: self.nhc_image_generation,
                sequence,
                key,
                bytes,
                submitted_at: Instant::now(),
            };
            if let Err(ImageSubmitError::Full(req)) = background.submit_image(req) {
                self.nhc_image_submit
                    .push_front((req.sequence, req.key, req.bytes));
            }
        }
        while let Some(res) = background.poll_image() {
            self.nhc_image_results.push(res);
        }
        if let Some(res) = self.nhc_image_results.pop_next()
            && let Ok(img) = res.result
        {
            self.state.nhc_image_textures.insert(
                res.key,
                ImageHandle::from_rgba(img.width, img.height, img.rgba),
            );
        }

        // Update spaghetti model projection cache
        let guidance_empty = self.state.model_guidance.is_empty();
        if controller::model_tracks_enabled(self.state.settings.show_model_tracks, guidance_empty) {
            let rev = self.state.model_guidance.revision();
            let needs_rebuild = self
                .state
                .model_projection
                .as_ref()
                .is_none_or(|(si, r, _)| *si != self.state.site_index || *r != rev);
            if needs_rebuild {
                let site = &geo::RADAR_SITES[self.state.site_index];
                let projected =
                    adeck_style::project_tracks(&self.state.model_guidance, site.lat, site.lon);
                self.state.model_projection = Some((self.state.site_index, rev, projected));
            }
        }

        // Submit radar rasterization if dirty and idle
        if self.state.needs_reraster
            && !self.raster_in_flight
            && let Some(scan) = &self.state.scan
        {
            let sweeps = scan.sweeps(self.state.product);
            if let Some(sweep) = sweeps.get(self.state.tilt_index).cloned() {
                let site = geo::RADAR_SITES[self.state.site_index].id.to_string();
                let cc_sweep = scan
                    .sweeps(Product::CorrelationCoefficient)
                    .iter()
                    .min_by(|a, b| {
                        (a.elevation_deg - sweep.elevation_deg)
                            .abs()
                            .total_cmp(&(b.elevation_deg - sweep.elevation_deg).abs())
                    })
                    .cloned();
                let zdr_sweep = scan
                    .sweeps(Product::DifferentialReflectivity)
                    .iter()
                    .min_by(|a, b| {
                        (a.elevation_deg - sweep.elevation_deg)
                            .abs()
                            .total_cmp(&(b.elevation_deg - sweep.elevation_deg).abs())
                    })
                    .cloned();
                let phidp_sweep = scan
                    .sweeps(Product::DifferentialPhase)
                    .iter()
                    .min_by(|a, b| {
                        (a.elevation_deg - sweep.elevation_deg)
                            .abs()
                            .total_cmp(&(b.elevation_deg - sweep.elevation_deg).abs())
                    })
                    .cloned();
                let qc = OwnedQcConfig {
                    tdbz_kernel_size: self.state.settings.tdbz_kernel.size() as usize,
                    cc_sweep,
                    cc_gate_enabled: self.state.settings.cc_gate_enabled,
                    cc_gate_threshold: self.state.settings.cc_gate_threshold,
                    refl_floor_enabled: self.state.settings.refl_floor_enabled,
                    refl_floor_dbz: self.state.settings.refl_floor_dbz,
                    vel_dealias_enabled: self.state.settings.vel_dealias_enabled,
                    vel_sd_censor_enabled: self.state.settings.vel_sd_censor_enabled,
                    vel_sd_threshold: self.state.settings.vel_sd_threshold,
                    zdr_sweep,
                    phidp_sweep,
                    nonmet_fuzzy_enabled: self.state.settings.nonmet_fuzzy_enabled,
                    nonmet_threshold: self.state.settings.nonmet_threshold,
                    refl_gap_fill_enabled: self.state.settings.refl_gap_fill_enabled,
                    multi_scale_texture_enabled: self.state.settings.multi_scale_texture_enabled,
                    sun_spike_removal_enabled: self.state.settings.sun_spike_removal_enabled,
                };
                let generation = self.raster_next_generation;
                self.raster_next_generation += 1;
                let req = RasterRequest {
                    generation,
                    site,
                    product: self.state.product,
                    sweep,
                    qc,
                    size_px: RASTER_SIZE_PX,
                    max_range_km: MAX_RANGE_KM,
                    submitted_at: Instant::now(),
                };
                if background.submit_raster(req).is_ok() {
                    self.raster_generation = generation;
                    self.raster_in_flight = true;
                    self.state.needs_reraster = false;
                }
            }
        }

        if let Some(res) = background.poll_raster() {
            self.raster_in_flight = false;
            let active_site = geo::RADAR_SITES[self.state.site_index].id;
            if raster_result_is_current(
                &res,
                self.raster_generation,
                active_site,
                self.state.product,
                self.state.needs_reraster,
            ) && let Ok((buf, report)) = res.result
            {
                let rgba = if self.state.product == Product::Reflectivity {
                    scope::colorize_value_field(&buf, &self.dbz_lut)
                } else {
                    buf
                };
                self.state.radar_image = Some(ImageHandle::from_rgba(
                    RASTER_SIZE_PX as u32,
                    RASTER_SIZE_PX as u32,
                    rgba,
                ));
                self.state.radar_version += 1;
                self.state.qc_report = report;
            }
        }
    }

    fn accept_scan(&mut self, scan: ScanData, suffix: &str) {
        self.state.melting_layer_hint = if self.state.settings.melting_layer_hint_enabled {
            melting_layer::detect(&scan.correlation_coefficient)
        } else {
            None
        };
        let sweep_count = scan.sweeps(self.state.product).len();
        if self.state.tilt_index >= sweep_count {
            self.state.tilt_index = 0;
        }
        self.state.scan = Some(scan);
        self.state.needs_reraster = true;
        controller::update_scan_status(&mut self.state, suffix);
    }

    pub fn view(&self) -> Element<'_, Message> {
        let now_unix = chrono::Utc::now().timestamp();
        views::view_root(&self.state, self.now_secs(), now_unix)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick = iced::time::every(Duration::from_millis(50)).map(|_| Message::Tick);
        let key_events = iced::event::listen_with(|event, status, _id| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if status == iced::event::Status::Ignored
                    || matches!(key, Key::Named(keyboard::key::Named::Escape)) =>
            {
                Some(Message::KeyPressed(key, modifiers))
            }
            _ => None,
        });
        if self.state.show_settings_panel {
            let pointer_events = iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => {
                    Some(Message::SettingsPointerPressed)
                }
                _ => None,
            });
            Subscription::batch([tick, key_events, pointer_events])
        } else {
            Subscription::batch([tick, key_events])
        }
    }
}

fn point_in_polygon(pt: (f32, f32), poly: &[(f32, f32)]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let (px, py) = pt;
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect =
            ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}
