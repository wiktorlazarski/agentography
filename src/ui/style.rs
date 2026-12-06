use std::sync::LazyLock;

use iced::{
    Border, Color, Font, Theme, color,
    font::Weight,
    theme::{
        Palette,
        palette::{Extended, Pair},
    },
    widget::{button, container, markdown, overlay::menu, pick_list, text, text_input},
};

const CMUX_FONT: &str = "JetBrainsMono Nerd Font";
const BUNDLED_FONT: &str = "JetBrains Mono";

fn choose_font<'a>(mut families: impl Iterator<Item = &'a str>) -> Font {
    Font::with_name(
        if families.any(|name| name.eq_ignore_ascii_case(CMUX_FONT)) {
            CMUX_FONT
        } else {
            BUNDLED_FONT
        },
    )
}

pub fn ui_font() -> Font {
    static FONT: LazyLock<Font> = LazyLock::new(|| {
        let mut registry = iced::advanced::graphics::text::font_system()
            .write()
            .expect("Write font system");
        choose_font(
            registry
                .raw()
                .db()
                .faces()
                .flat_map(|face| face.families.iter().map(|(name, _)| name.as_str())),
        )
    });
    *FONT
}

pub fn medium() -> Font {
    Font {
        weight: Weight::Medium,
        ..ui_font()
    }
}

pub fn semibold() -> Font {
    Font {
        weight: Weight::Semibold,
        ..ui_font()
    }
}

struct Colors {
    canvas: Color,
    rail: Color,
    popup: Color,
    selected: Color,
    selection: Color,
    ink: Color,
    muted: Color,
    line: Color,
    edge: Color,
}

const LIGHT: Colors = Colors {
    canvas: Color::WHITE,
    rail: color!(0xf5f5f7),
    popup: Color::WHITE,
    selected: color!(0xe8e8ed),
    selection: color!(0x909096),
    ink: color!(0x1d1d1f),
    muted: color!(0x606065),
    line: color!(0xdedee2),
    edge: color!(0x808085),
};
const DARK: Colors = Colors {
    canvas: Color::BLACK,
    rail: color!(0x121214),
    popup: color!(0x1c1c1e),
    selected: color!(0x2c2c2e),
    selection: color!(0x67676d),
    ink: color!(0xf5f5f7),
    muted: color!(0xa1a1a6),
    line: color!(0x303033),
    edge: color!(0x828287),
};

impl Colors {
    fn theme(&self, name: &'static str) -> Theme {
        Theme::custom_with_fn(name, self.palette(), |palette| {
            let mut extended = Extended::generate(palette);
            // Iced uses these pairs for scrollbar thumbs, including those inside menus and Markdown.
            extended.background.strongest = Pair::new(self.edge, self.ink);
            extended.primary.strong = Pair::new(self.ink, self.canvas);
            extended
        })
    }

    fn palette(&self) -> Palette {
        Palette {
            background: self.canvas,
            text: self.ink,
            primary: self.ink,
            success: self.ink,
            warning: self.ink,
            danger: self.ink,
        }
    }
}

fn colors(theme: &Theme) -> &'static Colors {
    if theme.extended_palette().is_dark {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn theme(dark: bool) -> Theme {
    static LIGHT_THEME: LazyLock<Theme> = LazyLock::new(|| LIGHT.theme("agentography Light"));
    static DARK_THEME: LazyLock<Theme> = LazyLock::new(|| DARK.theme("agentography Dark"));
    if dark {
        DARK_THEME.clone()
    } else {
        LIGHT_THEME.clone()
    }
}

pub fn document_text(dark: bool) -> markdown::Settings {
    let c = if dark { &DARK } else { &LIGHT };
    let mut style = markdown::Style::from_palette(c.palette());
    style.font = ui_font();
    style.code_block_font = ui_font();
    style.inline_code_font = ui_font();
    style.inline_code_highlight.background = c.rail.into();
    style.inline_code_color = c.ink;
    markdown::Settings {
        h1_size: 24.into(),
        h2_size: 21.into(),
        h3_size: 18.into(),
        code_size: 13.into(),
        spacing: 12.into(),
        ..markdown::Settings::with_text_size(15, style)
    }
}

pub fn foreground(theme: &Theme) -> Color {
    colors(theme).ink
}

pub fn secondary(theme: &Theme) -> Color {
    colors(theme).muted
}

pub fn inverse(theme: &Theme) -> Color {
    colors(theme).canvas
}

pub fn muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(secondary(theme)),
    }
}

pub fn canvas(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::background(c.canvas).color(c.ink)
}

pub fn rail(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::background(c.rail).color(c.ink)
}

pub fn line(theme: &Theme) -> container::Style {
    container::background(colors(theme).line)
}

pub fn indicator(theme: &Theme) -> container::Style {
    container::background(foreground(theme))
}

pub fn inset(theme: &Theme) -> container::Style {
    rail(theme).border(outline(colors(theme).line))
}

pub fn chooser_scrim(theme: &Theme) -> container::Style {
    let alpha = if theme.extended_palette().is_dark {
        0.72
    } else {
        0.36
    };
    container::background(Color::BLACK.scale_alpha(alpha))
}

pub fn chooser_panel(theme: &Theme) -> container::Style {
    let c = colors(theme);
    container::background(c.popup)
        .color(c.ink)
        .border(outline(c.line).rounded(12))
        .shadow(iced::Shadow {
            color: Color::BLACK.scale_alpha(0.20),
            offset: iced::Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        })
}

pub fn chooser_table(theme: &Theme) -> container::Style {
    container::Style::default().border(outline(colors(theme).line))
}

pub fn chooser_radio(theme: &Theme) -> container::Style {
    container::Style::default().border(outline(colors(theme).edge).rounded(16))
}

pub fn chooser_focus(theme: &Theme) -> container::Style {
    container::Style::default().border(outline(foreground(theme)).width(2).rounded(8))
}

fn outline(color: Color) -> Border {
    Border::default().rounded(6).width(1).color(color)
}

#[derive(Clone, Copy)]
pub enum Tone {
    Primary,
    Outlined,
    Quiet,
    Selected,
}

impl Tone {
    pub fn button(self, theme: &Theme, status: button::Status) -> button::Style {
        let c = colors(theme);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let clear = Color::TRANSPARENT;
        let (bg, fg, edge) = match (self, status) {
            (Self::Primary, button::Status::Disabled) => (c.selected, c.muted, clear),
            (_, button::Status::Disabled) => (clear, c.muted, clear),
            (Self::Primary, _) => (if hot { c.muted } else { c.ink }, c.canvas, clear),
            (Self::Outlined, _) => (if hot { c.rail } else { c.canvas }, c.ink, c.edge),
            (Self::Selected, _) => (c.selected, c.ink, clear),
            (Self::Quiet, _) => (if hot { c.selected } else { clear }, c.ink, clear),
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
    let c = colors(theme);
    text_input::Style {
        background: c.canvas.into(),
        value: c.ink,
        icon: c.muted,
        placeholder: c.muted,
        selection: c.selection,
        border: if matches!(status, text_input::Status::Focused { .. }) {
            outline(c.ink).width(2)
        } else {
            outline(c.edge)
        },
    }
}

pub fn select(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let c = colors(theme);
    pick_list::Style {
        background: c.canvas.into(),
        text_color: c.ink,
        placeholder_color: c.muted,
        handle_color: c.muted,
        border: outline(if status == pick_list::Status::Active {
            c.edge
        } else {
            c.ink
        }),
    }
}

pub fn menu(theme: &Theme) -> menu::Style {
    let c = colors(theme);
    menu::Style {
        background: c.popup.into(),
        border: outline(c.edge),
        text_color: c.ink,
        selected_text_color: c.canvas,
        selected_background: c.ink.into(),
        ..menu::default(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmux_family_is_preferred_and_falls_back_to_the_bundled_typeface() {
        use iced::advanced::graphics::text::cosmic_text::fontdb;

        assert_eq!(
            choose_font([BUNDLED_FONT, CMUX_FONT].into_iter()),
            Font::with_name(CMUX_FONT)
        );
        let mut bundled = fontdb::Database::new();
        for bytes in crate::ui::settings().fonts {
            bundled.load_font_data(bytes.into_owned());
        }
        let names: Vec<_> = bundled
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.as_str()))
            .collect();
        assert!(names.contains(&BUNDLED_FONT));
        assert_eq!(
            choose_font(names.into_iter()),
            Font::with_name(BUNDLED_FONT)
        );
        let family = ui_font().family;
        assert_eq!(medium().family, family);
        assert_eq!(semibold().family, family);
        for dark in [false, true] {
            let style = document_text(dark).style;
            assert_eq!(style.font.family, family);
            assert_eq!(style.inline_code_font.family, family);
            assert_eq!(style.code_block_font.family, family);
        }
    }

    #[test]
    fn both_appearances_keep_labels_controls_and_selections_distinct() {
        for dark in [false, true] {
            let theme = theme(dark);
            assert_eq!(theme.extended_palette().is_dark, dark);
            let c = colors(&theme);
            for surface in [c.canvas, c.rail, c.selected, c.popup] {
                assert!(surface.relative_contrast(c.ink) >= 4.5);
                assert!(surface.relative_contrast(c.muted) >= 4.5);
                assert!(surface.relative_contrast(c.edge) >= 3.0);
            }
            let scrollbar = iced::widget::scrollable::default(
                &theme,
                iced::widget::scrollable::Status::Active {
                    is_horizontal_scrollbar_disabled: false,
                    is_vertical_scrollbar_disabled: false,
                },
            );
            assert_eq!(scrollbar.vertical_rail.scroller.background, c.edge.into());
            assert!(c.selection.relative_contrast(c.canvas) >= 3.0);
            assert!(c.selection.relative_contrast(c.ink) >= 4.5);
        }
    }
}
