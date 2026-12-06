use std::{borrow::Cow, collections::VecDeque, sync::Arc, thread};

use engineering_agents_marketplace::catalog::{Catalog, Document};
use iced::{
    Element, Fill, Task,
    futures::channel::oneshot,
    padding,
    widget::{container, markdown, rich_text, scrollable, text, text::Span},
};
use unicode_properties::{EmojiStatus, UnicodeEmoji};
use unicode_segmentation::UnicodeSegmentation;
use url::Url;

use super::{Message, style};

fn emoji(grapheme: &str) -> bool {
    let first = grapheme.chars().next().unwrap();
    if grapheme.contains('\u{fe0e}') || !first.is_emoji_char() {
        return false;
    }
    grapheme.contains(['\u{fe0f}', '\u{20e3}'])
        || grapheme.chars().any(|c| {
            matches!(
                c.emoji_status(),
                EmojiStatus::EmojiPresentation
                    | EmojiStatus::EmojiPresentationAndModifierBase
                    | EmojiStatus::EmojiPresentationAndEmojiComponent
                    | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent
            )
        })
}

pub(super) fn prose(source: &str) -> Cow<'_, str> {
    if source.is_ascii() || !source.graphemes(true).any(emoji) {
        return source.into();
    }
    let mut displayed = String::with_capacity(source.len());
    for word in source.split_inclusive(char::is_whitespace) {
        if word.contains("://") {
            displayed.push_str(word);
            continue;
        }
        let mut skip_space = false;
        for glyph in word.graphemes(true) {
            if emoji(glyph) {
                skip_space = displayed.is_empty() || displayed.ends_with(char::is_whitespace);
            } else {
                if glyph != " " || !skip_space {
                    displayed.push_str(glyph);
                }
                skip_space = false;
            }
        }
    }
    displayed.into()
}

fn prose_spans(text: &markdown::Text, style: markdown::Style) -> Arc<[Span<'static, String>]> {
    let mut spans = text.spans(style);
    for i in 0..spans.len() {
        let span = &spans[i];
        if span.highlight.is_none()
            && span.link.as_deref() != Some(span.text.as_ref())
            && let Cow::Owned(cleaned) = prose(&span.text)
        {
            Arc::make_mut(&mut spans)[i].text = cleaned.into();
        }
        if spans[i].link.is_some() {
            Arc::make_mut(&mut spans)[i].underline = true;
        }
    }
    spans
}

pub(super) struct Discovery;

impl<'a> markdown::Viewer<'a, Message> for Discovery {
    fn on_link_click(url: String) -> Message {
        Message::DocumentLink(url)
    }

    fn paragraph(
        &self,
        settings: markdown::Settings,
        text: &markdown::Text,
    ) -> Element<'a, Message> {
        rich_text(prose_spans(text, settings.style))
            .size(settings.text_size)
            .on_link_click(Self::on_link_click)
            .into()
    }

    fn heading(
        &self,
        settings: markdown::Settings,
        level: &'a markdown::HeadingLevel,
        text: &'a markdown::Text,
        index: usize,
    ) -> Element<'a, Message> {
        use markdown::HeadingLevel::*;
        let size = match level {
            H1 => settings.h1_size,
            H2 => settings.h2_size,
            H3 => settings.h3_size,
            H4 => settings.h4_size,
            H5 => settings.h5_size,
            H6 => settings.h6_size,
        };
        container(
            rich_text(prose_spans(text, settings.style))
                .size(size)
                .on_link_click(Self::on_link_click),
        )
        .padding(padding::top(if index == 0 {
            0.0
        } else {
            settings.text_size.0 / 2.0
        }))
        .into()
    }

    fn code_block(
        &self,
        settings: markdown::Settings,
        _language: Option<&'a str>,
        code: &'a str,
        _lines: &'a [markdown::Text],
    ) -> Element<'a, Message> {
        let block = text(code)
            .size(settings.code_size)
            .font(settings.style.code_block_font)
            .wrapping(text::Wrapping::None);
        container(scrollable(container(block).padding(12)).direction(
            scrollable::Direction::Horizontal(scrollable::Scrollbar::new().scroller_width(5)),
        ))
        .width(Fill)
        .style(style::rail)
        .into()
    }

    fn image(
        &self,
        settings: markdown::Settings,
        _url: &'a String,
        _title: &'a str,
        alt: &markdown::Text,
    ) -> Element<'a, Message> {
        self.paragraph(settings, alt)
    }
}

#[derive(Debug, Clone)]
pub(super) struct Parsed {
    pub path: String,
    pub url: String,
    pub items: Vec<markdown::Item>,
}

impl From<Document> for Parsed {
    fn from(doc: Document) -> Self {
        Self {
            items: markdown::parse(&body(&doc.markdown)).collect(),
            path: doc.path,
            url: doc.url,
        }
    }
}

fn body(markdown: &str) -> Cow<'_, str> {
    let source = markdown.trim_start_matches('\u{feff}');
    let Some((first, rest)) = source.split_once('\n') else {
        return source.into();
    };
    if first.trim_end() == "---" {
        let mut start = 0;
        for line in rest.split_inclusive('\n') {
            if matches!(line.trim_end(), "---" | "...") {
                if serde_yaml_ng::from_str::<serde_yaml_ng::Mapping>(&rest[..start])
                    .is_ok_and(|fields| !fields.is_empty())
                {
                    return rest[start + line.len()..].into();
                }
                // Iced treats even non-YAML between these rules as hidden metadata.
                return format!("***\n{rest}").into();
            }
            start += line.len();
        }
    }
    source.into()
}

pub(super) type Result = std::result::Result<Option<Parsed>, String>;

#[derive(Default)]
pub(super) struct Documents {
    pub pending: Option<usize>,
    cache: VecDeque<(usize, Result)>,
}

impl Documents {
    pub fn get(&self, index: usize) -> Option<&Result> {
        self.cache
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, doc)| doc)
    }

    pub fn forget(&mut self, index: usize) {
        self.cache.retain(|(i, _)| *i != index);
    }

    pub fn finish(&mut self, index: usize, selected: Option<usize>, result: Result) {
        if self.pending != Some(index) {
            return;
        }
        self.pending = None;
        if selected == Some(index) {
            self.cache.push_front((index, result));
            self.cache.truncate(6);
        }
    }

    pub fn request(&mut self, catalog: &Arc<Catalog>, index: usize) -> Task<Message> {
        if self.pending.is_some() || self.get(index).is_some() {
            return Task::none();
        }
        self.pending = Some(index);
        let catalog = catalog.clone();
        Task::perform(
            async move {
                // Source I/O has its own single worker so it cannot occupy the install executor.
                let (send, receive) = oneshot::channel();
                thread::Builder::new()
                    .name("catalog-document".into())
                    .spawn(move || {
                        let result = catalog
                            .document(&catalog.entries[index])
                            .map(|doc| doc.map(Parsed::from))
                            .map_err(|error| error.to_string());
                        let _ = send.send(result);
                    })
                    .map_err(|e| e.to_string())?;
                receive.await.map_err(|e| e.to_string())?
            },
            move |result| Message::DocumentLoaded(index, result),
        )
    }
}

pub(super) fn web_link(link: &str, base: Option<&str>) -> Option<Url> {
    let url = Url::parse(link)
        .or_else(|_| Url::parse(base.unwrap_or(""))?.join(link))
        .ok()?;
    (matches!(url.scheme(), "https" | "http") && url.host().is_some()).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_removes_emoji_sequences_and_preserves_text_and_urls() {
        assert_eq!(
            prose("👩🏽‍💻 Build 🇵🇱 1️⃣ #42 · © 2026 → café क्‍ष https://example.com/🎯"),
            "Build #42 · © 2026 → café क्‍ष https://example.com/🎯"
        );
        assert_eq!(prose("♥︎ ♥️ text"), "♥︎ text");
        assert_eq!(prose("✍🏽 Draft ✍"), "Draft ✍");
    }

    #[test]
    fn markdown_discovery_keeps_code_and_link_targets_verbatim() {
        let items: Vec<_> = markdown::parse(
            "# 🎯 Guide\n\n[`🔧` and 🎯 docs](https://example.com/🎯)\n\n```\n🔧\n```",
        )
        .collect();
        let [
            markdown::Item::Heading(_, heading),
            markdown::Item::Paragraph(text),
            markdown::Item::CodeBlock { code, .. },
        ] = items.as_slice()
        else {
            panic!("expected heading, paragraph and code");
        };
        let style = style::document_text(false).style;
        assert_eq!(prose_spans(heading, style)[0].text, "Guide");
        let spans = prose_spans(text, style);
        assert_eq!(
            spans.iter().map(|s| s.text.as_ref()).collect::<String>(),
            "🔧 and docs"
        );
        assert!(
            spans
                .iter()
                .all(|s| s.link.as_deref() == Some("https://example.com/🎯"))
        );
        assert!(spans.iter().all(|span| span.underline));
        assert_eq!(code, "🔧\n");
    }

    #[test]
    fn only_a_closed_frontmatter_block_is_hidden() {
        assert_eq!(
            body("\u{feff}---\r\nname: Example\r\n---\r\n# Title"),
            "# Title"
        );
        assert_eq!(body("---\nA horizontal rule"), "---\nA horizontal rule");
        assert_eq!(body("# Heading\n---"), "# Heading\n---");
        let rules = "---\nA paragraph between rules.\n\n---\nMore text";
        assert!(matches!(
            markdown::parse(&body(rules)).collect::<Vec<_>>().as_slice(),
            [
                markdown::Item::Rule,
                markdown::Item::Paragraph(_),
                markdown::Item::Rule,
                markdown::Item::Paragraph(_)
            ]
        ));
    }

    #[test]
    fn document_links_resolve_only_to_web_urls() {
        let base = Some("https://github.com/org/repo/blob/abc/docs/guide.md");
        assert!(web_link("javascript:alert(1)", base).is_none());
        assert!(web_link("file:///tmp/test", base).is_none());
        assert_eq!(
            web_link("next.md", base).unwrap().as_str(),
            "https://github.com/org/repo/blob/abc/docs/next.md"
        );
        assert!(web_link("relative", None).is_none());
    }
}
