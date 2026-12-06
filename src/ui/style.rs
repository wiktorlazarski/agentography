use iced::{
    Border, Color, Font, Theme, color,
    font::Weight,
    theme::Palette,
    widget::{button, container, pick_list, text_input},
};

pub const CREAM: Color = color!(0xeeede9);
pub const INK: Color = color!(0x1b3139);
pub const SOFT: Color = color!(0x5a6f77);
pub const STEEL: Color = color!(0x90a5b1);
pub const LINE: Color = color!(0xc4ccd6);
pub const BLUE: Color = color!(0x016bc1);
pub const RED: Color = color!(0xeb1600);
pub const SANS: Font = Font::with_name("DM Sans");
pub const MEDIUM: Font = Font {
    weight: Weight::Medium,
    ..SANS
};
pub const MONO: Font = Font::with_name("DM Mono");

pub fn theme() -> Theme {
    Theme::custom(
        "Marketplace",
        Palette {
            background: CREAM,
            text: INK,
            primary: BLUE,
            danger: RED,
            ..Palette::LIGHT
        },
    )
}

pub fn panel(bg: Color, fg: Color) -> container::Style {
    container::Style {
        background: Some(bg.into()),
        text_color: Some(fg),
        ..Default::default()
    }
}

fn outline(color: Color) -> Border {
    Border {
        radius: 6.into(),
        width: 1.0,
        color,
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Light,
    Dark,
    List,
    Selected,
    Link,
}

impl Tone {
    pub fn button(self, _: &Theme, status: button::Status) -> button::Style {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, fg, edge) = match self {
            Self::Primary if status == button::Status::Disabled => {
                (color!(0x344c55), color!(0xbac7cd), Color::TRANSPARENT)
            }
            Self::Primary => (
                if hot { color!(0xc91500) } else { RED },
                Color::WHITE,
                Color::TRANSPARENT,
            ),
            Self::Light if status == button::Status::Disabled => (CREAM, SOFT, LINE),
            Self::Light => (
                if hot { Color::WHITE } else { CREAM },
                INK,
                if hot { BLUE } else { LINE },
            ),
            Self::Dark => (if hot { color!(0x284652) } else { INK }, CREAM, STEEL),
            Self::List => (
                if hot {
                    color!(0xe1e5e3)
                } else {
                    Color::TRANSPARENT
                },
                INK,
                Color::TRANSPARENT,
            ),
            Self::Selected => (INK, CREAM, Color::TRANSPARENT),
            Self::Link => (
                Color::TRANSPARENT,
                if hot { Color::WHITE } else { color!(0x8acaff) },
                Color::TRANSPARENT,
            ),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: outline(edge),
            ..Default::default()
        }
    }
}

pub fn search(theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::WHITE.into(),
        value: INK,
        placeholder: SOFT,
        border: outline(if matches!(status, text_input::Status::Focused { .. }) {
            BLUE
        } else {
            LINE
        }),
        ..text_input::default(theme, status)
    }
}

pub fn select(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    pick_list::Style {
        background: Color::WHITE.into(),
        text_color: INK,
        placeholder_color: SOFT,
        handle_color: SOFT,
        border: outline(if status == pick_list::Status::Active {
            LINE
        } else {
            BLUE
        }),
    }
}
