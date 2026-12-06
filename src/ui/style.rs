use iced::{
    Border, Color, Font, Theme, color,
    font::Weight,
    theme::Palette,
    widget::{button, container, markdown, pick_list, text_input},
};

pub const WHITE: Color = Color::WHITE;
pub const INK: Color = color!(0x1d1d1f);
pub const MUTED: Color = color!(0x6e6e73);
pub const RAIL: Color = color!(0xf5f5f7);
pub const LINE: Color = color!(0xe6e6e7);
pub const EDGE: Color = color!(0xdadadc);
pub const ACCENT: Color = color!(0xe8f1ff);
pub const BLUE: Color = color!(0x0b57d0);
pub const FILL_BLUE: Color = color!(0x1e6ef4);
pub const SANS: Font = Font::with_name("Inter");
pub const MEDIUM: Font = Font {
    weight: Weight::Medium,
    ..SANS
};
pub const SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..SANS
};
pub const MONO: Font = Font::with_name("JetBrains Mono");

pub fn theme() -> Theme {
    Theme::custom(
        "Marketplace",
        Palette {
            background: WHITE,
            text: INK,
            primary: FILL_BLUE,
            danger: color!(0xe9152d),
            ..Palette::LIGHT
        },
    )
}

pub fn document_text() -> markdown::Settings {
    let mut style = markdown::Style::from_palette(Palette::LIGHT);
    style.font = SANS;
    style.code_block_font = MONO;
    style.inline_code_font = MONO;
    style.inline_code_highlight.background = RAIL.into();
    style.inline_code_color = INK;
    style.link_color = BLUE;
    markdown::Settings {
        h1_size: 24.into(),
        h2_size: 21.into(),
        h3_size: 18.into(),
        code_size: 13.into(),
        spacing: 12.into(),
        ..markdown::Settings::with_text_size(15, style)
    }
}

pub fn panel(bg: Color, fg: Color) -> container::Style {
    container::Style {
        background: Some(bg.into()),
        text_color: Some(fg),
        ..Default::default()
    }
}

pub fn surface(bg: Color, fg: Color, edge: Color, radius: f32) -> container::Style {
    container::Style {
        border: outline(edge, radius),
        ..panel(bg, fg)
    }
}

fn outline(color: Color, radius: f32) -> Border {
    Border {
        radius: radius.into(),
        width: 1.0,
        color,
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Light,
    Quiet,
    List,
    Selected,
    Link,
}

impl Tone {
    pub fn button(self, _: &Theme, status: button::Status) -> button::Style {
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let clear = Color::TRANSPARENT;
        let (bg, fg, edge) = match (self, status) {
            (Self::Primary, button::Status::Disabled) => (RAIL, MUTED, EDGE),
            (_, button::Status::Disabled) => (clear, MUTED, clear),
            (Self::Primary, _) => (if hot { BLUE } else { FILL_BLUE }, WHITE, clear),
            (Self::Light, _) => (if hot { RAIL } else { WHITE }, INK, EDGE),
            (Self::Selected, _) => (ACCENT, BLUE, clear),
            (Self::List | Self::Quiet, _) => (if hot { LINE } else { clear }, INK, clear),
            (Self::Link, _) => (if hot { ACCENT } else { clear }, BLUE, clear),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: outline(
                edge,
                if matches!(self, Self::List | Self::Selected) {
                    10.0
                } else {
                    18.0
                },
            ),
            ..Default::default()
        }
    }
}

pub fn search(theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: WHITE.into(),
        value: INK,
        placeholder: MUTED,
        border: outline(
            if matches!(status, text_input::Status::Focused { .. }) {
                FILL_BLUE
            } else {
                EDGE
            },
            10.0,
        ),
        ..text_input::default(theme, status)
    }
}

pub fn select(_: &Theme, status: pick_list::Status) -> pick_list::Style {
    pick_list::Style {
        background: WHITE.into(),
        text_color: INK,
        placeholder_color: MUTED,
        handle_color: MUTED,
        border: outline(
            if status == pick_list::Status::Active {
                EDGE
            } else {
                FILL_BLUE
            },
            16.0,
        ),
    }
}
