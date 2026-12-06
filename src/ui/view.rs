use std::{borrow::Cow, fmt::Write, path::Path};

use engineering_agents_marketplace::{
    catalog::Entry,
    install::{Action, Change, Plan, Target},
};
use iced::{
    Alignment::Center,
    Element, Fill, Padding,
    widget::{
        Button, Column, Space, Text, button, column, container, markdown, pick_list, responsive,
        row, scrollable, stack, svg, text, text_input,
    },
};

use super::{
    App, FILE_PAGE_SIZE, Message, PAGE_SIZE, SourceLink, Stage,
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
    let color = match (tone, message.is_some()) {
        (Tone::Primary, true) => WHITE,
        (Tone::Link, true) => BLUE,
        _ => MUTED,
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

fn divider<'a>() -> View<'a> {
    container(Space::new().height(1))
        .width(Fill)
        .style(|_| panel(LINE, LINE))
        .into()
}

fn source_link(label: impl Into<String>, destination: SourceLink) -> View<'static> {
    button(
        row![Icon::Source.draw(14, BLUE), mono(label.into())]
            .spacing(7)
            .align_y(Center),
    )
    .padding([3, 0])
    .on_press(Message::OpenSource(destination))
    .style(|theme, status| Tone::Link.button(theme, status))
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
        container(text(format!("{}–{end}", start + 1)).size(12).color(MUTED)).center_x(Fill),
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
        let header = container(
            row![
                svg(svg::Handle::from_memory(
                    &include_bytes!("../../assets/logo-under-cover.svg")[..]
                ))
                .width(30)
                .height(30),
                heading("Engineering Agents Marketplace", 18),
                Space::new().width(Fill),
                icon_control(
                    "Shortcuts",
                    Icon::Shortcuts,
                    Tone::Quiet,
                    Some(Message::Shortcuts)
                )
            ]
            .spacing(10)
            .align_y(Center),
        )
        .width(Fill)
        .height(54)
        .center_y(54)
        .padding([0, 20])
        .style(|_| panel(WHITE, INK));
        column![header, divider()]
            .extend(self.show_shortcuts.then(shortcut_guide))
            .push(responsive(move |size| {
                let narrow = size.width < 1000.0;
                let detail = match self.results.get(self.selected) {
                    Some(&i) => self.detail(&self.catalog.entries[i], i, narrow),
                    None => container(text("No component selected").size(17).color(MUTED))
                        .center(Fill)
                        .into(),
                };
                row![
                    container(self.sidebar())
                        .width(if narrow { 260 } else { 328 })
                        .height(Fill)
                        .style(|_| panel(RAIL, INK)),
                    container(Space::new().width(1))
                        .height(Fill)
                        .style(|_| panel(LINE, LINE)),
                    container(detail)
                        .width(Fill)
                        .height(Fill)
                        .style(|_| panel(WHITE, INK))
                ]
                .height(Fill)
                .into()
            }))
            .into()
    }

    fn sidebar(&self) -> View<'_> {
        let input = text_input("Search catalog", &self.query)
            .id("search")
            .on_input_maybe(
                (!matches!(self.stage, Stage::Installing { .. })).then_some(Message::Query),
            )
            .size(14)
            .padding(Padding::from([9, 12]).left(37))
            .style(style::search);
        let search = stack![
            input,
            container(Icon::Search.draw(17, MUTED)).padding([9, 11])
        ]
        .width(Fill);
        let source = &self.source_names[self.source.map_or(0, |i| i + 1)];
        let kind_idx = self
            .kinds
            .iter()
            .position(|k| Some(*k) == self.kind)
            .map_or(0, |i| i + 1);
        let filters = row![
            pick_list(
                self.kind_names.as_slice(),
                Some(&self.kind_names[kind_idx]),
                Message::Kind
            )
            .width(94)
            .text_size(12)
            .padding([6, 9])
            .style(style::select),
            pick_list(self.source_names.as_slice(), Some(source), Message::Source)
                .width(Fill)
                .text_size(12)
                .padding([6, 9])
                .style(style::select)
        ]
        .spacing(6);
        let count = self.results.len();
        let title = row![
            heading("Catalog", 22),
            Space::new().width(Fill),
            text(format!(
                "{count} {}",
                if count == 1 { "result" } else { "results" }
            ))
            .size(12)
            .color(MUTED)
        ]
        .align_y(Center);
        let start = self.selected / PAGE_SIZE * PAGE_SIZE;
        let mut rows = Column::new().spacing(2).width(Fill);
        for (i, &index) in self.results.iter().enumerate().skip(start).take(PAGE_SIZE) {
            let entry = &self.catalog.entries[index];
            let selected = i == self.selected;
            let tone = if selected { Tone::Selected } else { Tone::List };
            let tint = if selected { BLUE } else { MUTED };
            let source = self
                .catalog
                .source(&entry.source)
                .map_or(entry.source.as_str(), |s| s.name.as_str());
            let labels = column![
                Text::new(prose(&entry.name))
                    .size(14)
                    .font(MEDIUM)
                    .wrapping(text::Wrapping::WordOrGlyph),
                text(format!("{} · {source}", entry.kind))
                    .size(11)
                    .color(tint)
            ]
            .spacing(3)
            .width(Fill);
            rows = rows.push(
                button(
                    row![Icon::Kind(entry.kind).draw(18, tint), labels]
                        .spacing(10)
                        .align_y(Center),
                )
                .padding([9, 10])
                .width(Fill)
                .on_press(Message::Select(i))
                .style(move |t, s| tone.button(t, s)),
            );
        }
        if count == 0 {
            rows = rows.push(
                column![
                    heading("No matches", 16),
                    text("Try another search or clear the filters.")
                        .size(13)
                        .color(MUTED),
                    control("Clear filters", Tone::Light, Some(Message::Clear))
                ]
                .spacing(10)
                .padding(10),
            );
        }
        let mut body = column![
            container(column![title, search, filters].spacing(10)).padding([16, 14]),
            divider(),
            scrollable(rows.padding(8)).id("results").height(Fill)
        ];
        if count > PAGE_SIZE {
            body = body
                .push(divider())
                .push(container(pager(start, count, PAGE_SIZE, Message::Select)).padding([7, 10]));
        }
        body.into()
    }

    fn detail<'a>(&'a self, entry: &'a Entry, index: usize, narrow: bool) -> View<'a> {
        let inset = if narrow { 16 } else { 32 };
        let mut contents = Column::new().spacing(16).width(Fill);
        if let Some(notice) = &self.notice {
            contents = contents.push(
                container(text(notice).size(14))
                    .padding(12)
                    .width(Fill)
                    .style(|_| surface(RAIL, INK, LINE, 10.0)),
            );
        }
        let (body, footer): (View<'_>, View<'_>) = match &self.stage {
            Stage::Review {
                plan,
                file,
                content_page,
            } => (
                self.review(entry, plan, *file, *content_page),
                row![
                    control("Back", Tone::Light, Some(Message::Back)),
                    Space::new().width(Fill),
                    icon_control(
                        "Install changes",
                        Icon::Review,
                        Tone::Primary,
                        plan.is_installable().then_some(Message::Install)
                    )
                ]
                .align_y(Center)
                .into(),
            ),
            _ => (
                self.description(entry, index),
                self.install_controls(narrow),
            ),
        };
        column![
            scrollable(
                container(contents.push(body))
                    .width(Fill)
                    .padding([if narrow { 18 } else { 26 }, inset])
            )
            .height(Fill)
            .id("detail"),
            divider(),
            container(footer).width(Fill).padding([12, inset])
        ]
        .into()
    }

    fn description<'a>(&'a self, entry: &'a Entry, index: usize) -> View<'a> {
        let mut meta = row![
            Icon::Kind(entry.kind).draw(16, MUTED),
            text(format!("{}  /  {}", entry.kind, prose(&entry.category)))
                .size(13)
                .color(MUTED)
        ]
        .spacing(7)
        .align_y(Center);
        meta = meta.push(Space::new().width(Fill));
        if let Some(source) = self.catalog.source(&entry.source) {
            meta = meta.push(
                button(
                    row![text(&source.name).size(12), Icon::Down.draw(12, BLUE)]
                        .spacing(6)
                        .align_y(Center),
                )
                .padding([3, 6])
                .on_press(Message::Sources)
                .style(|t, s| Tone::Link.button(t, s)),
            );
        }
        let mut body = column![
            meta,
            heading(prose(&entry.name), 32),
            Text::new(prose(&entry.description))
                .size(15)
                .color(MUTED)
                .wrapping(text::Wrapping::WordOrGlyph)
        ]
        .spacing(12);
        if self.show_sources
            && let Some(source) = self.catalog.source(&entry.source)
        {
            let mut links = column![source_link(
                source.repository.clone(),
                SourceLink::Repository
            )]
            .spacing(5);
            for (i, variant) in entry.variants.iter().enumerate() {
                let path = variant.upstream_path();
                links = links.push(source_link(
                    format!(
                        "{} / {}",
                        variant.format,
                        if path.is_empty() { "/" } else { path }
                    ),
                    SourceLink::Variant(i),
                ));
                if let (Some(repo), Some(rev)) = (&variant.repository, &variant.revision) {
                    links = links.push(mono(format!("Payload: {repo} @ {rev}")).color(MUTED));
                }
                if let Some(note) = &variant.notice {
                    links = links.push(text(note).size(13));
                }
            }
            links = links.push(source_link(
                format!("Revision {}", source.revision),
                SourceLink::Revision,
            ));
            body = body.push(
                container(links)
                    .width(Fill)
                    .padding(12)
                    .style(|_| surface(RAIL, INK, LINE, 10.0)),
            );
        }
        body = body.push(Space::new().height(2)).push(divider());
        let doc = self.documents.get(index);
        let mut heading_row = row![heading("Documentation", 17)]
            .spacing(8)
            .align_y(Center);
        if let Some(Ok(Some(doc))) = doc {
            let name = Path::new(&doc.path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(doc.path.as_str());
            heading_row = heading_row.push(Space::new().width(Fill)).push(
                button(
                    row![mono(name), Icon::Source.draw(13, BLUE)]
                        .spacing(5)
                        .align_y(Center),
                )
                .padding([4, 5])
                .on_press(Message::DocumentLink(doc.url.clone()))
                .style(|t, s| Tone::Link.button(t, s)),
            );
        }
        body = body.push(heading_row);
        match doc {
            Some(Ok(Some(doc))) => body.push(
                container(markdown::view_with(
                    &doc.items,
                    style::document_text(),
                    &Discovery,
                ))
                .max_width(640),
            ),
            Some(Ok(None)) => body.push(
                text("This component has no Markdown document in its pinned source files.")
                    .size(14)
                    .color(MUTED),
            ),
            Some(Err(error)) => body.push(
                column![
                    text(format!("Could not load documentation. {error}"))
                        .size(14)
                        .color(MUTED),
                    control("Retry", Tone::Light, Some(Message::RetryDocument))
                ]
                .spacing(10),
            ),
            None => body.push(text("Loading source document…").size(14).color(MUTED)),
        }
        .into()
    }

    fn install_controls(&self, narrow: bool) -> View<'_> {
        let busy = matches!(self.stage, Stage::ChoosingFolder | Stage::Installing { .. });
        let target = pick_list(&Target::ALL[..], Some(self.target), Message::Target)
            .padding([6, 10])
            .text_size(13)
            .style(style::select);
        let (label, icon, action) = match self.stage {
            Stage::ChoosingFolder => ("Choosing folder…", Icon::Folder, None),
            Stage::Previewing => ("Building review…", Icon::Review, None),
            Stage::Installing {
                close_after: Some(_),
            } => ("Finishing install…", Icon::Review, None),
            Stage::Installing { .. } => ("Installing…", Icon::Review, None),
            _ if self.project.is_none() => (
                "Choose project folder",
                Icon::Folder,
                Some(Message::ChooseFolder),
            ),
            _ => ("Review changes", Icon::Review, Some(Message::Preview)),
        };
        let mut actions = row![].spacing(8).align_y(Center);
        if matches!(self.stage, Stage::Previewing) {
            actions = actions.push(control("Back", Tone::Quiet, Some(Message::Back)));
        }
        actions = actions.push(icon_control(label, icon, Tone::Primary, action));
        let mut selected = row![text("Target").size(12).color(MUTED), target]
            .spacing(8)
            .align_y(Center);
        let mut body = Column::new().spacing(7);
        if let Some(path) = &self.project {
            body = body.push(mono(path.display().to_string()).color(MUTED));
            selected = selected.push(icon_control(
                "Change folder",
                Icon::Folder,
                Tone::Light,
                (!busy).then_some(Message::ChooseFolder),
            ));
        }
        if narrow {
            body.push(selected)
                .push(container(actions).align_right(Fill))
                .into()
        } else {
            body.push(selected.push(Space::new().width(Fill)).push(actions))
                .into()
        }
    }

    fn review<'a>(
        &'a self,
        entry: &'a Entry,
        plan: &'a Plan,
        index: usize,
        page: usize,
    ) -> View<'a> {
        let mut body = column![
            row![
                Icon::Kind(entry.kind).draw(16, MUTED),
                text(format!("{}  /  {}", entry.kind, prose(&entry.name)))
                    .size(13)
                    .color(MUTED)
            ]
            .spacing(7)
            .align_y(Center),
            heading("Review changes", 32),
            text(format!("{}  ·  {}", plan.target(), plan.compatibility()))
                .size(15)
                .font(MEDIUM),
            mono(plan.project().display().to_string()).color(MUTED)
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
        body = body
            .push(divider())
            .push(heading(format!("Project files ({})", files.len()), 18));
        let mut paths = Column::new().spacing(3).width(Fill);
        let start = index / FILE_PAGE_SIZE * FILE_PAGE_SIZE;
        for (i, change) in files.iter().enumerate().skip(start).take(FILE_PAGE_SIZE) {
            let selected = i == index;
            let tint = if selected { BLUE } else { MUTED };
            let path = row![
                Icon::Document.draw(15, tint),
                text(change.action().to_string()).size(12).width(76),
                mono(change.path().display().to_string()).width(Fill)
            ]
            .spacing(6)
            .align_y(Center);
            paths = paths.push(
                button(path)
                    .width(Fill)
                    .padding([7, 9])
                    .on_press(Message::SelectFile(i))
                    .style(move |t, s| {
                        if selected { Tone::Selected } else { Tone::List }.button(t, s)
                    }),
            );
        }
        body = if files.len() > 5 {
            body.push(scrollable(paths).id("paths").height(160))
        } else {
            body.push(paths)
        };
        if files.len() > FILE_PAGE_SIZE {
            body = body.push(pager(
                start,
                files.len(),
                FILE_PAGE_SIZE,
                Message::SelectFile,
            ));
        }
        if let Some(change) = files.get(index) {
            let parts = part_count(change);
            body = body
                .push(mono(plan.project().join(change.path()).display().to_string()).color(MUTED));
            if change.executable() {
                body = body.push(mono("Proposed file is executable.").color(MUTED));
            }
            if parts > 1 {
                body = body.push(
                    row![
                        control(
                            "Previous part",
                            Tone::Light,
                            (page > 0).then_some(Message::MovePart(-1))
                        ),
                        container(mono(format!("{} of {parts}", page + 1))).center_x(Fill),
                        control(
                            "Next part",
                            Tone::Light,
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
                body = body.push(heading(label, 15)).push(
                    container(mono(content_part(data, page)))
                        .padding(14)
                        .width(Fill)
                        .style(|_| surface(RAIL, INK, LINE, 10.0)),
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
        mono(format!("{cmd}+O   Folder     {cmd}+Enter   Review changes")),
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
            .style(|_| panel(RAIL, INK)),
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
