pub mod icons;

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Gradient, Shadow, Theme, Vector};

/// Exact Figma color tokens from Nexus · Refonte (Dark Graphite & Lime)
pub mod palette {
    use iced::Color;

    pub const fn hex(v: u32) -> Color {
        Color::from_rgb(
            ((v >> 16) & 0xFF) as f32 / 255.0,
            ((v >> 8) & 0xFF) as f32 / 255.0,
            (v & 0xFF) as f32 / 255.0,
        )
    }

    pub const fn rgba(v: u32, a: f32) -> Color {
        Color::from_rgba(
            ((v >> 16) & 0xFF) as f32 / 255.0,
            ((v >> 8) & 0xFF) as f32 / 255.0,
            (v & 0xFF) as f32 / 255.0,
            a,
        )
    }

    // Surfaces
    pub const CANVAS: Color = hex(0x111213);
    pub const SIDEBAR: Color = hex(0x161718);
    pub const CARD: Color = hex(0x191A1C);
    pub const SURFACE_ELEVATED: Color = hex(0x202224);
    pub const SURFACE_HOVER: Color = hex(0x26292B);
    pub const ROW_HIGHLIGHT: Color = hex(0x1E2022);

    // Borders
    pub const BORDER: Color = hex(0x2C2E30);
    pub const BORDER_STRONG: Color = hex(0x404345);
    pub const GLASS_BORDER: Color = rgba(0xDCE6D7, 0.45);

    // Accents
    pub const LIME: Color = hex(0xD8F993);
    pub const LIME_HOVER: Color = hex(0xE4FCAD);
    pub const LIME_TEXT: Color = hex(0x192015);
    pub const LIME_BADGE_BG: Color = hex(0x26311F);

    // Typography
    pub const TEXT_PRIMARY: Color = hex(0xF1F2EF);
    pub const TEXT_SECONDARY: Color = hex(0xC0C3BE);
    pub const TEXT_MUTED: Color = hex(0x9A9F99);

    // Semantic
    pub const SUCCESS: Color = hex(0x88D498);
    pub const SUCCESS_BG: Color = rgba(0x22A06B, 0.16);
    pub const WARNING: Color = hex(0xE6B683);
    pub const DANGER: Color = hex(0xE57A7A);
    pub const DANGER_BG: Color = rgba(0xE57A7A, 0.14);
    pub const INFO_PURPLE: Color = hex(0xA99AF9);
    pub const INFO_BLUE: Color = hex(0x7FB4FF);

    // Glass
    pub const GLASS_TOP: Color = rgba(0x373C3B, 0.35);
    pub const GLASS_BOTTOM: Color = rgba(0x1C1E20, 0.40);
    pub const MODAL_BACKDROP: Color = rgba(0x0B0C0D, 0.72);
}

pub fn naxios_theme() -> Theme {
    Theme::custom(
        "Naxios Dark".to_string(),
        iced::theme::Palette {
            background: palette::CANVAS,
            text: palette::TEXT_PRIMARY,
            primary: palette::LIME,
            success: palette::SUCCESS,
            danger: palette::DANGER,
        },
    )
}

pub fn naxios_light_theme() -> Theme {
    Theme::custom(
        "Naxios Light".to_string(),
        iced::theme::Palette {
            background: palette::hex(0xF4F5F3),
            text: palette::hex(0x161816),
            primary: palette::hex(0x4C6B22),
            success: palette::hex(0x267D60),
            danger: palette::hex(0xC94545),
        },
    )
}

// ---- Container styles ----

pub fn canvas_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::CANVAS)),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::SIDEBAR)),
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::CARD)),
        border: Border {
            color: palette::BORDER,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn board_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::CARD)),
        border: Border {
            color: palette::BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn elevated_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::SURFACE_ELEVATED)),
        border: Border {
            color: palette::BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn glass_pill_style(_theme: &Theme) -> container::Style {
    let grad = Gradient::Linear(
        iced::gradient::Linear::new(std::f32::consts::PI)
            .add_stop(0.0, palette::GLASS_TOP)
            .add_stop(1.0, palette::GLASS_BOTTOM),
    );
    container::Style {
        background: Some(Background::Gradient(grad)),
        border: Border {
            color: palette::GLASS_BORDER,
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: palette::rgba(0x000000, 0.35),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 10.0,
        },
        ..Default::default()
    }
}

pub fn glass_modal_style(_theme: &Theme) -> container::Style {
    let grad = Gradient::Linear(
        iced::gradient::Linear::new(std::f32::consts::PI)
            .add_stop(0.0, palette::rgba(0x282C2B, 0.96))
            .add_stop(1.0, palette::rgba(0x161718, 0.98)),
    );
    container::Style {
        background: Some(Background::Gradient(grad)),
        border: Border {
            color: palette::GLASS_BORDER,
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: palette::rgba(0x000000, 0.65),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 32.0,
        },
        ..Default::default()
    }
}

pub fn kbd_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::hex(0x1D201F))),
        border: Border {
            color: palette::BORDER_STRONG,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn divider_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::BORDER)),
        ..Default::default()
    }
}

pub fn lime_underline_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::LIME)),
        ..Default::default()
    }
}

pub fn segment_done_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::LIME)),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn segment_todo_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::BORDER)),
        border: Border {
            radius: 2.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn diff_add_row_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::SUCCESS_BG)),
        ..Default::default()
    }
}

pub fn diff_del_row_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::DANGER_BG)),
        ..Default::default()
    }
}

pub fn diff_hunk_row_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::hex(0x1E2124))),
        ..Default::default()
    }
}

pub fn pf_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::LIME_BADGE_BG)),
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn avatar_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::hex(0x353936))),
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn pill_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::SURFACE_ELEVATED)),
        border: Border {
            color: palette::BORDER,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

// ---- Button styles ----

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => palette::LIME_HOVER,
        _ => palette::LIME,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette::LIME_TEXT,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => palette::SURFACE_HOVER,
        _ => palette::SURFACE_ELEVATED,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette::TEXT_PRIMARY,
        border: Border {
            color: palette::BORDER_STRONG,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => Some(Background::Color(palette::SURFACE_ELEVATED)),
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: palette::TEXT_SECONDARY,
        border: Border {
            radius: 7.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Clean transparent button for project tabs — NEVER draws a clunky grey box on hover,
/// only smoothly brightens text color while keeping the crisp bottom hairline indicator.
pub fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let text_color = if active {
            palette::TEXT_PRIMARY
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => palette::TEXT_PRIMARY,
                _ => palette::TEXT_MUTED,
            }
        };
        button::Style {
            background: None,
            text_color,
            border: Border::default(),
            ..Default::default()
        }
    }
}

/// Transparent wrapper button for clickable cards — subtle border glow on hover instead of grey fill.
pub fn card_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (
            palette::hex(0x1E2022),
            palette::BORDER_STRONG,
        ),
        _ => (palette::CARD, palette::BORDER),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette::TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

/// Completely transparent button (for glass pill wrapper etc.)
pub fn plain_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: palette::TEXT_PRIMARY,
        ..Default::default()
    }
}

pub fn nav_item_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            Some(Background::Color(palette::SURFACE_ELEVATED))
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(palette::CARD))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: if active {
                palette::TEXT_PRIMARY
            } else {
                palette::TEXT_SECONDARY
            },
            border: Border {
                color: if active { palette::BORDER } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn row_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(palette::ROW_HIGHLIGHT))
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(palette::CARD))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: palette::TEXT_PRIMARY,
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn link_lime_button(_theme: &Theme, status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: match status {
            button::Status::Hovered => palette::LIME_HOVER,
            _ => palette::LIME,
        },
        ..Default::default()
    }
}

pub fn input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => palette::LIME,
        text_input::Status::Hovered => palette::BORDER_STRONG,
        _ => palette::BORDER,
    };
    text_input::Style {
        background: Background::Color(palette::CARD),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 8.0.into(),
        },
        icon: palette::TEXT_MUTED,
        placeholder: palette::TEXT_MUTED,
        value: palette::TEXT_PRIMARY,
        selection: palette::LIME_BADGE_BG,
    }
}
