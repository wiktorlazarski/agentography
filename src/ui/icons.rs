use engineering_agents_marketplace::catalog::Kind;
use iced::{
    Color, Theme,
    widget::{Svg, svg},
};

macro_rules! outline {
    ($path:literal) => {
        concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" d=""#, $path, r#""/></svg>"#).as_bytes()
    };
}

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Catalog,
    Kind(Kind),
    Search,
    Shortcuts,
    Folder,
    AddFolder,
    Close,
    Review,
    Source,
    Document,
    Next,
    Previous,
}

impl Icon {
    pub fn draw(self, size: u32, color: fn(&Theme) -> Color) -> Svg<'static> {
        let bytes = match self {
            Self::Catalog => outline!("M3 3h7v7H3z m11 0h7v7h-7z M3 14h7v7H3z m11 0h7v7h-7z"),
            Self::Kind(Kind::Agent) => outline!(
                "M12 3v3m-6 2h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2Zm2 5h1m6 0h1m-6 4h4"
            ),
            Self::Kind(Kind::Skill) => {
                outline!("m3 8 9-5 9 5-9 5-9-5Zm4 3v5c3 3 7 3 10 0v-5m4-3v7")
            }
            Self::Kind(Kind::Hook) => outline!("M6 4v9a6 6 0 0 0 12 0V8m-4 4 4-4 3 5"),
            Self::Kind(Kind::Command) => outline!("M3 5h18v14H3z m4 4 3 3-3 3m6 0h4"),
            Self::Kind(Kind::Mcp) => {
                outline!("M3 4h6v5H3z m12 0h6v5h-6z M9 16h6v5H9z M6 9v3h12V9m-6 3v4")
            }
            Self::Kind(Kind::Plugin) => {
                outline!("M8 3v5m8-5v5M5 8h14v2a7 7 0 0 1-14 0V8Zm7 9v4")
            }
            Self::Kind(Kind::Setting) => {
                outline!("M3 7h6m4 0h8M3 17h10m4 0h4M9 4v6m4-3H9m4 7v6m4-3h-4")
            }
            Self::Kind(Kind::Mod) => {
                outline!("M3 4h8v8H3z m10 2h8v7h-8z M15 5h5m-2.5-2.5v5M4 17h5")
            }
            Self::Kind(Kind::Sandbox) => {
                outline!("m12 3 9 5v8l-9 5-9-5V8l9-5Zm-9 5 9 5 9-5m-9 5v8")
            }
            Self::Kind(Kind::Loop) => {
                outline!("m17 3 4 4-4 4m4-4H8a5 5 0 0 0-5 5m4 9-4-4 4-4m-4 4h13a5 5 0 0 0 5-5")
            }
            Self::Kind(Kind::Template) | Self::Document => {
                outline!("M6 3h8l4 4v14H6z m8 0v5h4M9 12h6m-6 4h4")
            }
            Self::Search => outline!("M16.5 10.5a6 6 0 1 1-12 0 6 6 0 0 1 12 0ZM15 15l5 5"),
            Self::Shortcuts => outline!("M3 6h18v12H3z m3 4h1m3 0h1m3 0h1m3 0h0m-11 4h1m2 0h6"),
            Self::Folder => outline!("M3 6h6l2 3h10v10H3z"),
            Self::AddFolder => outline!("M3 6h6l2 3h10v10H3z M9 14h6m-3-3v6"),
            Self::Close => outline!("m6 6 12 12M18 6 6 18"),
            Self::Review => outline!("M4 12h15m-5-5 5 5-5 5"),
            Self::Source => outline!("M14 4h6v6m0-6-9 9m-1-8H5v14h14v-5"),
            Self::Next => outline!("m9 6 6 6-6 6"),
            Self::Previous => outline!("m15 6-6 6 6 6"),
        };
        svg(svg::Handle::from_memory(bytes))
            .width(size)
            .height(size)
            .style(move |theme, _| svg::Style {
                color: Some(color(theme)),
            })
    }
}
