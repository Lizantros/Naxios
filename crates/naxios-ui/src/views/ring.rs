use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::Message;

/// Smoothly animated GPU-accelerated Sprint Progress ring drawn via Iced Canvas.
pub struct SprintRing {
    pub progress: f32, // 0.0..=1.0 (eased)
    pub dark: bool,
    pub track_color: Color,
    pub arc_color: Color,
    pub fill_color: Color,
}

impl canvas::Program<Message> for SprintRing {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = (bounds.width.min(bounds.height) / 2.0) - 14.0;

        // Soft center tonal disc
        let disc = Path::circle(center, radius - 14.0);
        frame.fill(&disc, self.fill_color);

        // Background track ring
        let track = Path::circle(center, radius);
        frame.stroke(
            &track,
            Stroke::default().with_width(8.0).with_color(self.track_color),
        );

        // Animated progress arc (starts at 12 o'clock: -PI/2)
        let clamped = self.progress.clamp(0.0, 1.0);
        if clamped > 0.005 {
            let start = -std::f32::consts::FRAC_PI_2;
            let end = start + (clamped * std::f32::consts::TAU);
            let arc = Path::new(|b| {
                b.arc(canvas::path::Arc {
                    center,
                    radius,
                    start_angle: iced::Radians(start),
                    end_angle: iced::Radians(end),
                });
            });
            frame.stroke(
                &arc,
                Stroke::default()
                    .with_width(8.0)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_color(self.arc_color),
            );
        }

        vec![frame.into_geometry()]
    }
}

pub fn view_sprint_ring<'a>(progress: f32, dark: bool) -> Element<'a, Message> {
    let (track_color, arc_color, fill_color) = if dark {
        (
            naxios_design::rgba(0xFFFFFF, 0.12),
            naxios_design::hex(0x9A8CFF),
            naxios_design::rgba(0x1E2238, 0.85),
        )
    } else {
        (
            naxios_design::rgba(0x181B2C, 0.10),
            naxios_design::hex(0x1E2238),
            naxios_design::rgba(0xFFFFFF, 0.78),
        )
    };

    Canvas::new(SprintRing {
        progress,
        dark,
        track_color,
        arc_color,
        fill_color,
    })
    .width(Length::Fixed(248.0))
    .height(Length::Fixed(248.0))
    .into()
}
