use agentography::catalog::Kind;
use iced::{
    Event, Length, Rectangle, Renderer, Size, Theme,
    advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, renderer, widget::Tree},
    touch,
    widget::column,
};
use unicode_segmentation::UnicodeSegmentation;

use super::*;

// Each slot includes the gap below its card, so offscreen rows have the same extent.
const ROW_STRIDE: f32 = 124.0;
const BOTTOM_PADDING: f32 = 10.0;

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
            container(text("Component types").font(MEDIUM).size(12).style(muted))
                .padding(Padding::from([0, 16]).top(23).bottom(13)),
            scroll_pane(buttons.padding([0, 8])).height(Fill)
        ]
        .into()
    }

    fn type_button<'a>(&self, kind: Option<Kind>, label: &'a str, count: usize) -> View<'a> {
        let selected = self.kind == kind;
        let tint = if selected { foreground } else { secondary };
        let tone = if selected {
            Tone::Selected
        } else {
            Tone::Quiet
        };
        let icon = kind.map_or(Icon::Catalog, Icon::Kind);
        button(
            row![
                icon.draw(16, tint),
                text(label)
                    .font(if selected { SEMIBOLD } else { SANS })
                    .size(13)
                    .width(Fill),
                mono(count.to_string()).size(11).style(muted)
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
        .style(move |theme, status| tone.button(theme, status))
        .into()
    }

    pub(super) fn catalog_results(
        &self,
        compact: bool,
        short: bool,
        window_height: f32,
    ) -> View<'_> {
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
            container(Icon::Search.draw(17, secondary)).padding([9, 11]),
            Element::new(SearchPress {
                previewing: matches!(self.stage, Stage::Previewing),
            })
        ];
        let mut filters = column![labeled_facet(
            "Category",
            &self.category_names,
            self.category,
            Message::Category,
        )]
        .spacing(6);
        if let Some(i) = self.category
            && self.topics_by_category[i].len() > 1
        {
            filters = filters.push(labeled_facet(
                "Topic",
                &self.topics_by_category[i],
                self.topic,
                Message::Topic,
            ));
        }
        let filters = filters.push(labeled_facet(
            "Source",
            &self.source_names,
            self.source,
            Message::Source,
        ));
        let count = self.results.len();
        let mut summary = row![
            mono(format!(
                "{count} {}",
                if count == 1 { "result" } else { "results" }
            ))
            .size(12)
            .style(muted),
            Space::new().width(Fill)
        ]
        .align_y(Center);
        if !self.query.is_empty()
            || self.kind.is_some()
            || self.source.is_some()
            || self.category.is_some()
        {
            summary = summary
                .push(control("Clear filters", Tone::Quiet, Some(Message::Clear)).padding([2, 4]));
        }

        let cards = if count == 0 {
            Column::new().push(
                container(
                    column![
                        heading("No matching components", 16),
                        text("Try a different search or clear the filters.")
                            .size(13)
                            .style(muted)
                    ]
                    .spacing(5),
                )
                .width(Fill)
                .padding(16),
            )
        } else {
            self.catalog_rows(compact, window_height)
        };
        let filters = column![
            container(column![title, search, filters].spacing(if compact { 9 } else { 12 }))
                .padding(Padding::from([14, 16]).top(if compact { 12 } else { 18 })),
            divider(),
            container(summary).width(Fill).center_y(36).padding([0, 16])
        ];
        let cards = cards.padding(Padding::from([0, 12]).bottom(BOTTOM_PADDING));
        let list = |content| {
            scroll_pane(content)
                .id("results")
                .height(Fill)
                .on_scroll(move |viewport| {
                    // In a short window the filters scroll above the rows in this same pane.
                    let header = viewport.content_bounds().height
                        - count as f32 * ROW_STRIDE
                        - BOTTOM_PADDING;
                    let y = (viewport.absolute_offset().y - header.max(0.0)).max(0.0);
                    Message::CatalogScrolled((y / ROW_STRIDE) as usize)
                })
        };
        if short {
            list(filters.push(cards)).into()
        } else {
            filters.push(list(cards)).into()
        }
    }

    fn catalog_rows(&self, compact: bool, window_height: f32) -> Column<'_, Message> {
        const GROUP_SIZE: usize = 16;
        let first = self.first_catalog_row.min(self.results.len() - 1);
        let visible =
            first.saturating_sub(2)..first + (window_height / ROW_STRIDE).ceil() as usize + 3;
        let mut rows = Column::new();
        // Keep groups in stable widget slots so scrolling cannot transfer a pressed
        // button to another component. The selected group also stays available to reveal.
        for (group, entries) in self.results.chunks(GROUP_SIZE).enumerate() {
            let start = group * GROUP_SIZE;
            let end = start + entries.len();
            if (start < visible.end && end > visible.start) || (start..end).contains(&self.selected)
            {
                let mut cards = Column::new();
                for (offset, &index) in entries.iter().enumerate() {
                    cards = cards.push(
                        container(self.result_row(
                            &self.catalog.entries[index],
                            start + offset,
                            compact,
                        ))
                        .width(Fill)
                        .height(ROW_STRIDE)
                        .padding(Padding::ZERO.bottom(3))
                        .clip(true),
                    );
                }
                rows = rows.push(cards);
            } else {
                rows = rows.push(Space::new().height(entries.len() as f32 * ROW_STRIDE));
            }
        }
        rows
    }

    fn result_row<'a>(&self, entry: &'a Entry, i: usize, compact: bool) -> View<'a> {
        let source = self
            .catalog
            .source(&entry.source)
            .map_or(entry.source.as_str(), |s| s.name.as_str());
        let content = column![
            row![
                Icon::Kind(entry.kind).draw(16, secondary),
                heading(prose(&entry.name), 15).width(Fill),
                text(entry.kind.to_string()).size(11).style(muted)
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
                .width(Fill)
                .wrapping(text::Wrapping::WordOrGlyph)
            )
            .height(Fill)
            .max_height(34)
            .clip(true),
            text(format!(
                "{}  ·  {source}",
                prose(
                    entry
                        .discovery_topic()
                        .unwrap_or_else(|| entry.discovery_category())
                )
            ))
            .size(11)
            .style(muted)
        ]
        .spacing(6);
        selectable_row(
            button(content)
                .height(Fill)
                .clip(true)
                .padding([10, 12])
                .on_press(Message::OpenComponent(i)),
            i == self.selected,
        )
    }
}

// Observe the press before the input captures it and places the caret.
struct SearchPress {
    previewing: bool,
}

impl Widget<Message, Theme, Renderer> for SearchPress {
    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Fill, Fill)
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.previewing
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                    | Event::Touch(touch::Event::FingerPressed { .. })
            )
            && cursor.is_over(layout.bounds())
            && cursor.is_over(*viewport)
        {
            shell.publish(Message::SearchPressed);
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
        .style(style::select)
        .menu_style(style::menu)
        .into()
}

fn labeled_facet<'a>(
    label: &'static str,
    names: &'a [String],
    selected: Option<usize>,
    select: fn(String) -> Message,
) -> View<'a> {
    row![
        text(label).size(12).font(MEDIUM).style(muted).width(62),
        container(facet(names, selected, select))
            .width(Fill)
            .id(label),
    ]
    .align_y(Center)
    .into()
}

pub(super) fn excerpt(content: Cow<'_, str>, limit: usize) -> Cow<'_, str> {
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
