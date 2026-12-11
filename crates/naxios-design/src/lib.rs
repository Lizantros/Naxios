pub mod icons;

use iced::widget::{button, container, scrollable, text_input};
use iced::{Background, Border, Color, Gradient, Shadow, Theme, Vector};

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

/// Theme-aware high-contrast color tokens (WCAG AA/AAA on both Aurora Light and Dark Glass).
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent_bg: Color,
    pub accent_text: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub info_purple: Color,
    pub info_blue: Color,
}

impl Colors {
    pub const fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::aurora()
        }
    }

    /// Light Aurora Liquid Glass: deep slate ink on milky frosted glass (contrast > 10:1).
    pub const fn aurora() -> Self {
        Self {
            dark: false,
            text_primary: hex(0x181B2C),
            text_secondary: hex(0x3B405A),
            text_muted: hex(0x5E6480),
            accent_bg: hex(0x1E2238),
            accent_text: hex(0xFFFFFF),
            success: hex(0x0E6B47),
            warning: hex(0x9A5810),
            danger: hex(0xB52B3B),
            info_purple: hex(0x4E3DA8),
            info_blue: hex(0x1F5BA8),
        }
    }

    /// Dark Obsidian Glass: crisp pearl white on deep twilight glass (contrast > 11:1).
    pub const fn dark() -> Self {
        Self {
            dark: true,
            text_primary: hex(0xF4F5FA),
            text_secondary: hex(0xC0C5DA),
            text_muted: hex(0x8D94B0),
            accent_bg: hex(0xFFFFFF),
            accent_text: hex(0x181B2C),
            success: hex(0x7CE6B5),
            warning: hex(0xF6C482),
            danger: hex(0xF59393),
            info_purple: hex(0xC1B5FF),
            info_blue: hex(0x95C5FF),
        }
    }
}

/// Legacy palette module (maps to Aurora Light high-contrast defaults for any static lookups).
pub mod palette {
    use super::{hex, rgba};
    use iced::Color;

    pub const AURORA_START: Color = hex(0xC2C8E6);
    pub const AURORA_MID: Color = hex(0xD8D1E6);
    pub const AURORA_END: Color = hex(0xECD5DF);

    pub const DARK_START: Color = hex(0x111322);
    pub const DARK_MID: Color = hex(0x181A2E);
    pub const DARK_END: Color = hex(0x241D38);

    pub const TEXT_PRIMARY: Color = hex(0x181B2C);
    pub const TEXT_SECONDARY: Color = hex(0x3B405A);
    pub const TEXT_MUTED: Color = hex(0x5E6480);

    pub const LIME: Color = hex(0x1E2238);
    pub const LIME_TEXT: Color = hex(0xFFFFFF);

    pub const SUCCESS: Color = hex(0x0E6B47);
    pub const SUCCESS_BG: Color = rgba(0x16A34A, 0.14);
    pub const WARNING: Color = hex(0x9A5810);
    pub const DANGER: Color = hex(0xB52B3B);
    pub const DANGER_BG: Color = rgba(0xDC2626, 0.13);
    pub const INFO_PURPLE: Color = hex(0x4E3DA8);
    pub const INFO_BLUE: Color = hex(0x1F5BA8);

    pub const MODAL_BACKDROP: Color = rgba(0x101222, 0.50);
}

fn is_dark(theme: &Theme) -> bool {
    theme.palette().background.r < 0.25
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
            text: hex(0xF4F5FA),
            primary: hex(0xFFFFFF),
            success: hex(0x7CE6B5),
            danger: hex(0xF59393),
        },
    )
}

// ---- Theme-aware Spatial Atmospheric Canvas & Glass Surfaces ----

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
    container::Style::default()
}

pub fn floating_rail_style(theme: &Theme) -> container::Style {
    if is_dark(theme) {
        container::Style {
            background: Some(Background::Color(rgba(0x1E2136, 0.84))),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            shadow: Shadow {
                color: rgba(0x000000, 0.28),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        }
    } else {
        container::Style {
            background: Some(Background::Color(rgba(0xFFFFFF, 0.74))),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            shadow: Shadow {
                color: rgba(0x232645, 0.08),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        }
    }
}

/// Borderless tonal surface — separates cleanly by background nuance, ZERO white outline.
pub fn card_style(theme: &Theme) -> container::Style {
    if is_dark(theme) {
        container::Style {
            background: Some(Background::Color(rgba(0x1C1F34, 0.88))),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            shadow: Shadow {
                color: rgba(0x000000, 0.22),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            ..Default::default()
        }
    } else {
        container::Style {
            background: Some(Background::Color(rgba(0xFFFFFF, 0.78))),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            shadow: Shadow {
                color: rgba(0x181B2C, 0.05),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 14.0,
            },
            ..Default::default()
        }
    }
}

pub fn hero_medallion_outer_style(theme: &Theme) -> container::Style {
    let (bg, border) = if is_dark(theme) {
        (rgba(0xFFFFFF, 0.05), rgba(0xFFFFFF, 0.22))
    } else {
        (rgba(0xFFFFFF, 0.34), rgba(0xFFFFFF, 0.78))
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border,
            width: 1.5,
            radius: 999.0.into(),
        },
        ..Default::default()
    }
}

pub fn hero_medallion_inner_style(theme: &Theme) -> container::Style {
    if is_dark(theme) {
        let grad = Gradient::Linear(
            iced::gradient::Linear::new(2.4)
                .add_stop(0.0, rgba(0xFFFFFF, 0.14))
                .add_stop(1.0, rgba(0xFFFFFF, 0.06)),
        );
        container::Style {
            background: Some(Background::Gradient(grad)),
            border: Border {
                color: rgba(0xFFFFFF, 0.28),
                width: 1.4,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: rgba(0x000000, 0.35),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 30.0,
            },
            ..Default::default()
        }
    } else {
        let grad = Gradient::Linear(
            iced::gradient::Linear::new(2.4)
                .add_stop(0.0, rgba(0xFFFFFF, 0.82))
                .add_stop(1.0, rgba(0xFFFFFF, 0.62)),
        );
        container::Style {
            background: Some(Background::Gradient(grad)),
            border: Border {
                color: rgba(0xFFFFFF, 0.96),
                width: 1.5,
                radius: 999.0.into(),
            },
            shadow: Shadow {
                color: rgba(0x282B4D, 0.12),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 28.0,
            },
            ..Default::default()
        }
    }
}

pub fn elevated_box_style(theme: &Theme) -> container::Style {
    let bg = if is_dark(theme) {
        rgba(0x262B45, 0.86)
    } else {
        rgba(0xEFEFF7, 0.88)
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn glass_pill_style(theme: &Theme) -> container::Style {
    let bg = if is_dark(theme) {
        rgba(0x232740, 0.86)
    } else {
        rgba(0xFFFFFF, 0.76)
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: rgba(0x181B2C, 0.06),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        ..Default::default()
    }
}

pub fn glass_modal_style(theme: &Theme) -> container::Style {
    let (top, bot, border) = if is_dark(theme) {
        (rgba(0x22253C, 0.97), rgba(0x181A2E, 0.98), rgba(0xFFFFFF, 0.22))
    } else {
        (rgba(0xFFFFFF, 0.95), rgba(0xF4F3FA, 0.97), rgba(0xFFFFFF, 0.98))
    };
    let grad = Gradient::Linear(
        iced::gradient::Linear::new(std::f32::consts::PI)
            .add_stop(0.0, top)
            .add_stop(1.0, bot),
    );
    container::Style {
        background: Some(Background::Gradient(grad)),
        border: Border {
            color: border,
            width: 1.2,
            radius: 24.0.into(),
        },
        shadow: Shadow {
            color: rgba(0x101222, 0.35),
            offset: Vector::new(0.0, 16.0),
            blur_radius: 40.0,
        },
        ..Default::default()
    }
}

pub fn divider_style(theme: &Theme) -> container::Style {
    let c = if is_dark(theme) {
        rgba(0xFFFFFF, 0.12)
    } else {
        rgba(0x181B2C, 0.10)
    };
    container::Style {
        background: Some(Background::Color(c)),
        ..Default::default()
    }
}

pub fn lime_underline_style(theme: &Theme) -> container::Style {
    let c = if is_dark(theme) {
        hex(0xFFFFFF)
    } else {
        hex(0x1E2238)
    };
    container::Style {
        background: Some(Background::Color(c)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn segment_done_style(theme: &Theme) -> container::Style {
    lime_underline_style(theme)
}

pub fn segment_todo_style(theme: &Theme) -> container::Style {
    let c = if is_dark(theme) {
        rgba(0xFFFFFF, 0.18)
    } else {
        rgba(0x181B2C, 0.14)
    };
    container::Style {
        background: Some(Background::Color(c)),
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

pub fn diff_hunk_row_style(theme: &Theme) -> container::Style {
    let c = if is_dark(theme) {
        rgba(0xFFFFFF, 0.08)
    } else {
        rgba(0x181B2C, 0.06)
    };
    container::Style {
        background: Some(Background::Color(c)),
        ..Default::default()
    }
}

pub fn pf_badge_style(theme: &Theme) -> container::Style {
    let c = if is_dark(theme) {
        rgba(0xFFFFFF, 0.15)
    } else {
        rgba(0x1E2238, 0.10)
    };
    container::Style {
        background: Some(Background::Color(c)),
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn avatar_box_style(theme: &Theme) -> container::Style {
    pf_badge_style(theme)
}

pub fn pill_badge_style(theme: &Theme) -> container::Style {
    let bg = if is_dark(theme) {
        rgba(0xFFFFFF, 0.10)
    } else {
        rgba(0x1E2238, 0.07)
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn checkbox_checked_style(theme: &Theme) -> container::Style {
    let bg = if is_dark(theme) {
        hex(0xFFFFFF)
    } else {
        hex(0x1E2238)
    };
    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn checkbox_unchecked_style(theme: &Theme) -> container::Style {
    let border = if is_dark(theme) {
        rgba(0xFFFFFF, 0.32)
    } else {
        rgba(0x181B2C, 0.28)
    };
    container::Style {
        background: Some(Background::Color(if is_dark(theme) {
            rgba(0xFFFFFF, 0.04)
        } else {
            rgba(0xFFFFFF, 0.65)
        })),
        border: Border {
            color: border,
            width: 1.2,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

// ---- Theme-Aware, Zero-Box-Hover Button Styles ----

pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color) = if is_dark(theme) {
        let b = match status {
            button::Status::Hovered => rgba(0xFFFFFF, 0.90),
            button::Status::Pressed => rgba(0xFFFFFF, 0.80),
            _ => hex(0xFFFFFF),
        };
        (b, hex(0x181B2C))
    } else {
        let b = match status {
            button::Status::Hovered => hex(0x2D3252),
            button::Status::Pressed => hex(0x141728),
            _ => hex(0x1E2238),
        };
        (b, hex(0xFFFFFF))
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: rgba(0x181B2C, 0.10),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
        ..Default::default()
    }
}

pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    if is_dark(theme) {
        let bg = match status {
            button::Status::Hovered => rgba(0xFFFFFF, 0.18),
            button::Status::Pressed => rgba(0xFFFFFF, 0.24),
            _ => rgba(0xFFFFFF, 0.10),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: hex(0xF4F5FA),
            border: Border {
                color: rgba(0xFFFFFF, 0.20),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    } else {
        let bg = match status {
            button::Status::Hovered => rgba(0xFFFFFF, 0.88),
            button::Status::Pressed => rgba(0xFFFFFF, 0.96),
            _ => rgba(0xFFFFFF, 0.66),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: hex(0x181B2C),
            border: Border {
                color: rgba(0x181B2C, 0.14),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn rail_icon_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if is_dark(theme) {
            let bg = if active {
                Some(Background::Color(hex(0xFFFFFF)))
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                Some(Background::Color(rgba(0xFFFFFF, 0.14)))
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: if active { hex(0x181B2C) } else { hex(0xF4F5FA) },
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        } else {
            let bg = if active {
                Some(Background::Color(hex(0x1E2238)))
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                Some(Background::Color(rgba(0x1E2238, 0.08)))
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: if active { hex(0xFFFFFF) } else { hex(0x181B2C) },
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }
    }
}

pub fn ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = Colors::for_mode(is_dark(theme));
    let text_color = match status {
        button::Status::Hovered | button::Status::Pressed => c.text_primary,
        _ => c.text_secondary,
    };
    button::Style {
        background: None,
        text_color,
        border: Border::default(),
        ..Default::default()
    }
}

pub fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let c = Colors::for_mode(is_dark(theme));
        let text_color = if active {
            c.text_primary
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            c.text_primary
        } else {
            c.text_muted
        };
        button::Style {
            background: None,
            text_color,
            border: Border::default(),
            ..Default::default()
        }
    }
}

pub fn card_button(theme: &Theme, status: button::Status) -> button::Style {
    if is_dark(theme) {
        let (bg, shadow_y, blur) = match status {
            button::Status::Hovered => (rgba(0x272C48, 0.96), 6.0, 18.0),
            button::Status::Pressed => (rgba(0x20243C, 0.98), 2.0, 8.0),
            _ => (rgba(0x1C1F34, 0.88), 3.0, 12.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: hex(0xF4F5FA),
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            shadow: Shadow {
                color: rgba(0x000000, 0.24),
                offset: Vector::new(0.0, shadow_y),
                blur_radius: blur,
            },
            ..Default::default()
        }
    } else {
        let (bg, shadow_y, blur) = match status {
            button::Status::Hovered => (rgba(0xFFFFFF, 0.96), 5.0, 16.0),
            button::Status::Pressed => (rgba(0xF5F6FB, 0.98), 1.0, 6.0),
            _ => (rgba(0xFFFFFF, 0.80), 2.0, 10.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: hex(0x181B2C),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            shadow: Shadow {
                color: rgba(0x181B2C, 0.07),
                offset: Vector::new(0.0, shadow_y),
                blur_radius: blur,
            },
            ..Default::default()
        }
    }
}

/// Sleek modern overlay scrollbar: transparent track + thin rounded thumb that brightens on hover.
pub fn modern_scrollbar(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let dark = is_dark(theme);
    let hovered = matches!(
        status,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
    );
    let thumb_color = if dark {
        if hovered {
            rgba(0xFFFFFF, 0.34)
        } else {
            rgba(0xFFFFFF, 0.14)
        }
    } else if hovered {
        rgba(0x181B2C, 0.28)
    } else {
        rgba(0x181B2C, 0.12)
    };

    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: thumb_color,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

pub fn plain_button(theme: &Theme, _status: button::Status) -> button::Style {
    let c = Colors::for_mode(is_dark(theme));
    button::Style {
        background: None,
        text_color: c.text_primary,
        border: Border::default(),
        ..Default::default()
    }
}

pub fn row_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let dark = is_dark(theme);
        let c = Colors::for_mode(dark);
        let bg = if selected {
            Some(Background::Color(if dark {
                rgba(0xFFFFFF, 0.14)
            } else {
                rgba(0x1E2238, 0.09)
            }))
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            Some(Background::Color(if dark {
                rgba(0xFFFFFF, 0.08)
            } else {
                rgba(0x1E2238, 0.05)
            }))
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: c.text_primary,
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn link_lime_button(theme: &Theme, status: button::Status) -> button::Style {
    let c = Colors::for_mode(is_dark(theme));
    button::Style {
        background: None,
        text_color: match status {
            button::Status::Hovered => c.text_primary,
            _ => c.info_purple,
        },
        border: Border::default(),
        ..Default::default()
    }
}

pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let dark = is_dark(theme);
    let bg = match status {
        button::Status::Hovered => rgba(0xE11D48, if dark { 0.24 } else { 0.16 }),
        button::Status::Pressed => rgba(0xE11D48, if dark { 0.32 } else { 0.22 }),
        _ => rgba(0xE11D48, if dark { 0.14 } else { 0.09 }),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: if dark { hex(0xFDA4AF) } else { hex(0xBE123C) },
        border: Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    if is_dark(theme) {
        let (bg, border_color, width) = match status {
            text_input::Status::Focused => (rgba(0xFFFFFF, 0.07), hex(0xFFFFFF), 1.5),
            text_input::Status::Hovered => (rgba(0xFFFFFF, 0.05), rgba(0xFFFFFF, 0.45), 1.2),
            _ => (rgba(0xFFFFFF, 0.03), rgba(0xFFFFFF, 0.24), 1.2),
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                color: border_color,
                width,
                radius: 10.0.into(),
            },
            icon: hex(0xA6AEC8),
            placeholder: hex(0x8D94B0),
            value: hex(0xF4F5FA),
            selection: rgba(0x9A8CFF, 0.35),
        }
    } else {
        let (bg, border_color, width) = match status {
            text_input::Status::Focused => (rgba(0xFFFFFF, 0.36), hex(0x1E2238), 1.6),
            text_input::Status::Hovered => (rgba(0xFFFFFF, 0.26), rgba(0x181B2C, 0.42), 1.3),
            _ => (rgba(0xFFFFFF, 0.16), rgba(0x181B2C, 0.24), 1.2),
        };
        text_input::Style {
            background: Background::Color(bg),
            border: Border {
                color: border_color,
                width,
                radius: 10.0.into(),
            },
            icon: hex(0x4B506B),
            placeholder: hex(0x5E6480),
            value: hex(0x181B2C),
            selection: rgba(0x1E2238, 0.18),
        }
    }
}
