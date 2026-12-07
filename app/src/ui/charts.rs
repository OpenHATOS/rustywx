//! Iced `canvas::Program` charts for Forecast hourly rain probability and
//! NHC spaghetti-model intensity guidance.

use crate::adeck::IntensitySeries;
use crate::adeck_style;
use crate::forecast::Hour;
use crate::ui::message::Message;
use crate::widgets::glass_panel;
use iced::mouse;
use iced::widget::canvas::{self, Path, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

pub struct RainChart<'a> {
    pub hours: &'a [Hour],
}

impl canvas::Program<Message> for RainChart<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        if self.hours.is_empty() || w < 40.0 || h < 40.0 {
            return vec![frame.into_geometry()];
        }

        let pad_l = 34.0;
        let pad_r = 12.0;
        let pad_t = 12.0;
        let pad_b = 24.0;
        let plot_w = (w - pad_l - pad_r).max(1.0);
        let plot_h = (h - pad_t - pad_b).max(1.0);

        let grid_color = Color::from_rgba(1.0, 1.0, 1.0, 0.08);
        for pct in [0, 50, 100] {
            let y = pad_t + plot_h * (1.0 - pct as f32 / 100.0);
            frame.stroke(
                &Path::line(Point::new(pad_l, y), Point::new(pad_l + plot_w, y)),
                Stroke::default().with_color(grid_color).with_width(1.0),
            );
            frame.fill_text(Text {
                content: format!("{pct}%"),
                position: Point::new(4.0, y - 6.0),
                color: glass_panel::TEXT_MUTED,
                size: 10.0.into(),
                ..Text::default()
            });
        }

        let n = self.hours.len();
        let step_x = if n > 1 {
            plot_w / (n - 1) as f32
        } else {
            plot_w
        };

        let pts: Vec<Point> = self
            .hours
            .iter()
            .enumerate()
            .map(|(i, hr)| {
                let x = pad_l + i as f32 * step_x;
                let p = (hr.precip_pct.clamp(0, 100) as f32) / 100.0;
                let y = pad_t + plot_h * (1.0 - p);
                Point::new(x, y)
            })
            .collect();

        if pts.len() >= 2 {
            let area = Path::new(|b| {
                b.move_to(Point::new(pts[0].x, pad_t + plot_h));
                for &pt in &pts {
                    b.line_to(pt);
                }
                b.line_to(Point::new(pts.last().unwrap().x, pad_t + plot_h));
                b.close();
            });
            frame.fill(
                &area,
                Color::from_rgba(
                    glass_panel::ACCENT.r,
                    glass_panel::ACCENT.g,
                    glass_panel::ACCENT.b,
                    0.18,
                ),
            );

            let line = Path::new(|b| {
                b.move_to(pts[0]);
                for &pt in &pts[1..] {
                    b.line_to(pt);
                }
            });
            frame.stroke(
                &line,
                Stroke::default()
                    .with_color(glass_panel::ACCENT)
                    .with_width(2.0),
            );
        }

        let label_step = (n / 6).max(1);
        for (i, hr) in self.hours.iter().enumerate() {
            if i % label_step == 0 || i + 1 == n {
                let x = pad_l + i as f32 * step_x;
                frame.fill_text(Text {
                    content: hr.label.clone(),
                    position: Point::new((x - 10.0).max(0.0), pad_t + plot_h + 6.0),
                    color: glass_panel::TEXT_MUTED,
                    size: 10.0.into(),
                    ..Text::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

pub struct IntensityChart<'a> {
    pub series: &'a [IntensitySeries],
}

impl canvas::Program<Message> for IntensityChart<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        if self.series.is_empty() || w < 40.0 || h < 40.0 {
            return vec![frame.into_geometry()];
        }

        let pad_l = 34.0;
        let pad_r = 10.0;
        let pad_t = 10.0;
        let pad_b = 20.0;
        let plot_w = (w - pad_l - pad_r).max(1.0);
        let plot_h = (h - pad_t - pad_b).max(1.0);

        let max_tau = self
            .series
            .iter()
            .flat_map(|s| s.points.iter().map(|&(t, _)| t))
            .max()
            .unwrap_or(120)
            .max(24) as f32;
        let max_kt = self
            .series
            .iter()
            .flat_map(|s| s.points.iter().map(|&(_, v)| v))
            .max()
            .unwrap_or(100)
            .max(64) as f32;

        // Saffir-Simpson reference lines (34, 64, 96, 113, 137 kt)
        for kt in [34u32, 64, 96, 113, 137] {
            if (kt as f32) <= max_kt {
                let y = pad_t + plot_h * (1.0 - kt as f32 / max_kt);
                frame.stroke(
                    &Path::line(Point::new(pad_l, y), Point::new(pad_l + plot_w, y)),
                    Stroke::default()
                        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))
                        .with_width(1.0),
                );
                frame.fill_text(Text {
                    content: format!("{kt}"),
                    position: Point::new(2.0, y - 6.0),
                    color: glass_panel::TEXT_MUTED,
                    size: 9.0.into(),
                    ..Text::default()
                });
            }
        }

        for s in self.series {
            if s.points.len() < 2 {
                continue;
            }
            let color = if s.official {
                Color::WHITE
            } else {
                let peak = s.points.iter().map(|&(_, v)| v).max();
                let c = adeck_style::WindCategory::from_kt(peak).rgb();
                Color::from_rgba8(c[0], c[1], c[2], 200.0 / 255.0)
            };
            let width = if s.official { 2.2 } else { 1.2 };
            let path = Path::new(|b| {
                for (idx, &(tau, kt)) in s.points.iter().enumerate() {
                    let x = pad_l + (tau as f32 / max_tau) * plot_w;
                    let y = pad_t + plot_h * (1.0 - (kt as f32 / max_kt));
                    if idx == 0 {
                        b.move_to(Point::new(x, y));
                    } else {
                        b.line_to(Point::new(x, y));
                    }
                }
            });
            frame.stroke(&path, Stroke::default().with_color(color).with_width(width));
        }

        frame.fill_text(Text {
            content: "0h".into(),
            position: Point::new(pad_l, pad_t + plot_h + 4.0),
            color: glass_panel::TEXT_MUTED,
            size: 9.0.into(),
            ..Text::default()
        });
        frame.fill_text(Text {
            content: format!("{}h", max_tau as i32),
            position: Point::new((pad_l + plot_w - 22.0).max(pad_l), pad_t + plot_h + 4.0),
            color: glass_panel::TEXT_MUTED,
            size: 9.0.into(),
            ..Text::default()
        });

        let _ = Size::ZERO;
        vec![frame.into_geometry()]
    }
}
