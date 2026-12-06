mod browse;
mod chooser;
mod inspector;

pub(super) use chooser::reveal_project;

use std::{borrow::Cow, fmt::Write, path::Path};

use engineering_agents_marketplace::{
    catalog::Entry,
    install::{Action, Change, Plan, Target},
};
use iced::{
    Alignment::Center,
    Element, Fill, Padding,
    widget::{
        Button, Column, Scrollable, Space, Text, button, column, container, markdown, pick_list,
        responsive, row, scrollable, stack, svg, text, text_input,
    },
};

use super::{
    App, Appearance, FILE_PAGE_SIZE, Message, PAGE_SIZE, SourceLink, Stage,
    document::{Discovery, prose},
    icons::Icon,
    style::{self, *},
};

type View<'a> = Element<'a, Message>;

fn heading<'a>(content: impl Into<Cow<'a, str>>, size: u32) -> Text<'a> {
    Text::new(content.into())
        .size(size)
        .font(SEMIBOLD)
        .wrapping(text::Wrapping::WordOrGlyph)
}

fn mono<'a>(content: impl Into<Cow<'a, str>>) -> Text<'a> {
    Text::new(content.into())
        .size(12)
        .font(MONO)
        .wrapping(text::Wrapping::WordOrGlyph)
}

fn control<'a>(
    label: impl Into<Cow<'a, str>>,
    tone: Tone,
    message: Option<Message>,
) -> Button<'a, Message> {
    button(Text::new(label.into()).font(MEDIUM).size(13))
        .padding([7, 12])
        .on_press_maybe(message)
        .style(move |t, s| tone.button(t, s))
}

fn icon_control<'a>(
    label: &'a str,
    icon: Icon,
    tone: Tone,
    message: Option<Message>,
) -> Button<'a, Message> {
    let color = if matches!(tone, Tone::Primary) && message.is_some() {
        inverse
    } else {
        secondary
    };
    button(
        row![icon.draw(16, color), text(label).font(MEDIUM).size(13)]
            .spacing(7)
            .align_y(Center),
    )
    .padding([7, 12])
    .on_press_maybe(message)
    .style(move |t, s| tone.button(t, s))
}

fn selectable_row<'a>(button: Button<'a, Message>, selected: bool) -> View<'a> {
    let tone = if selected {
        Tone::Selected
    } else {
        Tone::Quiet
    };
    let button = button
        .width(Fill)
        .style(move |theme, status| tone.button(theme, status));
    if selected {
        stack![
            button,
            container(container(Space::new().width(3).height(Fill)).style(style::indicator))
                .padding(Padding::ZERO.top(8).bottom(8))
        ]
        .into()
    } else {
        button.into()
    }
}

fn divider<'a>() -> View<'a> {
    container(Space::new().height(1))
        .width(Fill)
        .style(style::line)
        .into()
}

fn scroll_pane<'a>(content: impl Into<View<'a>>) -> Scrollable<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().scroller_width(5),
        ))
        .style(|theme, status| {
            let mut style = scrollable::default(theme, status);
            style.vertical_rail.background = None;
            style
        })
}

fn source_link(label: impl Into<String>, destination: SourceLink) -> View<'static> {
    button(
        row![Icon::Source.draw(14, foreground), mono(label.into())]
            .spacing(7)
            .align_y(Center),
    )
    .padding([3, 0])
    .on_press(Message::OpenSource(destination))
    .style(|theme, status| Tone::Quiet.button(theme, status))
    .into()
}

fn pager<'a>(start: usize, total: usize, size: usize, select: fn(usize) -> Message) -> View<'a> {
    let end = (start + size).min(total);
    row![
        icon_control(
            "Previous",
            Icon::Previous,
            Tone::Quiet,
            start.checked_sub(size).map(select)
        ),
        container(text(format!("{}–{end}", start + 1)).size(12).style(muted)).center_x(Fill),
        icon_control(
            "Next",
            Icon::Next,
            Tone::Quiet,
            (end < total).then(|| select(end))
        )
    ]
    .align_y(Center)
    .into()
}

impl App {
    pub(super) fn view(&self) -> View<'_> {
        let logo_bytes: &[u8] = if self.is_dark() {
            include_bytes!("../../assets/logo-under-cover-dark.svg")
        } else {
            include_bytes!("../../assets/logo-under-cover.svg")
        };
        let logo = svg(svg::Handle::from_memory(logo_bytes))
            .width(39)
            .height(39);
        let header = container(
            row![
                logo,
                heading("Engineering Agents", 19),
                text("/").size(18).style(muted),
                text("Marketplace").size(15).font(MEDIUM).style(muted),
                Space::new().width(Fill),
                text("Appearance").size(12).style(muted),
                pick_list(
                    &Appearance::ALL[..],
                    Some(self.appearance),
                    Message::Appearance
                )
                .padding([6, 9])
                .text_size(13)
                .style(style::select)
                .menu_style(style::menu),
                icon_control(
                    "Shortcuts",
                    Icon::Shortcuts,
                    Tone::Quiet,
                    Some(Message::Shortcuts)
                )
            ]
            .spacing(11)
            .align_y(Center),
        )
        .width(Fill)
        .center_y(60)
        .padding([0, 20])
        .style(style::canvas);
        let marketplace = column![header, divider()]
            .extend(self.show_shortcuts.then(shortcut_guide))
            .push(responsive(move |size| {
                let review = matches!(self.stage, Stage::Review { .. });
                let compact = size.width < 1000.0;
                let list_width = if compact { 316.0 } else { 356.0 };
                let rail_width = if compact { 0.0 } else { 182.0 };
                let narrow_detail = if review {
                    compact
                } else {
                    size.width - list_width - rail_width - 1.0 < 580.0
                };
                let detail = match self.results.get(self.selected) {
                    Some(&i) => self.detail(&self.catalog.entries[i], i, narrow_detail),
                    None => container(text("No component selected").size(16).style(muted))
                        .center(Fill)
                        .into(),
                };
                let detail = container(detail)
                    .width(Fill)
                    .height(Fill)
                    .style(style::canvas);
                if review {
                    return detail.into();
                }
                let mut panes = row![];
                if !compact {
                    panes = panes.push(
                        container(self.type_navigation())
                            .width(rail_width)
                            .height(Fill)
                            .style(style::rail),
                    );
                }
                panes
                    .push(
                        container(self.catalog_results(compact))
                            .width(list_width)
                            .height(Fill)
                            .style(style::canvas),
                    )
                    .push(
                        container(Space::new().width(1))
                            .height(Fill)
                            .style(style::line),
                    )
                    .push(detail)
                    .height(Fill)
                    .into()
            }));
        if let Some(chooser) = &self.chooser {
            let component = self
                .results
                .get(self.selected)
                .map(|&i| &self.catalog.entries[i]);
            stack![
                chooser::backdrop(marketplace.into()),
                chooser.view(component)
            ]
            .into()
        } else {
            stack![marketplace].into()
        }
    }
}

const CONTENT_BYTES: usize = 2048;

pub(super) fn part_count(change: &Change) -> usize {
    change
        .after()
        .len()
        .max(change.before().map_or(0, <[u8]>::len))
        .div_ceil(CONTENT_BYTES)
        .max(1)
}

fn shortcut_guide() -> View<'static> {
    let (cmd, alt) = if cfg!(target_os = "macos") {
        ("Cmd", "Option")
    } else {
        ("Ctrl", "Alt")
    };
    let browse = column![
        heading("Catalog and project", 15),
        mono(format!(
            "{cmd}+F   Search     {alt}+Up/Down   Select result"
        )),
        mono(format!("{cmd}+1   Codex      {cmd}+2   Claude Code")),
        mono(format!("{cmd}+O   Folder     {cmd}+Enter   Review changes")),
        mono(format!("{cmd}+Shift+L   Cycle appearance")),
    ]
    .spacing(3)
    .width(Fill);
    let review = column![
        heading("Review", 15),
        mono(format!("{alt}+Up/Down   File     {alt}+Left/Right   Part")),
        mono("Page Up/Down   Scroll details     Esc   Back"),
        mono(format!("{cmd}+Shift+Enter   Install reviewed changes")),
    ]
    .spacing(3)
    .width(Fill);
    column![
        container(row![browse, review].spacing(16))
            .width(Fill)
            .padding([10, 24])
            .style(style::rail),
        divider()
    ]
    .into()
}

fn content_part(data: Option<&[u8]>, page: usize) -> Cow<'_, str> {
    let Some(data) = data else {
        return "File does not exist.".into();
    };
    if data.is_empty() {
        return "Empty file.".into();
    }
    let start = page * CONTENT_BYTES;
    if start >= data.len() {
        return "End of file.".into();
    }
    let end = (start + CONTENT_BYTES).min(data.len());
    if let Ok(content) = std::str::from_utf8(data)
        && !content.contains('\0')
    {
        let start = content.floor_char_boundary(start);
        let end = content.floor_char_boundary(end);
        return content[start..end].into();
    }
    let mut hex = format!("Binary data · bytes {}–{end}\n", start + 1);
    for row in data[start..end].chunks(16) {
        for byte in row {
            let _ = write!(hex, "{byte:02x} ");
        }
        hex.push('\n');
    }
    hex.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paged_preview_preserves_a_multibyte_character_crossing_the_boundary() {
        let source = format!("{}é tail", "a".repeat(CONTENT_BYTES - 1));
        let bytes = Some(source.as_bytes());
        assert_eq!(
            format!("{}{}", content_part(bytes, 0), content_part(bytes, 1)),
            source
        );
        assert!(content_part(Some(&[0xff, 0]), 0).contains("ff 00"));
    }
}
