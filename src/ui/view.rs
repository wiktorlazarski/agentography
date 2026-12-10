mod browse;
mod chooser;
mod inspector;

pub(super) use chooser::reveal_project;

use std::{borrow::Cow, fmt::Write, path::Path};

use agentography::{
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
    App, Appearance, FILE_PAGE_SIZE, Message, SourceLink, Stage,
    document::{Discovery, prose},
    icons::Icon,
    style::{self, *},
};

const SINGLE_PANE_WIDTH: f32 = 760.0;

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
        container(stack![
            button,
            container(container(Space::new().width(3).height(Fill)).style(style::indicator))
                .padding(Padding::ZERO.top(8).bottom(8))
        ])
        .id("selected-row")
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
        let marketplace = responsive(|size| self.marketplace(size));
        let layers = if let Some(chooser) = &self.chooser {
            let component = self
                .results
                .get(self.selected)
                .map(|&i| &self.catalog.entries[i]);
            stack![
                chooser::backdrop(marketplace.into()),
                responsive(move |size| chooser.view(component, size))
            ]
        } else {
            stack![marketplace]
        };
        layers.push(super::zoom::shortcuts()).into()
    }

    fn marketplace(&self, size: iced::Size) -> View<'_> {
        let single = size.width < SINGLE_PANE_WIDTH;
        let compact = size.width < 1000.0;
        let short = size.height < 500.0 || self.show_shortcuts;
        let component = self.results.get(self.selected).copied();
        let show_detail = self.show_component && component.is_some();
        let review = matches!(self.stage, Stage::Review { .. });
        let logo_bytes: &[u8] = include_bytes!("../../assets/app-icon.svg");
        let mut header = row![
            svg(svg::Handle::from_memory(logo_bytes))
                .width(39)
                .height(39)
        ]
        .spacing(if single { 6 } else { 11 })
        .align_y(Center);
        if single && show_detail && !review {
            header = header.push(icon_control(
                "Back to catalog",
                Icon::Previous,
                Tone::Quiet,
                Some(Message::ShowCatalog),
            ));
        } else {
            header = header.push(heading("agentography", if single { 18 } else { 19 }));
        }
        header = header.push(Space::new().width(Fill));
        if !single {
            header = header.push(text("Appearance").size(12).style(muted));
        }
        let header = container(
            header
                .push(
                    pick_list(
                        &Appearance::ALL[..],
                        Some(self.appearance),
                        Message::Appearance,
                    )
                    .padding([6, 9])
                    .text_size(13)
                    .style(style::select)
                    .menu_style(style::menu),
                )
                .push(icon_control(
                    "Shortcuts",
                    Icon::Shortcuts,
                    Tone::Quiet,
                    Some(Message::Shortcuts),
                )),
        )
        .width(Fill)
        .center_y(if short { 44 } else { 60 })
        .padding([0, if single { 10 } else { 20 }])
        .style(style::canvas);

        let mut page = column![header, divider()];
        if let Some(update) = self.app_update {
            page = page
                .push(
                    container(
                        row![
                            text(update.label()).size(13).width(Fill),
                            control("Dismiss", Tone::Quiet, Some(Message::DismissAppUpdate)),
                        ]
                        .spacing(8)
                        .align_y(Center),
                    )
                    .width(Fill)
                    .padding([3, if single { 10 } else { 20 }]),
                )
                .push(divider());
        }
        if self.show_shortcuts {
            page = page
                .push(
                    container(scroll_pane(shortcut_guide(single)).height(iced::Shrink))
                        .max_height(size.height * 0.4),
                )
                .push(divider());
        }
        if single && !review && !show_detail {
            return page
                .push(self.catalog_results(compact, short, size.height))
                .into();
        }
        if let (
            Stage::Review {
                plan,
                file,
                content_page,
            },
            Some(i),
        ) = (&self.stage, component)
        {
            return page
                .push(self.review(&self.catalog.entries[i], plan, *file, *content_page, size))
                .into();
        }

        let list_width = if compact { 316 } else { 356 };
        let rail_width = if compact { 0 } else { 182 };
        let detail_width = if single {
            size.width
        } else {
            size.width - (list_width + rail_width + 1) as f32
        };
        let detail = match component {
            Some(i) => self.detail(&self.catalog.entries[i], i, detail_width),
            None => container(text("No component selected").size(16).style(muted))
                .center(Fill)
                .into(),
        };
        let detail = container(detail)
            .width(Fill)
            .height(Fill)
            .style(style::canvas);
        if single {
            return page.push(detail).into();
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
        page.push(
            panes
                .push(
                    container(self.catalog_results(compact, short, size.height))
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
                .height(Fill),
        )
        .into()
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

fn shortcut_guide(single: bool) -> View<'static> {
    let (cmd, alt) = if cfg!(target_os = "macos") {
        ("Cmd", "Option")
    } else {
        ("Ctrl", "Alt")
    };
    let zoom_modifier = if cfg!(target_os = "macos") {
        "Ctrl or Cmd"
    } else {
        "Ctrl"
    };
    let browse = column![
        heading("Catalog and destination", 15),
        mono(format!(
            "{cmd}+F   Search     {alt}+Up/Down   Select result"
        )),
        mono("Enter   Open selected component"),
        mono(format!("{cmd}+1   Codex      {cmd}+2   Claude Code")),
        mono(format!(
            "{cmd}+O   Destination     {cmd}+Enter   Review changes"
        )),
        mono(format!("{cmd}+Shift+L   Cycle appearance")),
        mono(format!(
            "{zoom_modifier} with + or =, −, 0   Enlarge, reduce, reset text"
        )),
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
    let groups: View<'_> = if single {
        column![browse, review].spacing(12).into()
    } else {
        row![browse, review].spacing(16).into()
    };
    container(groups)
        .width(Fill)
        .padding([10, 24])
        .style(style::rail)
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
    fn zoomed_minimum_window_opens_a_result_and_returns_to_the_filtered_catalog()
    -> Result<(), iced_test::Error> {
        use crate::ui::{MIN_WINDOW_SIZE, settings, tests::catalog_app};
        use iced::Rectangle;
        use iced_test::{Simulator, selector::id};

        let mut app = catalog_app();
        let size = MIN_WINDOW_SIZE / 1.5;
        let bounds = Rectangle::with_size(size);
        let _ = app.update(Message::Query("Design".into()));

        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.click("Designer")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        let mut ui = Simulator::with_size(settings(), size, app.view());
        assert!(ui.find("Choose destination")?.bounds().is_within(&bounds));
        ui.click("Back to catalog")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.query, "Design");
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.find(id("search"))?;
        ui.click("Designer")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }

        let project = tempfile::tempdir().unwrap();
        let selected = &app.catalog.entries[app.results[app.selected]];
        let plan =
            agentography::install::preview(&app.catalog, selected, project.path(), app.target)
                .unwrap();
        app.stage = Stage::Review {
            plan: std::sync::Arc::new(plan),
            file: 0,
            content_page: 0,
        };
        let mut ui = Simulator::with_size(settings(), size, app.view());
        assert!(ui.find("Install changes")?.bounds().is_within(&bounds));
        ui.click("Back to component")?;
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        let mut ui = Simulator::with_size(settings(), size, app.view());
        ui.click("Choose destination")?;
        assert!(matches!(
            ui.into_messages().next(),
            Some(Message::ChooseFolder)
        ));
        Ok(())
    }

    #[test]
    fn catalog_scrollbar_reaches_and_opens_the_last_component() -> Result<(), iced_test::Error> {
        use crate::ui::{MIN_WINDOW_SIZE, settings};
        use agentography::catalog::{Catalog, Kind};
        use iced::{Point, Size};
        use iced_test::{Simulator, selector::id, simulator::click};
        use std::sync::Arc;

        let catalog = Arc::new(Catalog {
            sources: Vec::new(),
            entries: (0..48)
                .map(|index| Entry {
                    id: format!("component-{index}"),
                    name: format!("Component {index:02}"),
                    source: "Local".into(),
                    kind: Kind::Agent,
                    category: "Design".into(),
                    discovery_category: None,
                    discovery_topic: None,
                    description: String::new(),
                    variants: Vec::new(),
                })
                .collect(),
        });
        let scroll_to_end = |ui: &mut Simulator<'_, Message>| -> Result<(), iced_test::Error> {
            let list = ui.find(id("results"))?.bounds();
            ui.point_at(Point::new(
                list.x + list.width - 1.0,
                list.y + list.height - 1.0,
            ));
            ui.simulate(click());
            Ok(())
        };

        for size in [Size::new(1180.0, 790.0), MIN_WINDOW_SIZE] {
            let mut app = App::new(Arc::clone(&catalog));
            let mut ui = Simulator::with_size(settings(), size, app.view());
            assert!(ui.find("Component 00")?.visible_bounds().is_some());
            assert!(ui.find("Previous").is_err());
            assert!(ui.find("Next").is_err());
            scroll_to_end(&mut ui)?;
            for message in ui.into_messages() {
                let _ = app.update(message);
            }
            assert_eq!(app.selected, 0);
            assert!(!app.show_component);

            // A fresh simulator resets Iced's native scroll offset on rebuild.
            let mut ui = Simulator::with_size(settings(), size, app.view());
            scroll_to_end(&mut ui)?;
            ui.click("Component 47")?;
            for message in ui.into_messages() {
                let _ = app.update(message);
            }
            assert_eq!(app.results[app.selected], 47);
            assert!(app.show_component);

            let _ = app.update(Message::Query("Component".into()));
            let mut ui = Simulator::with_size(settings(), size, app.view());
            assert!(ui.find("Component 00")?.visible_bounds().is_some());
        }
        Ok(())
    }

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
