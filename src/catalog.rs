use std::{
    collections::HashMap,
    fmt,
    io::Read,
    path::Path,
    sync::LazyLock,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub sources: Vec<Source>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub repository: String,
    pub revision: String,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub id: String,
    pub source: String,
    pub kind: Kind,
    /// Original category from the source, also used in installed package metadata.
    pub category: String,
    pub discovery_category: Option<String>,
    pub discovery_topic: Option<String>,
    pub name: String,
    pub description: String,
    pub variants: Vec<Variant>,
}

impl Entry {
    /// Returns the browsing category, falling back to the source label for older indexes.
    pub fn discovery_category(&self) -> &str {
        discovery_label(self.discovery_category.as_deref()).unwrap_or(&self.category)
    }

    /// Returns the topic within this entry's assigned browsing category, if available.
    pub fn discovery_topic(&self) -> Option<&str> {
        discovery_label(self.discovery_category.as_deref())?;
        discovery_label(self.discovery_topic.as_deref())
    }
}

fn discovery_label(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|label| !label.is_empty())
}

#[derive(Debug, Deserialize)]
pub struct Variant {
    pub format: Format,
    pub path: String,
    pub files: Vec<Asset>,
    pub notice: Option<String>,
    pub repository: Option<String>,
    pub revision: Option<String>,
    pub upstream_path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Asset {
    pub path: String,
    pub sha256: String,
    pub executable: bool,
    pub relative_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Agent,
    Skill,
    Hook,
    Command,
    Mcp,
    Setting,
    Mod,
    Plugin,
    Loop,
    Sandbox,
    Template,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Agent => "Agent",
            Self::Skill => "Skill",
            Self::Hook => "Hook",
            Self::Command => "Command",
            Self::Mcp => "MCP server",
            Self::Setting => "Setting",
            Self::Mod => "Mod",
            Self::Plugin => "Plugin",
            Self::Loop => "Loop",
            Self::Sandbox => "Sandbox",
            Self::Template => "Template",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Codex,
    ClaudeCode,
    Portable,
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Codex => "Codex",
            Self::ClaudeCode => "Claude Code",
            Self::Portable => "Portable",
        })
    }
}

impl Catalog {
    pub fn bundled() -> Result<Self, serde_json::Error> {
        serde_json::from_str(include_str!("../catalog/index.json"))
    }

    pub fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|source| source.id == id)
    }

    pub fn search<'a>(
        &'a self,
        query: &str,
        kind: Option<Kind>,
        source: Option<&str>,
    ) -> impl Iterator<Item = &'a Entry> + use<'a> {
        SearchIndex::new(self)
            .search(query, kind, source)
            .into_iter()
            .map(|index| &self.entries[index])
    }

    /// Downloads only the verified document chosen from the entry's pinned assets.
    pub fn document(&self, entry: &Entry) -> Result<Option<Document>, LoadError> {
        let Some((variant, asset, format)) = document_asset(entry) else {
            return Ok(None);
        };
        let source = self.source(&entry.source).ok_or(LoadError::Manifest)?;
        let (repository, revision) =
            validated_origin(source, variant, std::slice::from_ref(asset))?;
        let base = format!("https://raw.githubusercontent.com/{repository}/{revision}");
        let request = raw_request(&base, asset).timeout(Duration::from_secs(8));
        let file = download(request, &AtomicU64::new(0), asset)?;
        let invalid = || LoadError::Document(asset.path.clone());
        let text = String::from_utf8(file.data).map_err(|_| invalid())?;
        let markdown = match format {
            DocumentFormat::Markdown => text,
            DocumentFormat::CodexAgent => {
                let mut definition = text.parse::<toml::Table>().map_err(|_| invalid())?;
                match definition.remove("developer_instructions") {
                    Some(toml::Value::String(body)) if !body.trim().is_empty() => body,
                    _ => return Err(invalid()),
                }
            }
        };
        Ok(Some(Document {
            path: asset.path.clone(),
            url: format!(
                "https://github.com/{repository}/blob/{revision}/{}",
                url_path(&asset.path)
            ),
            markdown,
        }))
    }
}

/// Normalized metadata for repeated searches of one catalog snapshot.
pub struct SearchIndex {
    rows: Vec<SearchRow>,
}

struct SearchRow {
    name: String,
    text: String,
    kind: Kind,
    source: String,
    category: String,
    discovery_category: String,
    discovery_topic: Option<String>,
}

impl SearchIndex {
    pub fn new(catalog: &Catalog) -> Self {
        let rows = catalog
            .entries
            .iter()
            .map(|entry| SearchRow {
                name: entry.name.to_lowercase(),
                text: format!(
                    "{} {} {} {} {} {} {} {}",
                    entry.name,
                    entry.description,
                    entry.category,
                    entry.discovery_category(),
                    entry.discovery_topic().unwrap_or_default(),
                    entry.kind,
                    entry.id,
                    catalog
                        .source(&entry.source)
                        .map_or("", |s| s.name.as_str()),
                )
                .to_lowercase(),
                kind: entry.kind,
                source: entry.source.clone(),
                category: entry.category.to_lowercase(),
                discovery_category: entry.discovery_category().to_lowercase(),
                discovery_topic: entry.discovery_topic().map(str::to_lowercase),
            })
            .collect();
        Self { rows }
    }

    /// Returns indices into the original catalog, with exact and name-only matches first.
    pub fn search(&self, query: &str, kind: Option<Kind>, source: Option<&str>) -> Vec<usize> {
        self.search_in_category(query, kind, source, None)
    }

    /// Filters by the original source category, ignoring case.
    pub fn search_in_category(
        &self,
        query: &str,
        kind: Option<Kind>,
        source: Option<&str>,
        category: Option<&str>,
    ) -> Vec<usize> {
        let category = category.map(str::to_lowercase);
        self.search_rows(query, kind, source, |row| {
            category.as_ref().is_none_or(|value| &row.category == value)
        })
    }

    /// Filters by browsing category and optionally its exact topic, ignoring case.
    pub fn search_in_discovery(
        &self,
        query: &str,
        kind: Option<Kind>,
        source: Option<&str>,
        discovery: Option<(&str, Option<&str>)>,
    ) -> Vec<usize> {
        let discovery = discovery
            .map(|(category, topic)| (category.to_lowercase(), topic.map(str::to_lowercase)));
        self.search_rows(query, kind, source, |row| {
            discovery.as_ref().is_none_or(|(category, topic)| {
                &row.discovery_category == category
                    && topic
                        .as_ref()
                        .is_none_or(|value| row.discovery_topic.as_ref() == Some(value))
            })
        })
    }

    fn search_rows(
        &self,
        query: &str,
        kind: Option<Kind>,
        source: Option<&str>,
        matches_category: impl Fn(&SearchRow) -> bool,
    ) -> Vec<usize> {
        let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
        let phrase = words.join(" ");
        let mut matches = [const { Vec::new() }; 3];
        for (index, row) in self.rows.iter().enumerate() {
            if kind.is_some_and(|kind| row.kind != kind)
                || source.is_some_and(|source| row.source != source)
                || !matches_category(row)
                || !words.iter().all(|word| row.text.contains(word))
            {
                continue;
            }
            let rank = if words.is_empty() || row.name == phrase {
                0
            } else if words.iter().all(|word| row.name.contains(word)) {
                1
            } else {
                2
            };
            matches[rank].push(index);
        }
        let [mut all, names, other] = matches;
        all.extend(names);
        all.extend(other);
        all
    }
}

#[derive(Debug)]
pub struct Document {
    pub path: String,
    pub url: String,
    pub markdown: String,
}

#[derive(Clone, Copy)]
enum DocumentFormat {
    Markdown,
    CodexAgent,
}

fn document_asset(entry: &Entry) -> Option<(&Variant, &Asset, DocumentFormat)> {
    let files = || {
        entry
            .variants
            .iter()
            .flat_map(|variant| variant.files.iter().map(move |asset| (variant, asset)))
    };
    let primary_markdown = files().find(|(variant, asset)| {
        let extension = Path::new(&asset.path)
            .extension()
            .and_then(|ext| ext.to_str());
        asset.path == variant.path
            && (extension.is_some_and(|ext| {
                ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
            }) || (extension.is_none()
                && entry.kind == Kind::Agent
                && variant.format == Format::ClaudeCode))
    });
    let package_document = || {
        files()
            .filter_map(|(variant, asset)| {
                let name = asset.path.rsplit('/').next()?;
                let rank = if name.eq_ignore_ascii_case("readme.md")
                    || name.eq_ignore_ascii_case("readme.markdown")
                {
                    0
                } else if entry.kind == Kind::Template
                    && (name.eq_ignore_ascii_case("claude.md")
                        || name.eq_ignore_ascii_case("agents.md"))
                {
                    1
                } else {
                    return None;
                };
                let depth = asset.path.bytes().filter(|byte| *byte == b'/').count();
                Some(((rank, depth), variant, asset))
            })
            .min_by_key(|(rank, _, _)| *rank)
            .map(|(_, variant, asset)| (variant, asset))
    };
    if let Some((variant, asset)) = primary_markdown.or_else(package_document) {
        return Some((variant, asset, DocumentFormat::Markdown));
    }
    if entry.kind == Kind::Agent {
        return files()
            .find(|(variant, asset)| {
                asset.path == variant.path
                    && variant.format == Format::Codex
                    && asset.path.ends_with(".toml")
            })
            .map(|(variant, asset)| (variant, asset, DocumentFormat::CodexAgent));
    }
    None
}

impl Source {
    pub fn entry_url(&self, variant: &Variant) -> String {
        let path = variant.upstream_path();
        let route = if path.is_empty()
            || variant.files.iter().any(|asset| {
                asset.path.starts_with(path) && asset.path.as_bytes().get(path.len()) == Some(&b'/')
            }) {
            "tree"
        } else if variant.upstream_path.is_some()
            || variant.files.iter().any(|asset| asset.path == path)
            || path
                .rsplit('/')
                .next()
                .is_some_and(|name| name.contains('.'))
        {
            "blob"
        } else {
            "tree"
        };
        format!(
            "https://github.com/{}/{}/{}/{}",
            self.repository,
            route,
            self.revision,
            url_path(path)
        )
    }
}

impl Variant {
    pub fn upstream_path(&self) -> &str {
        self.upstream_path.as_deref().unwrap_or(&self.path)
    }
}

const URL_PATH_ESCAPE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'\\')
    .add(b'{')
    .add(b'}');

fn url_path(path: &str) -> String {
    utf8_percent_encode(path, URL_PATH_ESCAPE).to_string()
}

pub(crate) struct LoadedFile {
    pub path: String,
    pub data: Vec<u8>,
    pub executable: bool,
    pub relative_path: Option<String>,
}

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("Invalid upstream repository, revision, or asset manifest.")]
    Manifest,
    #[error("Could not download {0} from its pinned upstream revision.")]
    Download(String),
    #[error("Could not read the pinned upstream archive for {0}.")]
    Archive(String),
    #[error("Upstream contents for {0} do not match the catalog snapshot.")]
    Digest(String),
    #[error("The upstream document {0} could not be read as Markdown.")]
    Document(String),
    #[error("This upstream bundle exceeds the preview size limit.")]
    TooLarge,
}

const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_BUNDLE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_COMPRESSED_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EXPANDED_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;

static RAW_AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .timeout_connect(Duration::from_secs(8))
        .redirects(0)
        .build()
});

fn validated_origin<'a>(
    source: &'a Source,
    variant: &'a Variant,
    assets: &[Asset],
) -> Result<(&'a str, &'a str), LoadError> {
    let (repository, revision) = match (&variant.repository, &variant.revision) {
        (Some(repository), Some(revision)) => (repository, revision),
        (None, None) => (&source.repository, &source.revision),
        _ => return Err(LoadError::Manifest),
    };
    let safe_segment = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    };
    if repository.split('/').count() != 2
        || !repository.split('/').all(safe_segment)
        || !hex_length(revision, 40)
        || assets.iter().any(|asset| {
            !hex_length(&asset.sha256, 64)
                || asset.path.split('/').any(|part| {
                    part.is_empty() || part == "." || part == ".." || part.contains(['\\', '\0'])
                })
        })
    {
        return Err(LoadError::Manifest);
    }
    Ok((repository, revision))
}

pub(crate) fn load(source: &Source, variant: &Variant) -> Result<Vec<LoadedFile>, LoadError> {
    if variant.files.is_empty() {
        return Ok(Vec::new());
    }
    let (repository, revision) = validated_origin(source, variant, &variant.files)?;
    if variant.files.len() > 24 {
        return load_archive(repository, revision, &variant.files);
    }
    let base = format!("https://raw.githubusercontent.com/{repository}/{revision}");
    let total = AtomicU64::new(0);
    thread::scope(|scope| {
        let chunk_size = variant.files.len().div_ceil(6);
        let workers: Vec<_> = variant
            .files
            .chunks(chunk_size)
            .map(|assets| {
                let (base, total) = (&base, &total);
                scope.spawn(move || {
                    assets
                        .iter()
                        .map(|asset| download(raw_request(base, asset), total, asset))
                        .collect::<Result<Vec<_>, _>>()
                })
            })
            .collect();
        let mut files = Vec::with_capacity(variant.files.len());
        for worker in workers {
            files.extend(worker.join().map_err(|_| LoadError::Manifest)??);
        }
        Ok(files)
    })
}

fn load_archive(
    repository: &str,
    revision: &str,
    assets: &[Asset],
) -> Result<Vec<LoadedFile>, LoadError> {
    let archive_error = || LoadError::Archive(repository.to_owned());
    let response = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(120))
        .timeout_connect(Duration::from_secs(8))
        .redirects(0)
        .build()
        .get(&format!(
            "https://codeload.github.com/{repository}/tar.gz/{revision}"
        ))
        .call()
        .map_err(|_| archive_error())?;
    let gzip =
        flate2::read::GzDecoder::new(response.into_reader().take(MAX_COMPRESSED_ARCHIVE_BYTES));
    let mut archive = tar::Archive::new(gzip.take(MAX_EXPANDED_ARCHIVE_BYTES));
    let mut wanted: HashMap<&str, usize> = assets
        .iter()
        .enumerate()
        .map(|(index, asset)| (asset.path.as_str(), index))
        .collect();
    if wanted.len() != assets.len() {
        return Err(LoadError::Manifest);
    }
    let mut loaded: Vec<Option<LoadedFile>> = (0..assets.len()).map(|_| None).collect();
    let total = AtomicU64::new(0);
    // Archive members remain in memory. Destination names come from the verified manifest.
    for member in archive.entries().map_err(|_| archive_error())? {
        let member = member.map_err(|_| archive_error())?;
        let name = member.path_bytes();
        let path = name.splitn(2, |byte| *byte == b'/').nth(1);
        let Some(index) = path
            .and_then(|path| std::str::from_utf8(path).ok())
            .and_then(|path| wanted.remove(path))
        else {
            continue;
        };
        if !member.header().entry_type().is_file() {
            return Err(archive_error());
        }
        loaded[index] = Some(read_asset(member, &total, &assets[index])?);
        if wanted.is_empty() {
            break;
        }
    }
    loaded
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or_else(archive_error)
}

fn raw_request(base: &str, asset: &Asset) -> ureq::Request {
    RAW_AGENT.get(&format!("{base}/{}", url_path(&asset.path)))
}

fn download(
    request: ureq::Request,
    total: &AtomicU64,
    asset: &Asset,
) -> Result<LoadedFile, LoadError> {
    let response = request
        .call()
        .map_err(|_| LoadError::Download(asset.path.clone()))?;
    read_asset(response.into_reader(), total, asset)
}

fn read_asset(
    reader: impl Read,
    total: &AtomicU64,
    asset: &Asset,
) -> Result<LoadedFile, LoadError> {
    let mut data = Vec::new();
    reader
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|_| LoadError::Download(asset.path.clone()))?;
    let len = data.len() as u64;
    if len > MAX_FILE_BYTES || total.fetch_add(len, Ordering::Relaxed) + len > MAX_BUNDLE_BYTES {
        return Err(LoadError::TooLarge);
    }
    if format!("{:x}", Sha256::digest(&data)) != asset.sha256 {
        return Err(LoadError::Digest(asset.path.clone()));
    }
    Ok(LoadedFile {
        path: asset.path.clone(),
        data,
        executable: asset.executable,
        relative_path: asset.relative_path.clone(),
    })
}

fn hex_length(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn bundled_index_can_be_loaded_by_the_app() {
        let catalog = Catalog::bundled().unwrap();
        assert!(!catalog.entries.is_empty());
        let sources: HashSet<_> = catalog.sources.iter().map(|source| &source.id).collect();
        assert_eq!(sources.len(), catalog.sources.len());
        for source in &catalog.sources {
            assert!(hex_length(&source.revision, 40), "{}", source.id);
            assert!(
                catalog
                    .entries
                    .iter()
                    .any(|entry| entry.source == source.id)
            );
        }
        let mut ids = HashSet::new();
        for entry in &catalog.entries {
            assert!(ids.insert(&entry.id), "{}", entry.id);
            assert!(sources.contains(&entry.source), "{}", entry.id);
            assert!(!entry.variants.is_empty(), "{}", entry.id);
            assert!(
                entry.discovery_topic().is_some(),
                "unclassified: {}",
                entry.id
            );
            for variant in &entry.variants {
                assert!(
                    variant.repository.is_some() == variant.revision.is_some(),
                    "{}",
                    entry.id
                );
                assert!(
                    variant
                        .files
                        .iter()
                        .all(|file| hex_length(&file.sha256, 64)),
                    "{}",
                    entry.id
                );
            }
        }
    }

    #[test]
    fn an_exact_name_ranks_above_matches_in_descriptions() {
        let entry = |name: &str, description: &str| Entry {
            id: name.into(),
            source: "source".into(),
            kind: Kind::Agent,
            category: "Engineering".into(),
            discovery_category: None,
            discovery_topic: None,
            name: name.into(),
            description: description.into(),
            variants: Vec::new(),
        };
        let catalog = Catalog {
            sources: Vec::new(),
            entries: vec![
                entry("API Handoff", "Built for a frontend developer"),
                entry("Frontend Developer", "Frontend engineering"),
            ],
        };
        let best = catalog
            .search("FRONTEND Developer", None, None)
            .next()
            .unwrap();
        assert_eq!(best.name, "Frontend Developer");
    }

    #[test]
    fn discovery_combines_exact_facets_with_ranked_text_search() {
        let entries = [
            ("Runner", "Quality", "Automation", Kind::Agent, "first"),
            ("Test helper", "Quality", "Automation", Kind::Agent, "first"),
            ("Test", "Quality", "Automation", Kind::Agent, "first"),
            ("Test", "Operations", "Automation", Kind::Agent, "first"),
            ("Test", "Quality", "Automation tools", Kind::Agent, "first"),
            ("Test", "Quality", "Automation", Kind::Skill, "first"),
            ("Test", "Quality", "Automation", Kind::Agent, "second"),
        ]
        .map(|(name, category, topic, kind, source)| Entry {
            id: name.into(),
            name: name.into(),
            description: "Test components".into(),
            kind,
            source: source.into(),
            category: "Upstream".into(),
            discovery_category: Some(category.into()),
            discovery_topic: Some(topic.into()),
            variants: Vec::new(),
        });
        let index = SearchIndex::new(&Catalog {
            entries: entries.into(),
            sources: Vec::new(),
        });
        let kind = Some(Kind::Agent);
        let source = Some("first");
        assert_eq!(
            index.search_in_discovery("test", kind, source, Some(("QUALITY", Some("automation")))),
            [2, 1, 0]
        );
        assert_eq!(
            index.search_in_discovery("", kind, source, Some(("Quality", None))),
            [0, 1, 2, 4]
        );
        assert_eq!(
            index.search("quality automation", kind, source),
            [0, 1, 2, 4]
        );
        assert_eq!(
            index.search_in_category("quality automation", kind, source, Some("UPSTREAM")),
            [0, 1, 2, 4]
        );
        assert!(
            index
                .search_in_category("", kind, source, Some("Quality"))
                .is_empty()
        );
    }

    #[test]
    fn legacy_entry_can_be_browsed_under_its_source_category() {
        let json = r#"{"id":"s:a","name":"A","kind":"agent","source":"s",
                       "category":"Legacy","description":"An agent","variants":[]}"#;
        let mut entry: Entry = serde_json::from_str(json).unwrap();
        assert_eq!(entry.discovery_category(), "Legacy");
        assert_eq!(entry.discovery_topic(), None);
        entry.discovery_category = Some(" ".into());
        entry.discovery_topic = Some("Orphan".into());
        assert_eq!(entry.discovery_category(), "Legacy");
        assert_eq!(entry.discovery_topic(), None);
        let index = SearchIndex::new(&Catalog {
            sources: Vec::new(),
            entries: vec![entry],
        });
        assert_eq!(
            index.search_in_discovery("", None, None, Some(("legacy", None))),
            [0]
        );
        assert!(
            index
                .search_in_discovery("", None, None, Some(("legacy", Some("Orphan"))))
                .is_empty()
        );
    }

    #[test]
    fn bundled_topics_find_components_from_upstream_collections() {
        let catalog = Catalog::bundled().unwrap();
        let index = SearchIndex::new(&catalog);
        for (name, kind, family, topic, upstream) in [
            (
                "git-flow-status",
                Kind::Setting,
                "Agent tools & workflows",
                "Terminal appearance",
                "statusline",
            ),
            (
                "run-tests-after-changes",
                Kind::Hook,
                "Testing & review",
                "Test automation",
                "post-tool",
            ),
        ] {
            let results = index.search_in_discovery(
                name,
                Some(kind),
                Some("claude-code-templates"),
                Some((family, Some(topic))),
            );
            let first = results
                .first()
                .unwrap_or_else(|| panic!("missing {name} in {family} / {topic}"));
            let entry = &catalog.entries[*first];
            assert_eq!(entry.name, name);
            assert_eq!(entry.category, upstream);
        }
    }

    #[test]
    fn document_selection_uses_the_primary_then_the_nearest_readme() {
        let asset = |path: &str| Asset {
            path: path.into(),
            sha256: "a".repeat(64),
            executable: false,
            relative_path: None,
        };
        let mut entry = Entry {
            id: "source:example".into(),
            source: "source".into(),
            kind: Kind::Skill,
            category: "Testing".into(),
            discovery_category: None,
            discovery_topic: None,
            name: "example".into(),
            description: "Test document discovery".into(),
            variants: vec![Variant {
                format: Format::Portable,
                path: "skill/SKILL.md".into(),
                files: vec![
                    asset("skill/references/README.md"),
                    asset("skill/README.md"),
                    asset("skill/SKILL.md"),
                ],
                notice: None,
                repository: None,
                revision: None,
                upstream_path: None,
            }],
        };
        let (_, selected, format) = document_asset(&entry).unwrap();
        assert_eq!(selected.path, "skill/SKILL.md");
        assert!(matches!(format, DocumentFormat::Markdown));

        entry.variants[0].files.pop();
        let (_, selected, _) = document_asset(&entry).unwrap();
        assert_eq!(selected.path, "skill/README.md");

        entry.kind = Kind::Agent;
        let variant = &mut entry.variants[0];
        variant.format = Format::Codex;
        variant.path = "agent/reviewer.toml".into();
        variant.files = vec![asset(&variant.path)];
        let (_, _, format) = document_asset(&entry).unwrap();
        assert!(matches!(format, DocumentFormat::CodexAgent));
    }
}
