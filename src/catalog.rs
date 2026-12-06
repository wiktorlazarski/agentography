use std::{
    collections::HashMap,
    fmt,
    io::Read,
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
    pub category: String,
    pub name: String,
    pub description: String,
    pub variants: Vec<Variant>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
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
        let tokens: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut matches: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| {
                if kind.is_some_and(|kind| entry.kind != kind)
                    || source.is_some_and(|source| entry.source != source)
                {
                    return false;
                }
                if tokens.is_empty() {
                    return true;
                }
                let haystack = format!(
                    "{} {} {} {} {} {}",
                    entry.name,
                    entry.description,
                    entry.category,
                    entry.kind,
                    entry.id,
                    self.source(&entry.source).map_or("", |s| s.name.as_str()),
                )
                .to_lowercase();
                tokens.iter().all(|token| haystack.contains(token))
            })
            .collect();
        if !tokens.is_empty() {
            let phrase = tokens.join(" ");
            matches.sort_by_cached_key(|entry| {
                let name = entry.name.to_lowercase();
                if name == phrase {
                    0
                } else if tokens.iter().all(|token| name.contains(token)) {
                    1
                } else {
                    2
                }
            });
        }
        matches.into_iter()
    }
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
pub(crate) enum LoadError {
    #[error("Invalid upstream repository, revision, or asset manifest.")]
    Manifest,
    #[error("Could not download {0} from its pinned upstream revision.")]
    Download(String),
    #[error("Could not read the pinned upstream archive for {0}.")]
    Archive(String),
    #[error("Upstream contents for {0} do not match the catalog snapshot.")]
    Digest(String),
    #[error("This upstream bundle exceeds the preview size limit.")]
    TooLarge,
}

const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_BUNDLE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_COMPRESSED_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EXPANDED_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;

pub(crate) fn load(source: &Source, variant: &Variant) -> Result<Vec<LoadedFile>, LoadError> {
    if variant.files.is_empty() {
        return Ok(Vec::new());
    }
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
        || variant.files.iter().any(|asset| {
            !hex_length(&asset.sha256, 64)
                || asset.path.split('/').any(|part| {
                    part.is_empty() || part == "." || part == ".." || part.contains(['\\', '\0'])
                })
        })
    {
        return Err(LoadError::Manifest);
    }

    if variant.files.len() > 24 {
        return load_archive(repository, revision, &variant.files);
    }
    let base = format!("https://raw.githubusercontent.com/{repository}/{revision}");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .timeout_connect(Duration::from_secs(8))
        .redirects(0)
        .build();
    let total = AtomicU64::new(0);
    thread::scope(|scope| {
        let chunk_size = variant.files.len().div_ceil(6);
        let workers: Vec<_> = variant
            .files
            .chunks(chunk_size)
            .map(|assets| {
                let agent = agent.clone();
                let (base, total) = (&base, &total);
                scope.spawn(move || {
                    assets
                        .iter()
                        .map(|asset| download(&agent, base, total, asset))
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

fn download(
    agent: &ureq::Agent,
    base: &str,
    total: &AtomicU64,
    asset: &Asset,
) -> Result<LoadedFile, LoadError> {
    let response = agent
        .get(&format!("{base}/{}", url_path(&asset.path)))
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
}
