use std::{borrow::Cow, fmt::Write};

use engineering_agents_marketplace::{
    catalog::Entry,
    install::{Action, Change, Plan, Target},
};
use iced::{
    Alignment::Center,
    Color, Element, Fill, FillPortion,
    widget::{
        Button, Column, Space, Text, button, column, container, pick_list, row, scrollable, svg,
        text, text_input,
    },
};

use super::{
    App, Message, PAGE_SIZE, SourceLink, Stage,
    style::{self, *},
};

type View<'a> = Element<'a, Message>;

fn heading<'a>(content: impl Into<Cow<'a, str>>, size: u32) -> Text<'a> {
    Text::new(content.into())
        .size(size)
        .font(MEDIUM)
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
    button(heading(label, 14))
        .padding([8, 14])
        .on_press_maybe(message)
        .style(move |t, s| tone.button(t, s))
}

fn divider<'a>(color: Color) -> View<'a> {
    container(Space::new().height(1))
        .width(Fill)
        .style(move |_| panel(color, color))
        .into()
}

fn source_link<'a>(label: impl Into<Cow<'a, str>>, destination: SourceLink) -> Button<'a, Message> {
    button(mono(label))
        .padding(0)
        .on_press(Message::OpenSource(destination))
        .style(|theme, status| Tone::Link.button(theme, status))
}

impl App {
    pub(super) fn view(&self) -> View<'_> {
        let search = text_input(
            if cfg!(target_os = "macos") {
                "Search catalog   (Cmd+F)"
            } else {
                "Search catalog   (Ctrl+F)"
            },
            &self.query,
        )
        .id("search")
        .on_input_maybe((!matches!(self.stage, Stage::Installing { .. })).then_some(Message::Query))
        .size(15)
        .padding([9, 14])
        .style(style::search);
        let header = container(
            row![
                svg(svg::Handle::from_memory(
                    &include_bytes!("../../assets/logo-under-cover.svg")[..]
                ))
                .width(38)
                .height(38),
                heading("Engineering Agents Marketplace", 22),
                Space::new().width(Fill),
                container(search).width(238),
                control("Shortcuts (F1)", Tone::Light, Some(Message::Shortcuts))
            ]
            .spacing(12)
            .align_y(Center),
        )
        .width(Fill)
        .padding([13, 24])
        .style(|_| panel(CREAM, INK));
        let detail = match self.results.get(self.selected) {
            Some(&index) => self.detail(&self.catalog.entries[index]),
            None => container(heading("No component selected", 26))
                .center(Fill)
                .into(),
        };
        column![header, divider(LINE)]
            .extend(self.show_shortcuts.then(shortcut_guide))
            .push(
                row![
                    container(self.sidebar())
                        .width(FillPortion(35))
                        .height(Fill)
                        .style(|_| panel(Color::WHITE, INK)),
                    container(detail)
                        .width(FillPortion(65))
                        .height(Fill)
                        .style(|_| panel(INK, CREAM))
                ]
                .height(Fill),
            )
            .into()
    }

    fn sidebar(&self) -> View<'_> {
        let source = &self.source_names[self.source.map_or(0, |i| i + 1)];
        let kind_idx = self
            .kinds
            .iter()
            .position(|k| Some(*k) == self.kind)
            .map_or(0, |i| i + 1);
        let filters = row![
            pick_list(self.source_names.as_slice(), Some(source), Message::Source)
                .width(FillPortion(3))
                .text_size(13)
                .padding([8, 9])
                .style(style::select),
            pick_list(
                self.kind_names.as_slice(),
                Some(&self.kind_names[kind_idx]),
                Message::Kind
            )
            .width(FillPortion(2))
            .text_size(13)
            .padding([8, 9])
            .style(style::select)
        ]
        .spacing(8);
        let count = self.results.len();
        let title = row![
            heading("Catalog", 26),
            Space::new().width(Fill),
            mono(format!(
                "{count} {}",
                if count == 1 { "result" } else { "results" }
            ))
            .color(SOFT)
        ]
        .align_y(Center);
        let start = self.selected / PAGE_SIZE * PAGE_SIZE;
        let mut rows = Column::new().spacing(3).width(Fill);
        for (i, &index) in self.results.iter().enumerate().skip(start).take(PAGE_SIZE) {
            let entry = &self.catalog.entries[index];
            let selected = i == self.selected;
            let tone = if selected { Tone::Selected } else { Tone::List };
            let source = self
                .catalog
                .source(&entry.source)
                .map_or(entry.source.as_str(), |s| s.name.as_str());
            let labels = column![
                heading(&entry.name, 16),
                text(format!("{}  ·  {source}", entry.kind))
                    .size(12)
                    .color(if selected { STEEL } else { SOFT })
            ]
            .spacing(3);
            rows = rows.push(
                button(labels)
                    .padding([10, 12])
                    .width(Fill)
                    .on_press(Message::Select(i))
                    .style(move |t, s| tone.button(t, s)),
            );
        }
        if count == 0 {
            rows = rows.push(
                column![
                    heading("No matching components", 19),
                    text("Try another search or clear the source and type filters.")
                        .size(14)
                        .color(SOFT),
                    control("Clear filters", Tone::Light, Some(Message::Clear))
                ]
                .spacing(12)
                .padding(8),
            );
        }
        let body = column![
            container(column![title, filters].spacing(14)).padding([20, 18]),
            divider(LINE),
            scrollable(rows.padding(8)).id("results").height(Fill)
        ];
        if count <= PAGE_SIZE {
            return body.into();
        }
        let end = (start + PAGE_SIZE).min(count);
        let pager = row![
            control(
                "Previous",
                Tone::Light,
                (start > 0).then(|| Message::Select(start - PAGE_SIZE))
            ),
            container(mono(format!("{}–{end}", start + 1)).color(SOFT)).center_x(Fill),
            control(
                "Next",
                Tone::Light,
                (end < count).then_some(Message::Select(end))
            )
        ]
        .align_y(Center);
        body.push(divider(LINE))
            .push(container(pager).padding([10, 16]))
            .into()
    }

    fn detail<'a>(&'a self, entry: &'a Entry) -> View<'a> {
        let mut contents = Column::new().spacing(18).width(Fill);
        if let Some(notice) = &self.notice {
            contents = contents.push(
                container(heading(notice, 15))
                    .padding(12)
                    .width(Fill)
                    .style(|_| panel(CREAM, INK)),
            );
        }
        let (content, actions): (View<'_>, View<'_>) = match &self.stage {
            Stage::Review {
                plan,
                file,
                content_page,
            } => (
                self.review(entry, plan, *file, *content_page),
                row![
                    control("Back", Tone::Dark, Some(Message::Back)),
                    Space::new().width(Fill),
                    control(
                        "Install changes",
                        Tone::Primary,
                        plan.is_installable().then_some(Message::Install)
                    )
                ]
                .align_y(Center)
                .into(),
            ),
            _ => {
                let mut config = column![
                    mono(format!("{}  /  {}", entry.kind, entry.category)).color(STEEL),
                    heading(&entry.name, 36),
                    text(&entry.description)
                        .size(17)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    divider(SOFT),
                    heading("Upstream source", 19)
                ]
                .spacing(12);
                if let Some(source) = self.catalog.source(&entry.source) {
                    config = config.push(source_link(&source.repository, SourceLink::Repository));
                    for (i, v) in entry.variants.iter().enumerate() {
                        let path = if v.upstream_path().is_empty() {
                            "/"
                        } else {
                            v.upstream_path()
                        };
                        let link =
                            source_link(format!("{}  /  {path}", v.format), SourceLink::Variant(i));
                        config = config.push(link);
                        if let (Some(repo), Some(rev)) = (&v.repository, &v.revision) {
                            config =
                                config.push(mono(format!("Payload: {repo} @ {rev}")).color(STEEL));
                        }
                        if let Some(note) = &v.notice {
                            config = config.push(text(note).size(14).color(CREAM));
                        }
                    }
                    config = config.push(source_link(
                        format!("Revision  {}", source.revision),
                        SourceLink::Revision,
                    ));
                }
                let project = self
                    .project
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| {
                        "Choose the project that will receive these files.".to_owned()
                    });
                config = config
                    .push(divider(SOFT))
                    .push(heading("Install in project", 22))
                    .push(
                        row![
                            text("Target").size(14).width(80),
                            pick_list(&Target::ALL[..], Some(self.target), Message::Target)
                                .padding([7, 12])
                                .text_size(14)
                                .style(style::select)
                        ]
                        .align_y(Center),
                    )
                    .push(
                        row![
                            text("Folder").size(14).width(80),
                            control(
                                if self.project.is_some() {
                                    "Change folder"
                                } else {
                                    "Choose folder"
                                },
                                Tone::Dark,
                                (!matches!(
                                    self.stage,
                                    Stage::ChoosingFolder | Stage::Installing { .. }
                                ))
                                .then_some(Message::ChooseFolder)
                            )
                        ]
                        .align_y(Center),
                    )
                    .push(mono(project).color(STEEL));
                let (label, action) = match self.stage {
                    Stage::ChoosingFolder => ("Choosing folder…", None),
                    Stage::Previewing => ("Building preview…", None),
                    Stage::Installing {
                        close_after: Some(_),
                    } => ("Finishing install before closing…", None),
                    Stage::Installing { .. } => ("Installing…", None),
                    _ => (
                        "Preview changes",
                        self.project.as_ref().map(|_| Message::Preview),
                    ),
                };
                let mut actions = row![].align_y(Center);
                if matches!(self.stage, Stage::Previewing) {
                    actions = actions.push(control("Back", Tone::Dark, Some(Message::Back)));
                }
                (
                    config.into(),
                    actions
                        .push(Space::new().width(Fill))
                        .push(control(label, Tone::Primary, action))
                        .into(),
                )
            }
        };
        contents = contents.push(content);
        column![
            scrollable(container(contents).width(Fill).padding(24))
                .height(Fill)
                .id("detail"),
            divider(SOFT),
            container(actions).width(Fill).padding([14, 24])
        ]
        .into()
    }

    fn review<'a>(
        &'a self,
        entry: &'a Entry,
        plan: &'a Plan,
        index: usize,
        page: usize,
    ) -> View<'a> {
        let mut body = column![
            mono(format!("{}  /  {}", entry.kind, entry.name)).color(STEEL),
            heading("Review changes", 30),
            text(format!("{}  ·  {}", plan.target(), plan.compatibility())).size(16),
            mono(plan.project().display().to_string()),
        ]
        .spacing(12);
        for note in plan.notes() {
            body = body.push(text(note).size(14).wrapping(text::Wrapping::WordOrGlyph));
        }
        let files = plan.files();
        if files.is_empty() {
            return body.into();
        }
        if files.iter().all(|f| f.action() == Action::Unchanged) {
            body = body.push(heading("Everything is already up to date.", 16));
        }
        let mut paths = Column::new().spacing(4).width(Fill);
        for (i, change) in files.iter().enumerate() {
            let selected = i == index;
            let path = row![
                mono(change.action().to_string()).width(95),
                mono(change.path().display().to_string()).width(Fill)
            ]
            .spacing(8);
            paths = paths.push(
                button(path)
                    .width(Fill)
                    .padding([7, 10])
                    .on_press(Message::SelectFile(i))
                    .style(move |t, s| {
                        if selected { Tone::Light } else { Tone::Dark }.button(t, s)
                    }),
            );
        }
        body = body
            .push(divider(SOFT))
            .push(heading(format!("Project files ({})", files.len()), 20));
        body = if files.len() > 5 {
            body.push(scrollable(paths).id("paths").height(170))
        } else {
            body.push(paths)
        };
        if let Some(change) = files.get(index) {
            let parts = part_count(change);
            body = body
                .push(mono(plan.project().join(change.path()).display().to_string()).color(STEEL));
            if change.executable() {
                body = body.push(mono("Proposed file is executable.").color(STEEL));
            }
            if parts > 1 {
                body = body.push(
                    row![
                        control(
                            "Previous part",
                            Tone::Dark,
                            (page > 0).then_some(Message::MovePart(-1))
                        ),
                        container(mono(format!("{} of {parts}", page + 1))).center_x(Fill),
                        control(
                            "Next part",
                            Tone::Dark,
                            (page + 1 < parts).then_some(Message::MovePart(1))
                        )
                    ]
                    .align_y(Center),
                );
            }
            for (label, data) in [
                ("Current", change.before()),
                ("Proposed", Some(change.after())),
            ] {
                let label = data.map_or_else(
                    || label.to_owned(),
                    |bytes| format!("{label}  ·  {} bytes", bytes.len()),
                );
                body = body.push(heading(label, 17)).push(
                    container(mono(content_part(data, page)))
                        .padding(14)
                        .width(Fill)
                        .style(|_| panel(CREAM, INK)),
                );
            }
        }
        body.into()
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
        mono(format!(
            "{cmd}+O   Folder     {cmd}+Enter   Preview changes"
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
    column![
        container(row![browse, review].spacing(16))
            .width(Fill)
            .padding([10, 24])
            .style(|_| panel(CREAM, INK)),
        divider(LINE)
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
