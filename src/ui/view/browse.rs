use engineering_agents_marketplace::catalog::Kind;
use iced::widget::column;
use unicode_segmentation::UnicodeSegmentation;

use super::*;

impl App {
    pub(super) fn type_navigation(&self) -> View<'_> {
        let buttons = self.kinds.iter().enumerate().fold(
            column![self.type_button(None, "All components", self.catalog.entries.len())]
                .spacing(3)
                .width(Fill),
            |buttons, (i, &kind)| {
                buttons.push(self.type_button(
                    Some(kind),
                    &self.kind_names[i + 1],
                    self.kind_count(kind),
                ))
            },
        );
        column![
            container(mono("COMPONENT TYPES").size(11).color(NAV_MUTED))
                .padding(Padding::from([0, 16]).top(23).bottom(13)),
            scroll_pane(buttons.padding([0, 8])).height(Fill)
        ]
        .into()
    }

    fn type_button<'a>(&self, kind: Option<Kind>, label: &'a str, count: usize) -> View<'a> {
        let selected = self.kind == kind;
        let tint = if selected { WHITE } else { NAV_MUTED };
        let icon = kind.map_or(Icon::Catalog, Icon::Kind);
        button(
            row![
                icon.draw(16, tint),
                text(label).font(MEDIUM).size(13).width(Fill),
                mono(count.to_string()).size(11).color(tint)
            ]
            .spacing(6)
            .align_y(Center),
        )
        .padding([9, 8])
        .width(Fill)
        .on_press(Message::Kind(kind.map_or_else(
            || self.kind_names[0].clone(),
            |kind| kind.to_string(),
        )))
        .style(move |_, status| style::navigation(selected, status))
        .into()
    }

    pub(super) fn catalog_results(&self, compact: bool) -> View<'_> {
        let mut title = row![heading(
            if compact {
                "Catalog"
            } else {
                "Component catalog"
            },
            24
        )]
        .align_y(Center);
        if compact {
            let kind = self.kinds.iter().position(|k| Some(*k) == self.kind);
            title = title
                .push(Space::new().width(Fill))
                .push(container(facet(&self.kind_names, kind, Message::Kind)).width(112));
        }
        let input = text_input("Search components", &self.query)
            .id("search")
            .on_input_maybe(
                (!matches!(self.stage, Stage::Installing { .. })).then_some(Message::Query),
            )
            .size(14)
            .padding(Padding::from([9, 10]).left(37))
            .style(style::search);
        let search = stack![
            input,
            container(Icon::Search.draw(17, MUTED)).padding([9, 11])
        ];
        let filters = column![
            row![
                text("Source").size(12).font(MEDIUM).color(MUTED).width(62),
                facet(&self.source_names, self.source, Message::Source)
            ]
            .align_y(Center),
            row![
                text("Category")
                    .size(12)
                    .font(MEDIUM)
                    .color(MUTED)
                    .width(62),
                facet(&self.category_names, self.category, Message::Category)
            ]
            .align_y(Center)
        ]
        .spacing(6);
        let count = self.results.len();
        let mut summary = row![
            mono(format!(
                "{count} {}",
                if count == 1 { "result" } else { "results" }
            ))
            .size(12)
            .color(MUTED),
            Space::new().width(Fill)
        ]
        .align_y(Center);
        if !self.query.is_empty()
            || self.kind.is_some()
            || self.source.is_some()
            || self.category.is_some()
        {
            summary = summary
                .push(control("Clear filters", Tone::Link, Some(Message::Clear)).padding([2, 4]));
        }

        let start = self.selected / PAGE_SIZE * PAGE_SIZE;
        let mut cards = Column::new().spacing(7);
        for (i, &index) in self.results.iter().enumerate().skip(start).take(PAGE_SIZE) {
            cards = cards.push(self.result_card(&self.catalog.entries[index], i, compact));
        }
        if count == 0 {
            cards = cards.push(
                container(
                    column![
                        heading("No matching components", 16),
                        text("Try a different search or clear the filters.")
                            .size(13)
                            .color(MUTED)
                    ]
                    .spacing(5),
                )
                .width(Fill)
                .padding(16)
                .style(|_| surface(WHITE, INK, LINE, 6.0)),
            );
        }
        let mut body = column![
            container(column![title, search, filters].spacing(if compact { 9 } else { 12 }))
                .padding(Padding::from([14, 16]).top(if compact { 12 } else { 18 })),
            divider(),
            container(summary).width(Fill).center_y(36).padding([0, 16]),
            scroll_pane(cards.padding(Padding::from([0, 12]).bottom(10)))
                .id("results")
                .height(Fill)
        ];
        if count > PAGE_SIZE {
            body = body.push(divider()).push(
                container(pager(start, count, PAGE_SIZE, Message::Select))
                    .width(Fill)
                    .padding([6, 8])
                    .style(|_| panel(WHITE, INK)),
            );
        }
        body.into()
    }

    fn result_card<'a>(&self, entry: &'a Entry, i: usize, compact: bool) -> View<'a> {
        let selected = i == self.selected;
        let tone = if selected { Tone::Selected } else { Tone::List };
        let tint = if selected { RED } else { MUTED };
        let tile = container(Icon::Kind(entry.kind).draw(17, tint))
            .center(28)
            .style(move |_| surface(if selected { WHITE } else { RAIL }, tint, LINE, 5.0));
        let source = self
            .catalog
            .source(&entry.source)
            .map_or(entry.source.as_str(), |s| s.name.as_str());
        let content = column![
            row![
                tile,
                heading(prose(&entry.name), 15).color(INK).width(Fill),
                mono(entry.kind.to_string()).size(11).color(tint)
            ]
            .align_y(Center)
            .spacing(8),
            container(
                Text::new(excerpt(
                    prose(&entry.description),
                    if compact { 70 } else { 82 }
                ))
                .size(13)
                .line_height(1.3)
                .color(INK)
                .width(Fill)
                .wrapping(text::Wrapping::WordOrGlyph)
            )
            .max_height(34)
            .clip(true),
            text(format!("{}  ·  {source}", prose(&entry.category)))
                .size(11)
                .color(MUTED)
        ]
        .spacing(6);
        let card = button(content)
            .padding([10, 12])
            .width(Fill)
            .on_press(Message::Select(i))
            .style(move |theme, status| tone.button(theme, status));
        if selected {
            stack![
                card,
                container(container(Space::new().width(3).height(27)).style(|_| panel(RED, RED)))
                    .padding(Padding::ZERO.top(11))
            ]
            .into()
        } else {
            card.into()
        }
    }
}

fn facet<'a>(
    names: &'a [String],
    selected: Option<usize>,
    select: fn(String) -> Message,
) -> View<'a> {
    pick_list(names, Some(&names[selected.map_or(0, |i| i + 1)]), select)
        .width(Fill)
        .text_size(12)
        .padding([5, 9])
        .menu_height(310)
        .style(style::select)
        .into()
}

fn excerpt(content: Cow<'_, str>, limit: usize) -> Cow<'_, str> {
    let Some((end, next)) = content.grapheme_indices(true).nth(limit) else {
        return content;
    };
    let prefix = &content[..end];
    let whole_words = if next.starts_with(char::is_whitespace) {
        prefix
    } else {
        prefix
            .rsplit_once(char::is_whitespace)
            .map_or(prefix, |(words, _)| words)
    };
    let words = whole_words.trim_end_matches([',', ';', ':', ' ']);
    if words.ends_with(['.', '?', '!']) {
        words.to_owned().into()
    } else {
        format!("{words}…").into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_excerpts_keep_whole_words_and_valid_utf8() {
        assert_eq!(excerpt("A short entry.".into(), 14), "A short entry.");
        assert_eq!(excerpt("Résumé of this component".into(), 12), "Résumé of…");
        assert_eq!(excerpt("Two words here".into(), 9), "Two words…");
        assert_eq!(
            excerpt("First sentence. More.".into(), 15),
            "First sentence."
        );
        assert_eq!(excerpt("日本語日本語".into(), 4), "日本語日…");
        assert_eq!(excerpt("e\u{301}xyz".into(), 1), "e\u{301}…");
    }
}
