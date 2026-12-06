use iced::{
    Border, Color, Font, Theme, color,
    font::Weight,
    theme::Palette,
    widget::{button, container, markdown, pick_list, text_input},
};

pub const WHITE: Color = Color::WHITE;
pub const INK: Color = color!(0x252122);
pub const MUTED: Color = color!(0x695f60);
pub const RAIL: Color = color!(0xf7f5f2);
pub const LINE: Color = color!(0xe3ddda);
pub const EDGE: Color = color!(0xd0c8c4);
pub const ACCENT: Color = color!(0xfbecee);
pub const RED: Color = color!(0xb52838);
pub const FILL_RED: Color = RED;
pub const NAV: Color = color!(0x2a2328);
pub const NAV_TEXT: Color = color!(0xe7dfe1);
pub const NAV_MUTED: Color = color!(0xc2b4b8);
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
            primary: FILL_RED,
            danger: RED,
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
    style.link_color = RED;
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
            (Self::Primary, _) => (if hot { color!(0x921e2d) } else { FILL_RED }, WHITE, clear),
            (Self::Light, _) => (if hot { RAIL } else { WHITE }, INK, EDGE),
            (Self::Selected, _) => (ACCENT, RED, color!(0xe0b6bc)),
            (Self::List, _) => (
                if hot { RAIL } else { WHITE },
                INK,
                if hot { EDGE } else { LINE },
            ),
            (Self::Quiet, _) => (if hot { LINE } else { clear }, INK, clear),
            (Self::Link, _) => (if hot { ACCENT } else { clear }, RED, clear),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: fg,
            border: outline(edge, 6.0),
            ..Default::default()
        }
    }
}

pub fn navigation(selected: bool, status: button::Status) -> button::Style {
    let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
    let background = match (selected, hot) {
        (true, _) => color!(0x783341),
        (false, true) => color!(0x43383e),
        (false, false) => NAV,
    };
    button::Style {
        background: Some(background.into()),
        text_color: if selected { WHITE } else { NAV_TEXT },
        border: Border::default().rounded(6),
        ..Default::default()
    }
}

pub fn search(theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: WHITE.into(),
        value: INK,
        placeholder: MUTED,
        border: outline(
            if matches!(status, text_input::Status::Focused { .. }) {
                RED
            } else {
                EDGE
            },
            6.0,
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
                RED
            },
            6.0,
        ),
    }
}
