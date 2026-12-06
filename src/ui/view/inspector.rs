use super::*;
use iced::widget::column;

impl App {
    pub(super) fn detail<'a>(&'a self, entry: &'a Entry, index: usize, narrow: bool) -> View<'a> {
        if let Stage::Review {
            plan,
            file,
            content_page,
        } = &self.stage
        {
            return self.review(entry, plan, *file, *content_page, narrow);
        }

        let inset = if narrow { 20 } else { 28 };
        let mut body = Column::new().spacing(20).width(Fill);
        if let Some(notice) = &self.notice {
            body = body.push(
                container(text(notice).size(14))
                    .width(Fill)
                    .padding(12)
                    .style(style::inset),
            );
        }
        let kind = row![
            Icon::Kind(entry.kind).draw(15, secondary),
            text(entry.kind.to_string())
                .size(12)
                .font(MEDIUM)
                .style(muted)
        ]
        .spacing(6)
        .align_y(Center);
        let category = prose(entry.discovery_category());
        let path = match entry.discovery_topic() {
            Some(topic) => format!("{category}  /  {}", prose(topic)).into(),
            None => category,
        };
        let header = column![
            row![kind, Text::new(path).size(13).style(muted).width(Fill)]
                .spacing(10)
                .align_y(Center),
            heading(prose(&entry.name), if narrow { 30 } else { 34 }),
            Text::new(prose(&entry.description))
                .size(15)
                .style(muted)
                .wrapping(text::Wrapping::WordOrGlyph)
        ]
        .spacing(10);
        let source = self.catalog.source(&entry.source);
        let source_name = source.map_or(entry.source.as_str(), |source| source.name.as_str());
        let formats = entry
            .variants
            .iter()
            .map(|variant| variant.format.to_string())
            .collect::<Vec<_>>()
            .join(" · ");
        let metadata = row![
            column![
                text("Catalog source").size(11).style(muted),
                text(source_name).size(14).font(MEDIUM)
            ]
            .spacing(4)
            .width(Fill),
            column![
                text("Source formats").size(11).style(muted),
                text(formats).size(14).font(MEDIUM)
            ]
            .spacing(4)
            .width(Fill),
        ]
        .spacing(12);
        let tab = |label: &'static str, current: bool| {
            let label = text(label)
                .size(14)
                .font(if current { SEMIBOLD } else { SANS });
            let label = if current {
                label.style(|theme| text::Style {
                    color: Some(foreground(theme)),
                })
            } else {
                label.style(muted)
            };
            column![
                button(label)
                    .padding([8, 10])
                    .on_press_maybe((!current).then_some(Message::Sources))
                    .style(|t, s| Tone::Quiet.button(t, s)),
                container(Space::new().height(if current { 2 } else { 1 }))
                    .width(Fill)
                    .style(if current {
                        style::indicator
                    } else {
                        style::line
                    }),
            ]
            .width(iced::Shrink)
        };
        let tabs = row![
            tab("Documentation", !self.show_sources),
            tab("Source", self.show_sources),
            container(Space::new().height(1))
                .width(Fill)
                .style(style::line)
        ]
        .align_y(iced::Alignment::End);
        let content = if self.show_sources {
            self.provenance(entry)
        } else {
            self.documentation(index)
        };
        body = body
            .push(header)
            .push(metadata)
            .push(column![tabs, content].spacing(16));
        column![
            scroll_pane(body.padding(inset)).height(Fill).id("detail"),
            divider(),
            container(self.install_controls())
                .width(Fill)
                .padding([13, inset])
        ]
        .into()
    }

    fn provenance<'a>(&'a self, entry: &'a Entry) -> View<'a> {
        let Some(source) = self.catalog.source(&entry.source) else {
            return text("No source details are available for this component.")
                .size(14)
                .style(muted)
                .into();
        };
        let mut body = column![
            column![
                heading("Repository", 13),
                source_link(source.repository.clone(), SourceLink::Repository)
            ]
            .spacing(3),
            column![
                heading("Pinned revision", 13),
                source_link(source.revision.clone(), SourceLink::Revision)
            ]
            .spacing(3),
            column![
                heading("Source category", 13),
                Text::new(prose(&entry.category)).size(14),
            ]
            .spacing(3),
        ]
        .spacing(16);
        for (i, variant) in entry.variants.iter().enumerate() {
            let path = variant.upstream_path();
            let mut item = column![
                heading(format!("{} source path", variant.format), 13),
                source_link(
                    if path.is_empty() { "/" } else { path },
                    SourceLink::Variant(i)
                )
            ]
            .spacing(4);
            if let (Some(repo), Some(revision)) = (&variant.repository, &variant.revision) {
                item = item.push(mono(format!("Payload from {repo} @ {revision}")).style(muted));
            }
            if let Some(note) = &variant.notice {
                item = item.push(Text::new(prose(note)).size(13).style(muted));
            }
            body = body.push(item);
        }
        body.into()
    }

    fn documentation(&self, index: usize) -> View<'_> {
        match self.documents.get(index) {
            Some(Ok(Some(doc))) => {
                let name = Path::new(&doc.path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(doc.path.as_str());
                let link = button(
                    row![
                        Icon::Document.draw(15, secondary),
                        mono(name),
                        Icon::Source.draw(12, secondary)
                    ]
                    .spacing(6)
                    .align_y(Center),
                )
                .padding([2, 0])
                .on_press(Message::DocumentLink(doc.url.clone()))
                .style(|t, s| Tone::Quiet.button(t, s));
                column![
                    link,
                    container(markdown::view_with(
                        &doc.items,
                        style::document_text(self.is_dark()),
                        &Discovery
                    ))
                    .max_width(660)
                ]
                .spacing(14)
                .into()
            }
            Some(Ok(None)) => {
                text("This component has no documentation in its pinned source files.")
                    .size(14)
                    .style(muted)
                    .into()
            }
            Some(Err(error)) => column![
                heading("Documentation unavailable", 16),
                text(error).size(13).style(muted),
                control("Retry", Tone::Outlined, Some(Message::RetryDocument))
            ]
            .spacing(8)
            .into(),
            None => text("Loading source document…")
                .size(14)
                .style(muted)
                .into(),
        }
    }

    fn install_controls(&self) -> View<'_> {
        let busy = matches!(self.stage, Stage::ChoosingFolder | Stage::Installing { .. });
        let target = pick_list(&Target::ALL[..], Some(self.target), Message::Target)
            .padding([7, 9])
            .text_size(13)
            .style(style::select)
            .menu_style(style::menu);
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
        let mut body = Column::new().spacing(9);
        if let Some(path) = &self.project {
            body = body.push(
                row![
                    Icon::Folder.draw(16, secondary),
                    mono(path.display().to_string()).style(muted).width(Fill),
                    control(
                        "Change folder",
                        Tone::Quiet,
                        (!busy).then_some(Message::ChooseFolder)
                    ),
                ]
                .spacing(7)
                .align_y(Center),
            );
        }
        let mut actions = row![
            text("Target").size(12).font(MEDIUM).style(muted),
            target,
            Space::new().width(Fill)
        ]
        .spacing(8)
        .align_y(Center);
        if matches!(self.stage, Stage::Previewing) {
            actions = actions.push(control("Back", Tone::Quiet, Some(Message::Back)));
        }
        body.push(actions.push(icon_control(label, icon, Tone::Primary, action)))
            .into()
    }

    fn review<'a>(
        &'a self,
        entry: &'a Entry,
        plan: &'a Plan,
        index: usize,
        page: usize,
        narrow: bool,
    ) -> View<'a> {
        let inset = if narrow { 20 } else { 28 };
        let header = row![
            column![
                row![
                    Icon::Kind(entry.kind).draw(15, secondary),
                    Text::new(prose(&entry.name)).size(13).font(MEDIUM)
                ]
                .spacing(7)
                .align_y(Center),
                heading("Review changes", 30),
            ]
            .spacing(5)
            .width(Fill),
            column![
                text(plan.target().to_string()).font(SEMIBOLD).size(14),
                mono(plan.project().display().to_string()).style(muted)
            ]
            .align_x(iced::Alignment::End)
            .spacing(4)
            .width(Fill)
        ]
        .align_y(Center)
        .spacing(16);
        let files = plan.files();
        let counts = [Action::Add, Action::Modify, Action::Unchanged]
            .into_iter()
            .filter_map(|action| {
                let count = files
                    .iter()
                    .filter(|change| change.action() == action)
                    .count();
                let label = match action {
                    Action::Add => "to add",
                    Action::Modify => "to modify",
                    Action::Unchanged => "unchanged",
                };
                (count > 0).then(|| format!("{count} {label}"))
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let mut nav = column![heading(format!("Project files ({})", files.len()), 17)]
            .width(Fill)
            .spacing(8);
        if files.is_empty() {
            nav = nav.push(text("No files in this plan.").size(13).style(muted));
        } else {
            let start = index / FILE_PAGE_SIZE * FILE_PAGE_SIZE;
            let mut paths = Column::new().spacing(3);
            for (i, change) in files.iter().enumerate().skip(start).take(FILE_PAGE_SIZE) {
                let selected = i == index;
                let tint = if selected { foreground } else { secondary };
                let path = column![
                    mono(change.path().display().to_string()).size(12),
                    text(change.action().to_string()).size(11).style(muted)
                ]
                .spacing(4)
                .width(Fill);
                paths = paths.push(selectable_row(
                    button(
                        row![Icon::Document.draw(16, tint), path]
                            .spacing(8)
                            .align_y(Center),
                    )
                    .padding([8, 9])
                    .on_press(Message::SelectFile(i)),
                    selected,
                ));
            }
            nav = nav
                .push(text(counts).size(12).style(muted))
                .push(divider())
                .push(scroll_pane(paths).id("paths").height(Fill));
            if files.len() > FILE_PAGE_SIZE {
                nav = nav.push(pager(
                    start,
                    files.len(),
                    FILE_PAGE_SIZE,
                    Message::SelectFile,
                ));
            }
        }
        let mut contents = column![heading(plan.compatibility().to_string(), 16)].spacing(7);
        for note in plan.notes() {
            contents = contents.push(text(note).size(14).wrapping(text::Wrapping::WordOrGlyph));
        }
        if !files.is_empty() && files.iter().all(|f| f.action() == Action::Unchanged) {
            contents = contents.push(text("Everything is already up to date.").size(14));
        }
        let compatibility = container(contents)
            .width(Fill)
            .padding([12, 15])
            .style(style::inset);
        let mut preview = column![compatibility].width(Fill).spacing(20);
        if let Some(change) = files.get(index) {
            let mut file = column![mono(change.path().display().to_string()).size(15)].spacing(8);
            if change.executable() {
                file = file.push(text("Proposed file is executable.").size(12).style(muted));
            }
            let parts = part_count(change);
            if parts > 1 {
                file = file.push(
                    row![
                        control(
                            "Previous part",
                            Tone::Outlined,
                            (page > 0).then_some(Message::MovePart(-1))
                        ),
                        mono(format!("Part {} of {parts}", page + 1)).style(muted),
                        control(
                            "Next part",
                            Tone::Outlined,
                            (page + 1 < parts).then_some(Message::MovePart(1))
                        ),
                    ]
                    .spacing(10)
                    .align_y(Center),
                );
            }
            preview = preview.push(file);
            let current = byte_panel("Current", change.before(), page);
            let proposed = byte_panel("Proposed", Some(change.after()), page);
            if change.before().is_some() && !narrow {
                preview = preview.push(row![current, proposed].spacing(14));
            } else {
                preview = preview.push(current).push(proposed);
            }
        }
        let workspace = row![
            container(nav)
                .width(if narrow { 245 } else { 280 })
                .height(Fill)
                .padding([18, 14])
                .style(style::rail),
            container(Space::new().width(1))
                .height(Fill)
                .style(style::line),
            scroll_pane(preview.padding([20, inset]))
                .id("detail")
                .height(Fill)
                .width(Fill),
        ];
        let footer = row![
            icon_control(
                "Back to catalog",
                Icon::Previous,
                Tone::Outlined,
                Some(Message::Back)
            ),
            Space::new().width(Fill),
            icon_control(
                "Install changes",
                Icon::Review,
                Tone::Primary,
                plan.is_installable().then_some(Message::Install)
            )
        ]
        .align_y(Center);
        column![
            container(header).width(Fill).padding([16, inset]),
            divider(),
            workspace.height(Fill),
            divider(),
            container(footer).width(Fill).padding([12, inset]),
        ]
        .into()
    }
}

fn byte_panel<'a>(label: &'static str, data: Option<&'a [u8]>, page: usize) -> View<'a> {
    let Some(bytes) = data else {
        return row![
            heading(label, 14),
            text(content_part(data, page)).size(13).style(muted)
        ]
        .spacing(10)
        .align_y(Center)
        .into();
    };
    let title = row![
        heading(label, 14),
        Space::new().width(Fill),
        mono(format!("{} bytes", bytes.len())).size(11).style(muted)
    ]
    .align_y(Center);
    container(column![
        container(title)
            .padding([8, 12])
            .width(Fill)
            .style(style::rail),
        divider(),
        container(mono(content_part(data, page)))
            .padding(12)
            .width(Fill),
    ])
    .padding(1)
    .width(Fill)
    .style(style::inset)
    .into()
}
