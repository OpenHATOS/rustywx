//! Interactive Iced `canvas::Program` for the NEXRAD radar scope and all
//! geographic overlays (range rings, cities, borders, alerts, NHC, spaghetti).

use crate::adeck_style::{self, ProjectedTrack};
use crate::alerts;
use crate::cities;
use crate::geo;
use crate::scope::{self, MAX_RANGE_KM};
use crate::state::AppState;
use crate::ui::message::Message;
use iced::mouse;
use iced::widget::canvas::{self, Event, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use std::time::Instant;

#[inline]
fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba8(r, g, b, a as f32 / 255.0)
}

const STORM_PALETTE: [[u8; 4]; 6] = [
    [0xff, 0x52, 0x52, 255],
    [0xff, 0xab, 0x40, 255],
    [0xff, 0x40, 0x81, 255],
    [0x40, 0xc4, 0xff, 255],
    [0xb3, 0x88, 0xff, 255],
    [0x69, 0xf0, 0xae, 255],
];

pub struct ScopeCanvas<'a> {
    pub state: &'a AppState,
    pub model_tracks: Option<&'a [ProjectedTrack]>,
    pub now_unix: i64,
}

#[derive(Default)]
pub struct ScopeInteraction {
    dragging: bool,
    drag_moved: bool,
    last_cursor: Option<Point>,
    last_click_at: Option<Instant>,
    last_click_pos: Option<Point>,
}

impl canvas::Program<Message> for ScopeCanvas<'_> {
    type State = ScopeInteraction;

    fn update(
        &self,
        interaction: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let Event::Mouse(mouse_event) = event else {
            return None;
        };
        let viewport = (bounds.width, bounds.height);
        match mouse_event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                let pos = cursor.position_in(bounds)?;
                interaction.dragging = true;
                interaction.drag_moved = false;
                interaction.last_cursor = Some(pos);
                Some(canvas::Action::capture())
            }
            mouse::Event::CursorMoved { .. } => {
                if !interaction.dragging {
                    return None;
                }
                let pos = cursor.position_in(bounds)?;
                if let Some(prev) = interaction.last_cursor {
                    let dx = pos.x - prev.x;
                    let dy = pos.y - prev.y;
                    if dx.abs() > 1.0 || dy.abs() > 1.0 {
                        interaction.drag_moved = true;
                    }
                    interaction.last_cursor = Some(pos);
                    return Some(canvas::Action::publish(Message::PanBy(dx, dy)).and_capture());
                }
                interaction.last_cursor = Some(pos);
                None
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                if !interaction.dragging {
                    return None;
                }
                interaction.dragging = false;
                let was_drag = interaction.drag_moved;
                interaction.drag_moved = false;
                interaction.last_cursor = None;
                if was_drag {
                    return Some(canvas::Action::capture());
                }
                let pos = cursor.position_in(bounds)?;
                let now = Instant::now();
                let is_double = interaction
                    .last_click_at
                    .zip(interaction.last_click_pos)
                    .is_some_and(|(t, p)| {
                        now.duration_since(t).as_secs_f32() < 0.35
                            && (pos.x - p.x).hypot(pos.y - p.y) < 12.0
                    });
                if is_double {
                    interaction.last_click_at = None;
                    interaction.last_click_pos = None;
                    Some(
                        canvas::Action::publish(Message::ScopeDoubleClick {
                            pos: (pos.x, pos.y),
                            viewport,
                        })
                        .and_capture(),
                    )
                } else {
                    interaction.last_click_at = Some(now);
                    interaction.last_click_pos = Some(pos);
                    Some(
                        canvas::Action::publish(Message::ScopeClick {
                            pos: (pos.x, pos.y),
                            viewport,
                        })
                        .and_capture(),
                    )
                }
            }
            mouse::Event::WheelScrolled { delta } => {
                let pos = cursor.position_in(bounds)?;
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 60.0,
                };
                if y.abs() < 1e-4 {
                    return None;
                }
                let factor = if y > 0.0 { 1.15 } else { 1.0 / 1.15 };
                Some(
                    canvas::Action::publish(Message::ZoomAt {
                        factor,
                        cursor: (pos.x, pos.y),
                        viewport,
                    })
                    .and_capture(),
                )
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _interaction: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let sw = bounds.width;
        let sh = bounds.height;
        if sw < 2.0 || sh < 2.0 {
            return vec![frame.into_geometry()];
        }

        // Observatory dark background
        frame.fill_rectangle(
            Point::ORIGIN,
            bounds.size(),
            Color::from_rgb8(0x09, 0x0d, 0x12),
        );

        let site = &geo::RADAR_SITES[self.state.site_index];
        let side = sw.min(sh);
        let px_per_km = (side / 2.0) / MAX_RANGE_KM * self.state.zoom;
        let center_x = sw / 2.0 + self.state.pan_km.0 * px_per_km;
        let center_y = sh / 2.0 + self.state.pan_km.1 * px_per_km;

        // 1. Radar raster image
        if self.state.show_radar_data
            && let Some(handle) = &self.state.radar_image
        {
            let tex_size = side * self.state.zoom;
            let rect = Rectangle::new(
                Point::new(center_x - tex_size / 2.0, center_y - tex_size / 2.0),
                Size::new(tex_size, tex_size),
            );
            frame.draw_image(rect, canvas::Image::new(handle.clone()));
        }

        // 2. Range rings & cardinal spokes
        if self.state.settings.show_scope_rings {
            let grid_color = Color::from_rgb8(0x2a, 0x3a, 0x2f);
            let grid_text_color = Color::from_rgb8(0x5f, 0x8a, 0x6a);
            let mut ring_km = 50.0;
            while ring_km <= MAX_RANGE_KM {
                frame.stroke(
                    &Path::circle(Point::new(center_x, center_y), ring_km * px_per_km),
                    Stroke::default().with_color(grid_color).with_width(1.0),
                );
                frame.fill_text(Text {
                    content: format!("{ring_km:.0} km"),
                    position: Point::new(center_x + 4.0, center_y - ring_km * px_per_km - 14.0),
                    color: grid_text_color,
                    size: 12.0.into(),
                    ..Text::default()
                });
                ring_km += 50.0;
            }
            for (azimuth, label) in [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")] {
                let (dx, dy) = geo::polar_to_offset(azimuth, MAX_RANGE_KM, px_per_km);
                frame.stroke(
                    &Path::line(
                        Point::new(center_x, center_y),
                        Point::new(center_x + dx, center_y + dy),
                    ),
                    Stroke::default().with_color(grid_color).with_width(1.0),
                );
                let (lx, ly) = geo::polar_to_offset(azimuth, MAX_RANGE_KM * 0.96, px_per_km);
                frame.fill_text(Text {
                    content: label.into(),
                    position: Point::new(center_x + lx - 5.0, center_y + ly - 8.0),
                    color: grid_text_color,
                    size: 12.0.into(),
                    ..Text::default()
                });
            }
        }

        // 3. Station marker at center
        frame.fill(
            &Path::circle(Point::new(center_x, center_y), 4.0),
            Color::WHITE,
        );
        frame.fill_text(Text {
            content: site.id.into(),
            position: Point::new(center_x + 8.0, center_y - 6.0),
            color: Color::WHITE,
            size: 13.0.into(),
            ..Text::default()
        });

        // 4. City markers with collision avoidance
        let city_color = rgba8(0xdd, 0xdd, 0xaa, 230);
        let min_pop = cities::min_population_for_zoom(self.state.zoom);
        let cull_margin = 80.0;
        let mut candidates: Vec<(&str, f32, f32, i64)> = Vec::new();
        for city in cities::cities().iter() {
            if city.pop < min_pop {
                continue;
            }
            let km = geo::point_to_km_offset(site.lat, site.lon, (city.lat, city.lon));
            let cx = center_x + km.x * px_per_km;
            let cy = center_y + km.y * px_per_km;
            if cx < -cull_margin
                || cx > sw + cull_margin
                || cy < -cull_margin
                || cy > sh + cull_margin
            {
                continue;
            }
            candidates.push((city.name.as_str(), cx, cy, city.pop));
        }
        candidates.sort_unstable_by_key(|&(_, _, _, pop)| std::cmp::Reverse(pop));
        let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
        for (name, cx, cy, _) in &candidates {
            let est_w = name.chars().count() as f32 * 7.5;
            let est_h = 14.0;
            let lx = cx + 8.0;
            let ly = cy - 16.0;
            let box_x = lx - 6.0;
            let box_y = ly - 6.0;
            let bw = est_w + 12.0;
            let bh = est_h + 12.0;
            if placed.iter().any(|&(px0, py0, px1, py1)| {
                box_x < px1 && box_x + bw > px0 && box_y < py1 && box_y + bh > py0
            }) {
                continue;
            }
            frame.fill(&Path::circle(Point::new(*cx, *cy), 2.5), city_color);
            frame.fill_text(Text {
                content: (*name).into(),
                position: Point::new(lx, ly),
                color: city_color,
                size: 12.0.into(),
                ..Text::default()
            });
            placed.push((box_x, box_y, box_x + bw, box_y + bh));
        }

        // 5. Other radar site markers (when radar panel is open)
        if self.state.radar_panel_open && self.state.show_radar_data {
            let site_color = rgba8(0x0d, 0xc5, 0xb8, 220);
            let margin = 60.0;
            for other in geo::RADAR_SITES.iter() {
                if other.id == site.id {
                    continue;
                }
                let (sx, sy) = scope::project_site(
                    other.lat,
                    other.lon,
                    site,
                    self.state.pan_km,
                    self.state.zoom,
                    (sw, sh),
                );
                if sx < -margin || sx > sw + margin || sy < -margin || sy > sh + margin {
                    continue;
                }
                frame.fill(&Path::circle(Point::new(sx, sy), 4.5), site_color);
                frame.stroke(
                    &Path::circle(Point::new(sx, sy), 4.5),
                    Stroke::default()
                        .with_color(rgba8(255, 255, 255, 180))
                        .with_width(1.2),
                );
                frame.fill_text(Text {
                    content: other.id.into(),
                    position: Point::new(sx + 8.0, sy - 7.0),
                    color: site_color,
                    size: 11.0.into(),
                    ..Text::default()
                });
            }
        }

        // 6. State borders & coastlines
        if self.state.show_borders {
            let border_color = rgba8(0x8b, 0x73, 0x55, 180);
            let margin = 50.0;
            for ring in &self.state.borders {
                for pair in ring.windows(2) {
                    let a_km = geo::point_to_km_offset(site.lat, site.lon, pair[0]);
                    let b_km = geo::point_to_km_offset(site.lat, site.lon, pair[1]);
                    let ax = center_x + a_km.x * px_per_km;
                    let ay = center_y + a_km.y * px_per_km;
                    let bx = center_x + b_km.x * px_per_km;
                    let by = center_y + b_km.y * px_per_km;
                    if (ax < -margin && bx < -margin)
                        || (ax > sw + margin && bx > sw + margin)
                        || (ay < -margin && by < -margin)
                        || (ay > sh + margin && by > sh + margin)
                    {
                        continue;
                    }
                    frame.stroke(
                        &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                        Stroke::default().with_color(border_color).with_width(1.0),
                    );
                }
            }
        }

        // 7. Melting-layer hint ring
        if let Some(hint) = &self.state.melting_layer_hint {
            let r_px = hint.range_km * px_per_km;
            if r_px >= 4.0 {
                let color = rgba8(0x70, 0xb8, 0xd8, 175);
                let n_segs = 72usize;
                for i in (0..n_segs).step_by(2) {
                    let a0 = (i as f32 / n_segs as f32) * std::f32::consts::TAU;
                    let a1 = ((i + 1) as f32 / n_segs as f32) * std::f32::consts::TAU;
                    frame.stroke(
                        &Path::line(
                            Point::new(center_x + r_px * a0.cos(), center_y + r_px * a0.sin()),
                            Point::new(center_x + r_px * a1.cos(), center_y + r_px * a1.sin()),
                        ),
                        Stroke::default().with_color(color).with_width(1.5),
                    );
                }
            }
        }

        // 8. NWS watches & warnings
        if self.state.show_watches || self.state.show_warnings {
            let margin = 100.0;
            let mut placed_alerts: Vec<(f32, f32, f32, f32)> = Vec::new();
            for is_warning_pass in [false, true] {
                if (!is_warning_pass && !self.state.show_watches)
                    || (is_warning_pass && !self.state.show_warnings)
                {
                    continue;
                }
                for alert in &self.state.alerts {
                    if !alerts::is_watch(&alert.event) != is_warning_pass {
                        continue;
                    }
                    let c = alert.color;
                    let color = rgba8(c[0], c[1], c[2], c[3]);
                    let mut best_ring_len = 0usize;
                    let mut best_centroid = None;
                    for ring in &alert.rings {
                        if ring.len() < 2 {
                            continue;
                        }
                        let mut sum_x = 0.0f32;
                        let mut sum_y = 0.0f32;
                        let mut n = 0usize;
                        for pair in ring.windows(2) {
                            let a_km = geo::point_to_km_offset(site.lat, site.lon, pair[0]);
                            let b_km = geo::point_to_km_offset(site.lat, site.lon, pair[1]);
                            let ax = center_x + a_km.x * px_per_km;
                            let ay = center_y + a_km.y * px_per_km;
                            let bx = center_x + b_km.x * px_per_km;
                            let by = center_y + b_km.y * px_per_km;
                            sum_x += ax;
                            sum_y += ay;
                            n += 1;
                            if (ax < -margin && bx < -margin)
                                || (ax > sw + margin && bx > sw + margin)
                                || (ay < -margin && by < -margin)
                                || (ay > sh + margin && by > sh + margin)
                            {
                                continue;
                            }
                            frame.stroke(
                                &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                                Stroke::default().with_color(color).with_width(2.0),
                            );
                        }
                        if n > best_ring_len {
                            best_ring_len = n;
                            best_centroid = Some((sum_x / n as f32, sum_y / n as f32));
                        }
                    }
                    if let Some((lx, ly)) = best_centroid {
                        if lx < -margin || lx > sw + margin || ly < -margin || ly > sh + margin {
                            continue;
                        }
                        let label = alert.event.to_uppercase();
                        let tw = label.chars().count() as f32 * 7.2;
                        let th = 14.0;
                        let bx0 = lx - tw / 2.0 - 4.0;
                        let by0 = ly - th / 2.0 - 4.0;
                        let bw = tw + 8.0;
                        let bh = th + 8.0;
                        if placed_alerts.iter().any(|&(px0, py0, px1, py1)| {
                            bx0 < px1 && bx0 + bw > px0 && by0 < py1 && by0 + bh > py0
                        }) {
                            continue;
                        }
                        frame.fill_rectangle(
                            Point::new(bx0, by0),
                            Size::new(bw, bh),
                            rgba8(0x0b, 0x0e, 0x14, 200),
                        );
                        frame.fill_text(Text {
                            content: label,
                            position: Point::new(bx0 + 4.0, by0 + 3.0),
                            color,
                            size: 11.0.into(),
                            ..Text::default()
                        });
                        placed_alerts.push((bx0, by0, bx0 + bw, by0 + bh));
                    }
                }
            }
        }

        // 9. NHC + Spaghetti models
        if self.state.show_nhc_data
            && let Some(bundle) = &self.state.nhc_bundle
        {
            if let Some(tracks) = self.model_tracks {
                self.draw_model_tracks(
                    &mut frame, tracks, bundle, center_x, center_y, px_per_km, sw, sh,
                );
            }
            self.draw_nhc(
                &mut frame, bundle, site, center_x, center_y, px_per_km, sw, sh,
            );
        }

        // 10. User location marker
        if self.state.show_location
            && let Some(user) = self.state.user_location
        {
            let off = geo::point_to_km_offset(site.lat, site.lon, (user.lat, user.lon));
            let x = center_x + off.x * px_per_km;
            let y = center_y + off.y * px_per_km;
            let cyan = Color::from_rgb8(0, 220, 220);
            frame.stroke(
                &Path::line(Point::new(x - 10.0, y), Point::new(x + 10.0, y)),
                Stroke::default().with_color(cyan).with_width(2.0),
            );
            frame.stroke(
                &Path::line(Point::new(x, y - 10.0), Point::new(x, y + 10.0)),
                Stroke::default().with_color(cyan).with_width(2.0),
            );
            frame.fill(&Path::circle(Point::new(x, y), 4.0), cyan);
            frame.stroke(
                &Path::circle(Point::new(x, y), 9.0),
                Stroke::default().with_color(cyan).with_width(1.5),
            );
        }

        // 11. Optional radar sweep line
        if self.state.settings.show_sweep {
            let (dx, dy) = geo::polar_to_offset(self.state.sweep_angle, MAX_RANGE_KM, px_per_km);
            frame.stroke(
                &Path::line(
                    Point::new(center_x, center_y),
                    Point::new(center_x + dx, center_y + dy),
                ),
                Stroke::default()
                    .with_color(rgba8(0x0d, 0xc5, 0xb8, 90))
                    .with_width(1.5),
            );
        }

        vec![frame.into_geometry()]
    }
}

impl ScopeCanvas<'_> {
    #[allow(clippy::too_many_arguments)]
    fn draw_model_tracks(
        &self,
        frame: &mut canvas::Frame<Renderer>,
        tracks: &[ProjectedTrack],
        bundle: &crate::nhc::NhcBundle,
        center_x: f32,
        center_y: f32,
        px_per_km: f32,
        sw: f32,
        sh: f32,
    ) {
        let margin = 80.0;
        let to_px = |km: geo::Vec2| (center_x + km.x * px_per_km, center_y + km.y * px_per_km);
        let mut placed: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut labels: Vec<(&str, f32, f32, f32)> = Vec::new();

        for track in tracks {
            let has_official = adeck_style::gis_track_shown_for(
                &track.storm_id,
                &bundle.metas,
                &bundle.gis_storms,
                self.state.nhc_overlays.show_track,
                track.cycle_unix,
            );
            if track.group == crate::adeck::ModelGroup::Official && has_official {
                continue;
            }
            let (min_x, min_y) = to_px(track.min_km);
            let (max_x, max_y) = to_px(track.max_km);
            if max_x < -margin || min_x > sw + margin || max_y < -margin || min_y > sh + margin {
                continue;
            }
            let alpha_mult = adeck_style::track_alpha_mult(track, self.now_unix);
            let pts: Vec<(f32, f32)> = track.km.iter().map(|&k| to_px(k)).collect();
            let style = adeck_style::track_style(track.group);
            let width = style.width_px;
            let dashed = style.dash.is_some();
            for (i, pair) in pts.windows(2).enumerate() {
                let (ax, ay) = pair[0];
                let (bx, by) = pair[1];
                let c =
                    adeck_style::segment_rgba(track.group, track.vmax_kt[i], track.vmax_kt[i + 1]);
                let a = ((c[3] as f32) * alpha_mult).round().clamp(0.0, 255.0) as u8;
                let color = rgba8(c[0], c[1], c[2], a);
                if dashed {
                    for (t0, t1) in [(0.0f32, 0.35), (0.55, 0.90)] {
                        frame.stroke(
                            &Path::line(
                                Point::new(ax + (bx - ax) * t0, ay + (by - ay) * t0),
                                Point::new(ax + (bx - ax) * t1, ay + (by - ay) * t1),
                            ),
                            Stroke::default().with_color(color).with_width(width),
                        );
                    }
                } else {
                    frame.stroke(
                        &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                        Stroke::default().with_color(color).with_width(width),
                    );
                }
            }
            if let Some(&(ex, ey)) = pts.last()
                && ex >= -margin
                && ex <= sw + margin
                && ey >= -margin
                && ey <= sh + margin
            {
                labels.push((track.tech.as_str(), ex, ey, alpha_mult));
            }
        }

        for (text, x, y, alpha_mult) in labels {
            let tw = text.chars().count() as f32 * 6.5;
            let th = 12.0;
            let bx = x + 4.0 - 6.0;
            let by = y - 16.0 - 6.0;
            let bw = tw + 12.0;
            let bh = th + 12.0;
            if placed
                .iter()
                .any(|&(px0, py0, px1, py1)| bx < px1 && bx + bw > px0 && by < py1 && by + bh > py0)
            {
                continue;
            }
            let a = (230.0 * alpha_mult).round().clamp(0.0, 255.0) as u8;
            frame.fill_text(Text {
                content: text.into(),
                position: Point::new(x + 4.0, y - 16.0),
                color: rgba8(0xe8, 0xe0, 0xdc, a),
                size: 11.0.into(),
                ..Text::default()
            });
            placed.push((bx, by, bx + bw, by + bh));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_nhc(
        &self,
        frame: &mut canvas::Frame<Renderer>,
        bundle: &crate::nhc::NhcBundle,
        site: &geo::RadarSite,
        center_x: f32,
        center_y: f32,
        px_per_km: f32,
        sw: f32,
        sh: f32,
    ) {
        let overlays = &self.state.nhc_overlays;
        let margin = 120.0;
        let project = scope::site_projector(site, center_x, center_y, px_per_km);

        if overlays.show_wind_probs {
            for contour in bundle
                .wind_probs_34kt
                .iter()
                .chain(bundle.wind_probs_50kt.iter())
                .chain(bundle.wind_probs_64kt.iter())
            {
                let c = crate::nhc::wind_prob_color(contour.prob_high);
                let color = rgba8(c[0], c[1], c[2], c[3]);
                for path in &contour.paths {
                    for ((ax, ay), (bx, by)) in
                        scope::contour_path_segments(path, &project, sw, sh, margin)
                    {
                        frame.stroke(
                            &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                            Stroke::default().with_color(color).with_width(1.5),
                        );
                    }
                }
            }
        }
        if overlays.show_earliest_arrival {
            let color = rgba8(0x40, 0xc4, 0xff, 200);
            for contour in &bundle.earliest_arrival {
                for path in &contour.paths {
                    for ((ax, ay), (bx, by)) in
                        scope::contour_path_segments(path, &project, sw, sh, margin)
                    {
                        frame.stroke(
                            &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                            Stroke::default().with_color(color).with_width(1.5),
                        );
                    }
                }
            }
        }
        if overlays.show_most_likely_arrival {
            let color = rgba8(0x00, 0xe6, 0x76, 200);
            for contour in &bundle.most_likely_arrival {
                for path in &contour.paths {
                    for ((ax, ay), (bx, by)) in
                        scope::contour_path_segments(path, &project, sw, sh, margin)
                    {
                        frame.stroke(
                            &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                            Stroke::default().with_color(color).with_width(1.5),
                        );
                    }
                }
            }
        }

        for (storm_idx, gis) in bundle.gis_storms.iter().enumerate() {
            let sc = STORM_PALETTE[storm_idx % STORM_PALETTE.len()];
            let line_color = rgba8(sc[0], sc[1], sc[2], sc[3]);
            if overlays.show_cone {
                let cone_color = rgba8(sc[0], sc[1], sc[2], 140);
                for poly in &gis.cone {
                    let pts: Vec<_> = poly.iter().copied().map(&project).collect();
                    for pair in pts.windows(2) {
                        frame.stroke(
                            &Path::line(
                                Point::new(pair[0].0, pair[0].1),
                                Point::new(pair[1].0, pair[1].1),
                            ),
                            Stroke::default().with_color(cone_color).with_width(2.0),
                        );
                    }
                }
            }
            if overlays.show_watches_warnings {
                for (ring, kind) in &gis.watches_warnings {
                    let wc = crate::nhc::watch_warning_color(kind);
                    let ww_color = rgba8(wc[0], wc[1], wc[2], wc[3]);
                    for pair in ring.windows(2) {
                        let (ax, ay) = project(pair[0]);
                        let (bx, by) = project(pair[1]);
                        frame.stroke(
                            &Path::line(Point::new(ax, ay), Point::new(bx, by)),
                            Stroke::default().with_color(ww_color).with_width(3.5),
                        );
                    }
                }
            }
            if overlays.show_track {
                for ring in &gis.track {
                    if ring.len() < 2 {
                        continue;
                    }
                    let pts: Vec<_> = ring.iter().copied().map(&project).collect();
                    for pair in pts.windows(2) {
                        frame.stroke(
                            &Path::line(
                                Point::new(pair[0].0, pair[0].1),
                                Point::new(pair[1].0, pair[1].1),
                            ),
                            Stroke::default().with_color(line_color).with_width(2.5),
                        );
                    }
                }
            }
            if overlays.show_points {
                for (idx, (lat, lon, label)) in gis.points.iter().enumerate() {
                    let (px, py) = project((*lat, *lon));
                    let is_current = idx == 0;
                    let pt_color = if is_current { Color::WHITE } else { line_color };
                    let r = if is_current { 6.0 } else { 4.0 };
                    frame.fill(&Path::circle(Point::new(px, py), r), pt_color);
                    if !label.is_empty() {
                        frame.fill_text(Text {
                            content: label.clone(),
                            position: Point::new(px + r + 4.0, py - 6.0),
                            color: rgba8(0xf0, 0xf0, 0xf0, 230),
                            size: 11.0.into(),
                            ..Text::default()
                        });
                    }
                }
            }
        }
    }
}
