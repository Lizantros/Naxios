pub mod icons;

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Gradient, Shadow, Theme, Vector};

/// Ethereal Spatial Liquid Glass design tokens (Aurora Lavender-Rose & Dark Obsidian Glass).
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

    // Aurora Liquid Glass Canvas stops (matching reference lavender -> mist -> blush rose)
    pub const AURORA_START: Color = hex(0x8D95C6);
    pub const AURORA_MID: Color = hex(0xABA4CA);
    pub const AURORA_END: Color = hex(0xD8B4C2);

    // Dark Obsidian Glass Canvas stops
    pub const DARK_START: Color = hex(0x141625);
    pub const DARK_MID: Color = hex(0x1E1D33);
    pub const DARK_END: Color = hex(0x2B223C);

    // Frosted Glass Surfaces
    pub const CANVAS: Color = hex(0x9A9EC9);
    pub const SIDEBAR: Color = rgba(0xFFFFFF, 0.14);
    pub const CARD: Color = rgba(0xFFFFFF, 0.16);
    pub const CARD_HOVER: Color = rgba(0xFFFFFF, 0.24);
    pub const SURFACE_ELEVATED: Color = rgba(0xFFFFFF, 0.22);
    pub const SURFACE_HOVER: Color = rgba(0xFFFFFF, 0.30);
    pub const ROW_HIGHLIGHT: Color = rgba(0xFFFFFF, 0.14);

    // Luminous Glass Borders
    pub const BORDER: Color = rgba(0xFFFFFF, 0.26);
    pub const BORDER_STRONG: Color = rgba(0xFFFFFF, 0.44);
    pub const GLASS_BORDER: Color = rgba(0xFFFFFF, 0.42);

    // Primary Luminous White Pill Accent (just like "Sleep Tips" CTA in reference)
    pub const LIME: Color = hex(0xFFFFFF);
    pub const LIME_HOVER: Color = rgba(0xFFFFFF, 0.90);
    pub const LIME_TEXT: Color = hex(0x232538);
    pub const LIME_BADGE_BG: Color = rgba(0xFFFFFF, 0.24);

    // Crisp High-Contrast Typography on Glass
    pub const TEXT_PRIMARY: Color = hex(0xFFFFFF);
    pub const TEXT_SECONDARY: Color = rgba(0xFFFFFF, 0.84);
    pub const TEXT_MUTED: Color = rgba(0xFFFFFF, 0.66);

    // Semantic (high-contrast soft luminous tones)
    pub const SUCCESS: Color = hex(0xB8F5D0);
    pub const SUCCESS_BG: Color = rgba(0x34D399, 0.22);
    pub const WARNING: Color = hex(0xFFE0B2);
    pub const DANGER: Color = hex(0xFFB4B4);
    pub const DANGER_BG: Color = rgba(0xF87171, 0.22);
    pub const INFO_PURPLE: Color = hex(0xE2D9FF);
    pub const INFO_BLUE: Color = hex(0xC7E2FF);

    // Modal & Overlay
    pub const MODAL_BACKDROP: Color = rgba(0x161828, 0.56);
    pub const MODAL_GLASS_TOP: Color = rgba(0x2A2D46, 0.94);
    pub const MODAL_GLASS_BOTTOM: Color = rgba(0x1E2036, 0.96);
}

pub fn naxios_theme() -> Theme {
    Theme::custom(
        "Naxios Aurora Glass".to_string(),
        iced::theme::Palette {
            background: palette::AURORA_START,
            text: palette::TEXT_PRIMARY,
            primary: palette::LIME,
            success: palette::SUCCESS,
            danger: palette::DANGER,
        },
    )
}

pub fn naxios_dark_theme() -> Theme {
    Theme::custom(
        "Naxios Dark Glass".to_string(),
        iced::theme::Palette {
            background: palette::DARK_START,
            text: palette::TEXT_PRIMARY,
            primary: palette::LIME,
            success: palette::SUCCESS,
            danger: palette::DANGER,
        },
    )
}

// ---- Spatial Atmospheric Canvas ----

pub fn aurora_canvas_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let (c0, c1, c2) = if dark {
            (palette::DARK_START, palette::DARK_MID, palette::DARK_END)
        } else {
            (palette::AURORA_START, palette::AURORA_MID, palette::AURORA_END)
        };
        let grad = Gradient::Linear(
            iced::gradient::Linear::new(2.35)
                .add_stop(0.0, c0)
                .add_stop(0.55, c1)
                .add_stop(1.0, c2),
        );
        container::Style {
            background: Some(Background::Gradient(grad)),
            ..Default::default()
        }
    }
}

pub fn canvas_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: None,
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: None,
        ..Default::default()
    }
}

/// Floating frosted vertical glass rail pill (matches the left floating pill in reference image).
pub fn floating_rail_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.16))),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.34),
            width: 1.0,
            radius: 28.0.into(),
        },
        shadow: Shadow {
            color: palette::rgba(0x1E1F36, 0.16),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

/// Airy Frosted Liquid Glass Card (22px radius, luminous hairline border, soft depth).
pub fn card_style(_theme: &Theme) -> container::Style {
    let grad = Gradient::Linear(
        iced::gradient::Linear::new(std::f32::consts::PI)
            .add_stop(0.0, palette::rgba(0xFFFFFF, 0.20))
            .add_stop(1.0, palette::rgba(0xFFFFFF, 0.11)),
    );
    container::Style {
        background: Some(Background::Gradient(grad)),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.30),
            width: 1.0,
            radius: 22.0.into(),
        },
        shadow: Shadow {
            color: palette::rgba(0x1E1F36, 0.12),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    }
}

/// Circular Frosted Glass Hero Medallion (matches the central 89% circle in reference image).
pub fn hero_medallion_outer_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.08))),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.32),
            width: 1.2,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn hero_medallion_inner_style(_theme: &Theme) -> container::Style {
    let grad = Gradient::Linear(
        iced::gradient::Linear::new(2.4)
            .add_stop(0.0, palette::rgba(0xFFFFFF, 0.28))
            .add_stop(1.0, palette::rgba(0xFFFFFF, 0.14)),
    );
    container::Style {
        background: Some(Background::Gradient(grad)),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.48),
            width: 1.4,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: palette::rgba(0x1E1F36, 0.20),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 30.0,
        },
        ..Default::default()
    }
}

pub fn board_card_style(_theme: &Theme) -> container::Style {
    card_style(_theme)
}

pub fn elevated_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.16))),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.28),
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

pub fn glass_pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.18))),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.36),
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn glass_modal_style(_theme: &Theme) -> container::Style {
    let grad = Gradient::Linear(
        iced::gradient::Linear::new(std::f32::consts::PI)
            .add_stop(0.0, palette::MODAL_GLASS_TOP)
            .add_stop(1.0, palette::MODAL_GLASS_BOTTOM),
    );
    container::Style {
        background: Some(Background::Gradient(grad)),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.36),
            width: 1.2,
            radius: 24.0.into(),
        },
        shadow: Shadow {
            color: palette::rgba(0x0B0C1A, 0.55),
            offset: Vector::new(0.0, 16.0),
            blur_radius: 40.0,
        },
        ..Default::default()
    }
}

pub fn kbd_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.16))),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.30),
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn divider_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.18))),
        ..Default::default()
    }
}

pub fn lime_underline_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::TEXT_PRIMARY)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn segment_done_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::TEXT_PRIMARY)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn segment_todo_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.22))),
        border: Border {
            radius: 999.0.into(),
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
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.12))),
        ..Default::default()
    }
}

pub fn pf_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.24))),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn avatar_box_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.24))),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn pill_badge_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::rgba(0xFFFFFF, 0.16))),
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.28),
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

// ---- Zero-Box-Hover Button Styles ----

/// Luminous White Pill CTA (matches "Sleep Tips" pill in reference image).
pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => palette::rgba(0xFFFFFF, 0.92),
        button::Status::Pressed => palette::rgba(0xFFFFFF, 0.82),
        _ => palette::LIME,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette::LIME_TEXT,
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: palette::rgba(0x1E1F36, 0.16),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
        ..Default::default()
    }
}

/// Frosted Glass Pill Secondary Button — smooth translucency shift, NO outer box.
pub fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => palette::rgba(0xFFFFFF, 0.26),
        button::Status::Pressed => palette::rgba(0xFFFFFF, 0.32),
        _ => palette::rgba(0xFFFFFF, 0.15),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette::TEXT_PRIMARY,
        border: Border {
            color: palette::rgba(0xFFFFFF, 0.32),
            width: 1.0,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

/// Circular floating rail icon button — active has a luminous pearl-white circle!
pub fn rail_icon_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if active {
            Some(Background::Color(palette::rgba(0xFFFFFF, 0.94)))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(palette::rgba(0xFFFFFF, 0.20)))
                }
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if active {
                palette::LIME_TEXT
            } else {
                palette::TEXT_PRIMARY
            },
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// Background-free subtle hover button (no ugly rectangular box!).
pub fn ghost_button(_theme: &Theme, status: button::Status) -> button::Style {
    let text_color = match status {
        button::Status::Hovered | button::Status::Pressed => palette::TEXT_PRIMARY,
        _ => palette::TEXT_SECONDARY,
    };
    button::Style {
        background: None,
        text_color,
        border: Border::default(),
        ..Default::default()
    }
}

/// Clean top navigation link — ZERO box/background on hover, crisp opacity & weight transition only.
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

/// Frosted Glass interactive card button (22px rounded, gentle glass brightening on hover).
pub fn card_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (
            palette::CARD_HOVER,
            palette::rgba(0xFFFFFF, 0.48),
        ),
        _ => (palette::CARD, palette::rgba(0xFFFFFF, 0.28)),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette::TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 20.0.into(),
        },
        ..Default::default()
    }
}

/// Completely transparent wrapper button (never draws a box around its child).
pub fn plain_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: palette::TEXT_PRIMARY,
        border: Border::default(),
        ..Default::default()
    }
}

pub fn nav_item_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    rail_icon_button(active)
}

pub fn row_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            Some(Background::Color(palette::rgba(0xFFFFFF, 0.20)))
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(palette::rgba(0xFFFFFF, 0.12)))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: palette::TEXT_PRIMARY,
            border: Border {
                radius: 14.0.into(),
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
            button::Status::Hovered => palette::TEXT_PRIMARY,
            _ => palette::TEXT_SECONDARY,
        },
        border: Border::default(),
        ..Default::default()
    }
}

pub fn input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => palette::rgba(0xFFFFFF, 0.72),
        text_input::Status::Hovered => palette::rgba(0xFFFFFF, 0.45),
        _ => palette::rgba(0xFFFFFF, 0.28),
    };
    text_input::Style {
        background: Background::Color(palette::rgba(0x181A2C, 0.34)),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 14.0.into(),
        },
        icon: palette::TEXT_MUTED,
        placeholder: palette::TEXT_MUTED,
        value: palette::TEXT_PRIMARY,
        selection: palette::rgba(0xFFFFFF, 0.26),
    }
}
