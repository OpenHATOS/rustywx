//! Iced 0.14 view builders for `rustywx`.

use crate::adeck_style;
use crate::forecast::{self};
use crate::geo;
use crate::model::Product;
use crate::state::{AppState, NhcModal, ViewMode};
use crate::ui::charts::{IntensityChart, RainChart};
use crate::ui::message::{LayerToggle, Message, NhcOverlayKind, SettingsMsg};
use crate::ui::scope_canvas::ScopeCanvas;
use crate::ui::theme;
use crate::widgets::dropdown::DropdownOption;
use crate::widgets::glass_panel;
use crate::widgets::settings::{self as settings_widget, SettingsFocus};
use crate::widgets::shortcuts::SHORTCUT_SECTIONS;
use crate::widgets::{SYMBOL_FONT, nf};
use iced::widget::{
    Space, button, canvas, column, container, image, mouse_area, opaque, row, scrollable, stack,
    text, text_input,
};
use iced::{Alignment, Color, Element, Font, Length};

const PRODUCT_OPTIONS: &[(&str, Product)] = &[
    ("Reflectivity", Product::Reflectivity),
    ("Velocity", Product::Velocity),
    ("Spectrum Width", Product::SpectrumWidth),
    ("ZDR", Product::DifferentialReflectivity),
    ("CC", Product::CorrelationCoefficient),
    ("PhiDP", Product::DifferentialPhase),
    ("KDP", Product::SpecificDifferentialPhase),
];

fn icon_text<'a>(glyph: &'a str, size: f32, color: Color) -> iced::widget::Text<'a> {
    text(glyph).font(SYMBOL_FONT).size(size).color(color)
}

fn chip_btn<'a>(
    label: impl Into<Element<'a, Message>>,
    active: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(label)
        .padding([4, 8])
        .style(theme::chip_button_style(active))
        .on_press(on_press)
        .into()
}

pub fn view_root<'a>(state: &'a AppState, now_secs: f64, now_unix: i64) -> Element<'a, Message> {
    let font = theme::body_font(state.settings.dyslexic_font);
    let main_area: Element<'a, Message> = match state.view_mode {
        ViewMode::Radar => view_radar_screen(state, now_unix),
        ViewMode::Forecast => view_forecast_screen(state, font),
    };

    let mut layers: Vec<Element<'a, Message>> = Vec::new();
    if state.fullscreen {
        layers.push(main_area);
    } else {
        layers.push(
            column![
                view_top_bar(state, font),
                main_area,
                view_bottom_bar(state, font),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        );
    }

    // Dropdown overlays
    if !state.fullscreen && state.site_dropdown.is_open() {
        layers.push(view_site_dropdown_overlay(state, font));
    }
    if !state.fullscreen && state.tilt_dropdown.is_open() {
        layers.push(view_tilt_dropdown_overlay(state, font));
    }

    // Modals
    if state.show_settings_panel {
        layers.push(view_settings_modal(state, font));
    }
    if let Some(alert_modal) = &state.alert_modal {
        layers.push(view_alert_modal(alert_modal, font));
    }
    if !matches!(state.nhc_modal, NhcModal::None) {
        layers.push(view_nhc_modal(state, font));
    }
    if state.show_shortcuts {
        layers.push(view_shortcuts_modal(font));
    }

    // Toast banner
    if let Some(toast) = &state.toast
        && let Some(opacity) = toast.opacity(now_secs)
    {
        layers.push(view_toast(&toast.message, opacity, font));
    }

    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_top_bar<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let site = &geo::RADAR_SITES[state.site_index];
    let site_label = format!("{} — {}", site.id, site.name);
    let tilt_label = state
        .scan
        .as_ref()
        .and_then(|s| s.sweeps(state.product).get(state.tilt_index))
        .map(|sw| format!("{:.1}°", sw.elevation_deg))
        .unwrap_or_else(|| "Tilt".into());

    let radar_tab = chip_btn(
        row![
            icon_text(nf::RADAR, 13.0, glass_panel::ACCENT),
            text("Radar").font(font).size(12),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
        state.view_mode == ViewMode::Radar,
        Message::SetViewMode(ViewMode::Radar),
    );
    let forecast_tab = chip_btn(
        row![
            icon_text(nf::WX_PARTLY, 13.0, glass_panel::ACCENT),
            text("Forecast").font(font).size(12),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
        state.view_mode == ViewMode::Forecast,
        Message::SetViewMode(ViewMode::Forecast),
    );

    let site_btn = chip_btn(
        row![
            text(site_label).font(font).size(12),
            icon_text(
                if state.site_dropdown.is_open() {
                    nf::CHEVRON_UP
                } else {
                    nf::CHEVRON_DOWN
                },
                10.0,
                glass_panel::TEXT_MUTED,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        state.site_dropdown.is_open(),
        Message::ToggleSiteDropdown,
    );

    let tilt_btn = chip_btn(
        row![
            text(tilt_label).font(font).size(12),
            icon_text(
                if state.tilt_dropdown.is_open() {
                    nf::CHEVRON_UP
                } else {
                    nf::CHEVRON_DOWN
                },
                10.0,
                glass_panel::TEXT_MUTED,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        state.tilt_dropdown.is_open(),
        Message::ToggleTiltDropdown,
    );

    let radar_panel_btn = chip_btn(
        text("Controls").font(font).size(12),
        state.radar_panel_open,
        Message::ToggleRadarPanel,
    );
    let nhc_btn = chip_btn(
        row![
            icon_text(nf::HURRICANE, 13.0, glass_panel::ACCENT),
            text("NHC").font(font).size(12),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
        state.nhc_show_panel,
        Message::ToggleNhcPanel,
    );
    let loc_btn = chip_btn(
        text("Location").font(font).size(12),
        state.show_location,
        Message::ToggleShowLocation,
    );
    let refresh_btn = chip_btn(
        icon_text(nf::REFRESH, 12.0, glass_panel::TEXT_PRIMARY),
        false,
        Message::RefreshAll,
    );
    let settings_btn = chip_btn(
        icon_text(nf::GEAR, 13.0, glass_panel::TEXT_PRIMARY),
        state.show_settings_panel,
        Message::ToggleSettingsPanel,
    );
    let help_btn = chip_btn(
        text("?").font(font).size(12),
        state.show_shortcuts,
        Message::ToggleShortcuts,
    );
    let fs_btn = chip_btn(
        icon_text(nf::EXPAND, 12.0, glass_panel::TEXT_PRIMARY),
        state.fullscreen,
        Message::ToggleFullscreen,
    );

    container(
        row![
            radar_tab,
            forecast_tab,
            site_btn,
            tilt_btn,
            Space::new().width(Length::Fill),
            radar_panel_btn,
            nhc_btn,
            loc_btn,
            refresh_btn,
            settings_btn,
            help_btn,
            fs_btn,
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .style(theme::top_bar_style)
    .into()
}

fn view_bottom_bar<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let status = if state.status_text.is_empty() {
        "Waiting for radar volume…".to_string()
    } else {
        state.status_text.clone()
    };
    let zoom_txt = format!("Zoom {:.1}x", state.zoom);
    container(
        row![
            text(status)
                .font(font)
                .size(11)
                .color(glass_panel::TEXT_MUTED),
            Space::new().width(Length::Fill),
            text(zoom_txt)
                .font(font)
                .size(11)
                .color(glass_panel::TEXT_MUTED),
        ]
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .width(Length::Fill)
    .style(theme::top_bar_style)
    .into()
}

fn view_radar_screen<'a>(state: &'a AppState, now_unix: i64) -> Element<'a, Message> {
    let font = theme::body_font(state.settings.dyslexic_font);
    let model_tracks = state
        .model_projection
        .as_ref()
        .filter(|_| {
            crate::controller::model_tracks_enabled(
                state.settings.show_model_tracks,
                state.model_guidance.is_empty(),
            )
        })
        .map(|(_, _, tracks)| tracks.as_slice());

    let scope = canvas(ScopeCanvas {
        state,
        model_tracks,
        now_unix,
    })
    .width(Length::Fill)
    .height(Length::Fill);

    let mut layers: Vec<Element<'a, Message>> = vec![scope.into()];

    // Left floating radar controls panel
    if !state.fullscreen && state.radar_panel_open {
        layers.push(
            container(view_radar_panel(state, font))
                .padding(10)
                .align_x(Alignment::Start)
                .align_y(Alignment::Start)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        );
    }

    // Right floating NHC tropical panel
    if !state.fullscreen && state.nhc_show_panel {
        layers.push(
            container(view_nhc_panel(state, font))
                .padding(10)
                .align_x(Alignment::End)
                .align_y(Alignment::Start)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        );
    }

    // Bottom-left model legend when spaghetti tracks are enabled and non-empty
    if !state.fullscreen
        && crate::controller::model_tracks_enabled(
            state.settings.show_model_tracks,
            state.model_guidance.is_empty(),
        )
    {
        layers.push(
            container(view_model_legend(state, font, now_unix))
                .padding(10)
                .align_x(Alignment::Start)
                .align_y(Alignment::End)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        );
    }

    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_radar_panel<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let mut prod_col = column![
        text("PRODUCT")
            .font(font)
            .size(10)
            .color(glass_panel::TEXT_MUTED)
    ]
    .spacing(4);
    for &(label, product) in PRODUCT_OPTIONS {
        let active = state.product == product;
        prod_col = prod_col.push(
            button(text(label).font(font).size(12))
                .width(Length::Fill)
                .padding([5, 8])
                .style(theme::chip_button_style(active))
                .on_press(Message::SelectProduct(product)),
        );
    }

    let layer_row = |label: &'a str, active: bool, toggle: LayerToggle| {
        button(
            row![
                text(label).font(font).size(12),
                Space::new().width(Length::Fill),
                icon_text(
                    if active { nf::CHECK } else { "" },
                    10.0,
                    glass_panel::ACCENT
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([4, 8])
        .style(theme::chip_button_style(active))
        .on_press(Message::ToggleLayer(toggle))
    };

    let layers_col = column![
        text("LAYERS")
            .font(font)
            .size(10)
            .color(glass_panel::TEXT_MUTED),
        layer_row("Radar data", state.show_radar_data, LayerToggle::RadarData),
        layer_row("Borders", state.show_borders, LayerToggle::Borders),
        layer_row("Watches", state.show_watches, LayerToggle::Watches),
        layer_row("Warnings", state.show_warnings, LayerToggle::Warnings),
        layer_row("NHC tropical", state.show_nhc_data, LayerToggle::NhcData),
        layer_row(
            "Range rings",
            state.settings.show_scope_rings,
            LayerToggle::ScopeRings
        ),
        layer_row("Sweep line", state.settings.show_sweep, LayerToggle::Sweep),
    ]
    .spacing(4);

    let qc_removed = state
        .qc_report
        .gates_before
        .saturating_sub(state.qc_report.gates_after);
    let qc_line = text(format!(
        "QC: {}/{} gates kept ({} removed)",
        state.qc_report.gates_after, state.qc_report.gates_before, qc_removed
    ))
    .font(font)
    .size(10)
    .color(glass_panel::TEXT_MUTED);

    let reset_btn = button(text("Reset View (R)").font(font).size(11))
        .width(Length::Fill)
        .padding([4, 8])
        .style(theme::chip_button_style(false))
        .on_press(Message::ResetView);

    container(
        scrollable(
            column![prod_col, layers_col, qc_line, reset_btn]
                .spacing(10)
                .width(Length::Fixed(180.0)),
        )
        .height(Length::Shrink),
    )
    .padding(10)
    .max_height(580.0)
    .style(glass_panel::glass_style)
    .into()
}

fn view_nhc_panel<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let mut content = column![
        row![
            icon_text(nf::HURRICANE, 14.0, glass_panel::ACCENT),
            text("NHC Tropical").font(font).size(13),
            Space::new().width(Length::Fill),
            chip_btn(
                icon_text(nf::CLOSE, 11.0, glass_panel::TEXT_MUTED),
                false,
                Message::ToggleNhcPanel,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
    ]
    .spacing(8)
    .width(Length::Fixed(280.0));

    let Some(bundle) = &state.nhc_bundle else {
        content = content.push(
            text("Fetching NHC tropical data…")
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED),
        );
        return container(content)
            .padding(10)
            .style(glass_panel::glass_style)
            .into();
    };

    if bundle.metas.is_empty() {
        content = content.push(
            text("No active tropical cyclones.")
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED),
        );
        return container(content)
            .padding(10)
            .style(glass_panel::glass_style)
            .into();
    }

    // Storm selector chips
    let mut storm_row = row![].spacing(4);
    for (idx, meta) in bundle.metas.iter().enumerate() {
        storm_row = storm_row.push(chip_btn(
            text(meta.name.clone()).font(font).size(11),
            idx == state.nhc_selected_storm,
            Message::SelectNhcStorm(idx),
        ));
    }
    content = content.push(
        scrollable(storm_row).direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::default(),
        )),
    );

    if let Some(meta) = bundle.metas.get(state.nhc_selected_storm) {
        content = content.push(
            container(
                column![
                    text(format!("{} {}", meta.classification, meta.name))
                        .font(font)
                        .size(13),
                    text(format!(
                        "Max wind: {} kt  |  Pressure: {} mb",
                        meta.intensity_kt, meta.pressure_mb
                    ))
                    .font(font)
                    .size(11)
                    .color(glass_panel::TEXT_MUTED),
                    text(format!("Pos: {:.2}°, {:.2}°", meta.lat, meta.lon))
                        .font(font)
                        .size(11)
                        .color(glass_panel::TEXT_MUTED),
                ]
                .spacing(3),
            )
            .padding(8)
            .width(Length::Fill)
            .style(glass_panel::card_style),
        );

        let ov = &state.nhc_overlays;
        let ov_btn = |label: &'a str, active: bool, kind: NhcOverlayKind| {
            button(text(label).font(font).size(11))
                .padding([3, 6])
                .style(theme::chip_button_style(active))
                .on_press(Message::ToggleNhcOverlay(kind))
        };
        content = content.push(
            column![
                text("OVERLAYS")
                    .font(font)
                    .size(10)
                    .color(glass_panel::TEXT_MUTED),
                row![
                    ov_btn("Cone", ov.show_cone, NhcOverlayKind::Cone),
                    ov_btn("Track", ov.show_track, NhcOverlayKind::Track),
                    ov_btn("Points", ov.show_points, NhcOverlayKind::Points),
                ]
                .spacing(4),
                row![
                    ov_btn(
                        "Watches",
                        ov.show_watches_warnings,
                        NhcOverlayKind::WatchesWarnings
                    ),
                    ov_btn("Wind Prob", ov.show_wind_probs, NhcOverlayKind::WindProbs),
                ]
                .spacing(4),
                row![
                    ov_btn(
                        "Earliest",
                        ov.show_earliest_arrival,
                        NhcOverlayKind::EarliestArrival
                    ),
                    ov_btn(
                        "Most Likely",
                        ov.show_most_likely_arrival,
                        NhcOverlayKind::MostLikelyArrival
                    ),
                ]
                .spacing(4),
            ]
            .spacing(4),
        );

        // Text products
        if let Some((_, products)) = bundle
            .text_products
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&meta.id))
            && !products.is_empty()
        {
            let mut tp_col = column![
                text("ADVISORIES")
                    .font(font)
                    .size(10)
                    .color(glass_panel::TEXT_MUTED)
            ]
            .spacing(3);
            for prod in products.iter().take(6) {
                tp_col = tp_col.push(
                    button(text(prod.title.clone()).font(font).size(11))
                        .width(Length::Fill)
                        .padding([4, 6])
                        .style(theme::chip_button_style(false))
                        .on_press(Message::OpenNhcText {
                            title: prod.title.clone(),
                            content: prod.content.clone(),
                            url: prod.url.clone(),
                        }),
                );
            }
            content = content.push(tp_col);
        }

        // Intensity chart if model guidance exists for this storm
        if let Some(guidance) = state.model_guidance.get(&meta.id)
            && !guidance.intensity.is_empty()
        {
            content = content.push(
                column![
                    text("INTENSITY GUIDANCE (kt)")
                        .font(font)
                        .size(10)
                        .color(glass_panel::TEXT_MUTED),
                    canvas(IntensityChart {
                        series: &guidance.intensity
                    })
                    .width(Length::Fill)
                    .height(Length::Fixed(130.0)),
                ]
                .spacing(4),
            );
        }
    }

    container(scrollable(content).height(Length::Shrink))
        .padding(10)
        .max_height(580.0)
        .style(glass_panel::glass_style)
        .into()
}

fn view_model_legend<'a>(state: &'a AppState, font: Font, now_unix: i64) -> Element<'a, Message> {
    let cycle = state
        .model_guidance
        .earliest_cycle()
        .map(|g| adeck_style::format_cycle(g.init))
        .unwrap_or_else(|| "Model guidance".into());

    let mut col = column![
        text("Model tracks").font(font).size(11),
        text(cycle)
            .font(font)
            .size(10)
            .color(glass_panel::TEXT_MUTED),
    ]
    .spacing(3)
    .width(Length::Fixed(180.0));

    let _ = now_unix;
    for cat in adeck_style::WindCategory::LEGEND {
        let c = cat.rgb();
        let swatch = container(Space::new().width(14.0).height(4.0)).style(move |_t| {
            iced::widget::container::Style {
                background: Some(Color::from_rgb8(c[0], c[1], c[2]).into()),
                ..Default::default()
            }
        });
        col = col.push(
            row![swatch, text(cat.label()).font(font).size(10)]
                .spacing(6)
                .align_y(Alignment::Center),
        );
    }

    col = col.push(
        text(crate::widgets::model_legend::ATTRIBUTION)
            .font(font)
            .size(9)
            .color(glass_panel::TEXT_MUTED),
    );

    container(col)
        .padding(8)
        .style(glass_panel::glass_style)
        .into()
}

fn view_forecast_screen<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let search_bar = row![
        text_input("Search city or town…", &state.fc_search_text)
            .on_input(Message::ForecastSearchChanged)
            .on_submit(Message::SubmitForecastSearch)
            .font(font)
            .size(13)
            .padding(6)
            .style(theme::dark_input_style)
            .width(Length::Fixed(280.0)),
        chip_btn(
            text("Search").font(font).size(12),
            false,
            Message::SubmitForecastSearch,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut body = column![search_bar].spacing(12);

    if !state.fc_geo_hits.is_empty() {
        let mut hits_row = row![].spacing(6);
        for (idx, hit) in state.fc_geo_hits.iter().enumerate() {
            hits_row = hits_row.push(chip_btn(
                text(hit.label.clone()).font(font).size(11),
                false,
                Message::SelectGeoHit(idx),
            ));
        }
        body = body.push(
            scrollable(hits_row).direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default(),
            )),
        );
    }

    if let Some(err) = &state.forecast_error {
        body = body.push(
            text(err.clone())
                .font(font)
                .size(12)
                .color(Color::from_rgb8(240, 120, 120)),
        );
    }

    if let Some(fc) = &state.forecast {
        let (icon, cond) = forecast::wmo_icon(fc.current.code, fc.current.is_day);
        let place = if fc.place.is_empty() {
            state.forecast_place.clone()
        } else {
            fc.place.clone()
        };
        body = body.push(
            container(
                row![
                    icon_text(icon, 36.0, glass_panel::ACCENT),
                    column![
                        text(place).font(font).size(16),
                        text(format!("{:.0}°F — {}", fc.current.temp, cond))
                            .font(font)
                            .size(22),
                        text(format!(
                            "Feels {:.0}°F  |  Humidity {}%  |  Wind {:.0} mph",
                            fc.current.feels_like, fc.current.humidity, fc.current.wind
                        ))
                        .font(font)
                        .size(12)
                        .color(glass_panel::TEXT_MUTED),
                    ]
                    .spacing(4),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .padding(14)
            .width(Length::Fill)
            .style(glass_panel::card_style),
        );

        if !fc.hours.is_empty() {
            body = body.push(
                container(
                    column![
                        text("HOURLY RAIN CHANCE")
                            .font(font)
                            .size(11)
                            .color(glass_panel::TEXT_MUTED),
                        canvas(RainChart { hours: &fc.hours })
                            .width(Length::Fill)
                            .height(Length::Fixed(160.0)),
                    ]
                    .spacing(6),
                )
                .padding(12)
                .width(Length::Fill)
                .style(glass_panel::card_style),
            );
        }

        let mut days_row = row![].spacing(8);
        for day in &fc.days {
            let (d_icon, d_cond) = forecast::wmo_icon(day.code, true);
            days_row = days_row.push(
                container(
                    column![
                        text(day.weekday.clone()).font(font).size(12),
                        icon_text(d_icon, 22.0, glass_panel::ACCENT),
                        text(d_cond)
                            .font(font)
                            .size(10)
                            .color(glass_panel::TEXT_MUTED),
                        text(format!("{:.0}° / {:.0}°", day.hi, day.lo))
                            .font(font)
                            .size(12),
                        text(format!("{}% rain", day.precip_pct))
                            .font(font)
                            .size(10)
                            .color(glass_panel::TEXT_MUTED),
                    ]
                    .spacing(4)
                    .align_x(Alignment::Center),
                )
                .padding(10)
                .width(Length::FillPortion(1))
                .style(glass_panel::card_style),
            );
        }
        body = body.push(days_row);
    } else if state.forecast_fetch_fired {
        body = body.push(
            text("Loading forecast…")
                .font(font)
                .size(13)
                .color(glass_panel::TEXT_MUTED),
        );
    } else {
        body = body.push(
            text("Search for a location or enable location detection to load a 7-day forecast.")
                .font(font)
                .size(13)
                .color(glass_panel::TEXT_MUTED),
        );
    }

    container(scrollable(body).width(Length::Fill).height(Length::Fill))
        .padding(20)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_t| iced::widget::container::Style {
            background: Some(Color::from_rgb8(0x0b, 0x0f, 0x15).into()),
            text_color: Some(glass_panel::TEXT_PRIMARY),
            ..Default::default()
        })
        .into()
}

fn view_site_dropdown_overlay<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let options: Vec<DropdownOption> = geo::RADAR_SITES
        .iter()
        .enumerate()
        .map(|(i, s)| DropdownOption {
            source_index: i,
            label: format!("{} — {}", s.id, s.name),
            search_text: format!("{} {}", s.id, s.name),
        })
        .collect();
    let filtered = state.site_dropdown.filtered_indices(&options);
    let mut list = column![].spacing(2);
    for idx in filtered.into_iter().take(40) {
        let opt = &options[idx];
        list = list.push(
            button(text(opt.label.clone()).font(font).size(12))
                .width(Length::Fill)
                .padding([4, 8])
                .style(theme::chip_button_style(
                    opt.source_index == state.site_index,
                ))
                .on_press(Message::SelectSite(opt.source_index)),
        );
    }

    let panel = container(
        column![
            text_input("Filter sites…", state.site_dropdown.filter())
                .on_input(Message::SiteFilterChanged)
                .font(font)
                .size(12)
                .padding(5)
                .style(theme::dark_input_style),
            scrollable(list).height(Length::Fixed(260.0)),
        ]
        .spacing(6)
        .width(Length::Fixed(280.0)),
    )
    .padding(8)
    .style(glass_panel::glass_style);

    mouse_area(
        container(panel)
            .padding(iced::Padding {
                top: 44.0,
                left: 160.0,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::ToggleSiteDropdown)
    .into()
}

fn view_tilt_dropdown_overlay<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let mut list = column![].spacing(2).width(Length::Fixed(120.0));
    if let Some(scan) = &state.scan {
        for (i, sw) in scan.sweeps(state.product).iter().enumerate() {
            list = list.push(
                button(
                    text(format!("{:.1}°", sw.elevation_deg))
                        .font(font)
                        .size(12),
                )
                .width(Length::Fill)
                .padding([4, 8])
                .style(theme::chip_button_style(i == state.tilt_index))
                .on_press(Message::SelectTilt(i)),
            );
        }
    } else {
        list = list.push(
            text("No sweeps")
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED),
        );
    }

    let panel = container(scrollable(list).height(Length::Shrink))
        .padding(8)
        .max_height(240.0)
        .style(glass_panel::glass_style);

    mouse_area(
        container(panel)
            .padding(iced::Padding {
                top: 44.0,
                left: 450.0,
                right: 0.0,
                bottom: 0.0,
            })
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .on_press(Message::ToggleTiltDropdown)
    .into()
}

fn view_settings_modal<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let s = &state.settings;
    let rendered_controls = std::cell::Cell::new(0usize);
    let settings_btn = |label: Element<'a, Message>,
                        active: bool,
                        focus_target: SettingsFocus,
                        on_press: Message|
     -> Element<'a, Message> {
        rendered_controls.set(rendered_controls.get() + 1);
        let focused = state.settings_focus == Some(focus_target);
        button(label)
            .padding([4, 8])
            .style(theme::chip_button_style_focused(active, focused))
            .on_press(on_press)
            .into()
    };
    let toggle_row = |label: &'a str, val: bool, focus_target: SettingsFocus, msg: SettingsMsg| {
        row![
            text(label)
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED)
                .width(Length::Fixed(200.0)),
            settings_btn(
                text(if val { "On" } else { "Off" })
                    .font(font)
                    .size(11)
                    .into(),
                val,
                focus_target,
                Message::Settings(msg),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
    };
    let stepper_row = |label: &'a str,
                       enabled: bool,
                       val_txt: String,
                       toggle_focus: SettingsFocus,
                       dec_focus: SettingsFocus,
                       inc_focus: SettingsFocus,
                       toggle: SettingsMsg,
                       dec: SettingsMsg,
                       inc: SettingsMsg| {
        row![
            text(label)
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED)
                .width(Length::Fixed(200.0)),
            settings_btn(
                text(if enabled { "On" } else { "Off" })
                    .font(font)
                    .size(11)
                    .into(),
                enabled,
                toggle_focus,
                Message::Settings(toggle),
            ),
            settings_btn(
                text("-").font(font).size(11).into(),
                false,
                dec_focus,
                Message::Settings(dec),
            ),
            text(val_txt).font(font).size(12).width(Length::Fixed(48.0)),
            settings_btn(
                text("+").font(font).size(11).into(),
                false,
                inc_focus,
                Message::Settings(inc),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
    };

    let body = column![
        row![
            text("Settings").font(font).size(16),
            Space::new().width(Length::Fill),
            settings_btn(
                icon_text(nf::CLOSE, 12.0, glass_panel::TEXT_PRIMARY).into(),
                false,
                SettingsFocus::Close,
                Message::CloseModal,
            ),
        ]
        .align_y(Alignment::Center),
        toggle_row(
            "Show borders",
            s.show_borders,
            SettingsFocus::ShowBorders,
            SettingsMsg::ToggleBorders
        ),
        toggle_row(
            "Show watches",
            s.show_watches,
            SettingsFocus::ShowWatches,
            SettingsMsg::ToggleWatches
        ),
        toggle_row(
            "Show warnings",
            s.show_warnings,
            SettingsFocus::ShowWarnings,
            SettingsMsg::ToggleWarnings
        ),
        toggle_row(
            "Show NHC",
            s.show_nhc,
            SettingsFocus::ShowNhc,
            SettingsMsg::ToggleNhc
        ),
        toggle_row(
            "Spaghetti model tracks",
            s.show_model_tracks,
            SettingsFocus::SpaghettiModelTracks,
            SettingsMsg::ToggleModelTracks
        ),
        toggle_row(
            "Sweep line",
            s.show_sweep,
            SettingsFocus::SweepLine,
            SettingsMsg::ToggleSweep
        ),
        toggle_row(
            "Range rings",
            s.show_scope_rings,
            SettingsFocus::RangeRings,
            SettingsMsg::ToggleScopeRings
        ),
        toggle_row(
            "Dyslexic font",
            s.dyslexic_font,
            SettingsFocus::DyslexicFont,
            SettingsMsg::ToggleDyslexicFont
        ),
        row![
            text("Animation")
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED)
                .width(Length::Fixed(200.0)),
            settings_btn(
                text(format!("{:?}", s.animation_level))
                    .font(font)
                    .size(11)
                    .into(),
                false,
                SettingsFocus::Animation,
                Message::Settings(SettingsMsg::CycleAnimation),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            text("TDBZ clutter kernel")
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED)
                .width(Length::Fixed(200.0)),
            settings_btn(
                text(format!("{:?}", s.tdbz_kernel))
                    .font(font)
                    .size(11)
                    .into(),
                false,
                SettingsFocus::TdbzKernel,
                Message::Settings(SettingsMsg::CycleTdbz),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        stepper_row(
            "CC gate threshold",
            s.cc_gate_enabled,
            format!("{:.2}", s.cc_gate_threshold),
            SettingsFocus::CcGateToggle,
            SettingsFocus::CcGateDec,
            SettingsFocus::CcGateInc,
            SettingsMsg::ToggleCcGate,
            SettingsMsg::AdjustCcGate(-0.02),
            SettingsMsg::AdjustCcGate(0.02),
        ),
        stepper_row(
            "Reflectivity floor (dBZ)",
            s.refl_floor_enabled,
            format!("{:.0}", s.refl_floor_dbz),
            SettingsFocus::ReflFloorToggle,
            SettingsFocus::ReflFloorDec,
            SettingsFocus::ReflFloorInc,
            SettingsMsg::ToggleReflFloor,
            SettingsMsg::AdjustReflFloor(-1.0),
            SettingsMsg::AdjustReflFloor(1.0),
        ),
        stepper_row(
            "Velocity SD censor",
            s.vel_sd_censor_enabled,
            format!("{:.1}", s.vel_sd_threshold),
            SettingsFocus::VelSdToggle,
            SettingsFocus::VelSdDec,
            SettingsFocus::VelSdInc,
            SettingsMsg::ToggleVelSd,
            SettingsMsg::AdjustVelSd(-0.5),
            SettingsMsg::AdjustVelSd(0.5),
        ),
        toggle_row(
            "Velocity dealiasing",
            s.vel_dealias_enabled,
            SettingsFocus::VelDealias,
            SettingsMsg::ToggleVelDealias
        ),
        stepper_row(
            "Fuzzy non-met classifier",
            s.nonmet_fuzzy_enabled,
            format!("{:.2}", s.nonmet_threshold),
            SettingsFocus::NonmetFuzzyToggle,
            SettingsFocus::NonmetFuzzyDec,
            SettingsFocus::NonmetFuzzyInc,
            SettingsMsg::ToggleNonmetFuzzy,
            SettingsMsg::AdjustNonmetThreshold(-0.05),
            SettingsMsg::AdjustNonmetThreshold(0.05),
        ),
        toggle_row(
            "Reflectivity gap fill",
            s.refl_gap_fill_enabled,
            SettingsFocus::ReflGapFill,
            SettingsMsg::ToggleGapFill
        ),
        toggle_row(
            "Multi-scale texture",
            s.multi_scale_texture_enabled,
            SettingsFocus::MultiScaleTexture,
            SettingsMsg::ToggleMultiScaleTexture
        ),
        toggle_row(
            "Sun-spike removal",
            s.sun_spike_removal_enabled,
            SettingsFocus::SunSpikeRemoval,
            SettingsMsg::ToggleSunSpike
        ),
        toggle_row(
            "Melting-layer hint",
            s.melting_layer_hint_enabled,
            SettingsFocus::MeltingLayerHint,
            SettingsMsg::ToggleMeltingLayer
        ),
        row![
            text("Location (lat, lon or ZIP)")
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED)
                .width(Length::Fixed(200.0)),
            text_input("Auto / ZIP / lat, lon", &s.location_input)
                .id(settings_widget::location_input_id())
                .on_input(Message::LocationInputChanged)
                .on_submit(Message::SubmitLocationInput)
                .font(font)
                .size(12)
                .padding(5)
                .style(theme::dark_input_style)
                .width(Length::Fixed(160.0)),
            settings_btn(
                text("Detect").font(font).size(11).into(),
                false,
                SettingsFocus::DetectLocation,
                Message::DetectLocation,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            text(format!("Default site: {}", s.default_site))
                .font(font)
                .size(12)
                .color(glass_panel::TEXT_MUTED),
            Space::new().width(Length::Fill),
            settings_btn(
                text("Use Current Site").font(font).size(11).into(),
                false,
                SettingsFocus::UseCurrentSite,
                Message::Settings(SettingsMsg::UseCurrentSite),
            ),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .width(Length::Fixed(480.0));

    debug_assert_eq!(rendered_controls.get() + 1, SettingsFocus::ALL.len());

    let modal = container(
        scrollable(body)
            .id(settings_widget::scrollable_id())
            .height(Length::Shrink),
    )
    .padding(16)
    .max_height(560.0)
    .style(glass_panel::glass_style);

    opaque(
        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::modal_backdrop_style),
    )
}

fn view_alert_modal<'a>(alert: &'a crate::state::AlertModal, font: Font) -> Element<'a, Message> {
    let modal = container(
        column![
            row![
                text(alert.title.clone()).font(font).size(15),
                Space::new().width(Length::Fill),
                chip_btn(
                    icon_text(nf::CLOSE, 12.0, glass_panel::TEXT_PRIMARY),
                    false,
                    Message::CloseModal,
                ),
            ]
            .align_y(Alignment::Center),
            scrollable(text(alert.content.clone()).font(font).size(12))
                .height(Length::Fixed(360.0)),
        ]
        .spacing(10)
        .width(Length::Fixed(540.0)),
    )
    .padding(16)
    .style(glass_panel::glass_style);

    container(modal)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::modal_backdrop_style)
        .into()
}

fn view_nhc_modal<'a>(state: &'a AppState, font: Font) -> Element<'a, Message> {
    let body: Element<'a, Message> = match &state.nhc_modal {
        NhcModal::None => Space::new().into(),
        NhcModal::Text {
            title,
            content,
            url,
        } => column![
            row![
                text(title.clone()).font(font).size(15),
                Space::new().width(Length::Fill),
                chip_btn(
                    icon_text(nf::EXTERNAL_LINK, 11.0, glass_panel::ACCENT),
                    false,
                    Message::OpenExternalUrl(url.clone()),
                ),
                chip_btn(
                    icon_text(nf::CLOSE, 12.0, glass_panel::TEXT_PRIMARY),
                    false,
                    Message::CloseModal,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scrollable(text(content.clone()).font(font).size(12)).height(Length::Fixed(380.0)),
        ]
        .spacing(10)
        .width(Length::Fixed(580.0))
        .into(),
        NhcModal::Image { title, url } => {
            let img_el: Element<'a, Message> =
                if let Some(handle) = state.nhc_image_textures.get(url) {
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fixed(380.0))
                        .into()
                } else {
                    text("Image unavailable.")
                        .font(font)
                        .size(12)
                        .color(glass_panel::TEXT_MUTED)
                        .into()
                };
            column![
                row![
                    text(title.clone()).font(font).size(15),
                    Space::new().width(Length::Fill),
                    chip_btn(
                        icon_text(nf::CLOSE, 12.0, glass_panel::TEXT_PRIMARY),
                        false,
                        Message::CloseModal,
                    ),
                ]
                .align_y(Alignment::Center),
                img_el,
            ]
            .spacing(10)
            .width(Length::Fixed(580.0))
            .into()
        }
    };

    container(container(body).padding(16).style(glass_panel::glass_style))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::modal_backdrop_style)
        .into()
}

fn view_shortcuts_modal<'a>(font: Font) -> Element<'a, Message> {
    let mut sections_col = column![
        row![
            text("Keyboard Shortcuts").font(font).size(16),
            Space::new().width(Length::Fill),
            chip_btn(
                icon_text(nf::CLOSE, 12.0, glass_panel::TEXT_PRIMARY),
                false,
                Message::CloseModal,
            ),
        ]
        .align_y(Alignment::Center)
    ]
    .spacing(10)
    .width(Length::Fixed(460.0));

    for sec in SHORTCUT_SECTIONS {
        let mut sec_col = column![
            container(
                text(sec.title)
                    .font(font)
                    .size(12)
                    .color(glass_panel::TEXT_MUTED),
            )
            .padding([4, 8])
            .width(Length::Fill)
            .style(glass_panel::card_style),
        ]
        .spacing(4);
        for &(key, action) in sec.rows {
            sec_col = sec_col.push(
                row![
                    text(key)
                        .font(font)
                        .size(11)
                        .color(glass_panel::ACCENT)
                        .width(Length::Fixed(100.0)),
                    text(action).font(font).size(11),
                ]
                .spacing(10),
            );
        }
        sections_col = sections_col.push(sec_col);
    }

    let modal = container(scrollable(sections_col).height(Length::Shrink))
        .padding(16)
        .max_height(520.0)
        .style(glass_panel::glass_style);

    container(modal)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::modal_backdrop_style)
        .into()
}

fn view_toast<'a>(message: &'a str, opacity: f32, font: Font) -> Element<'a, Message> {
    let banner = button(
        row![
            icon_text(
                nf::WARNING,
                14.0,
                Color::from_rgba(
                    glass_panel::ACCENT.r,
                    glass_panel::ACCENT.g,
                    glass_panel::ACCENT.b,
                    opacity,
                )
            ),
            text(message)
                .font(font)
                .size(12)
                .color(Color::from_rgba(0.91, 0.88, 0.86, opacity)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([8, 14])
    .style(theme::chip_button_style(false))
    .on_press(Message::DismissToast);

    container(banner)
        .padding(iced::Padding {
            top: 52.0,
            ..Default::default()
        })
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Start)
        .into()
}
