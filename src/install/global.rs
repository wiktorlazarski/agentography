use super::*;
use crate::catalog::Kind;
use std::ffi::OsString;

const REVIEWED_VARIANTS: &str = include_str!("global_entries.txt");

pub fn global_root(target: Target, kind: Kind) -> Result<PathBuf, InstallError> {
    resolve_root(target, kind, std::env::home_dir(), |key| {
        std::env::var_os(key)
    })
}

fn project_prefix(target: Target, kind: Kind) -> &'static str {
    match (target, kind) {
        (Target::ClaudeCode, _) => ".claude",
        (Target::Codex, Kind::Skill | Kind::Command) => ".agents",
        (Target::Codex, _) => ".codex",
    }
}

fn resolve_root(
    target: Target,
    kind: Kind,
    home: Option<PathBuf>,
    environment: impl Fn(&str) -> Option<OsString>,
) -> Result<PathBuf, InstallError> {
    let prefix = project_prefix(target, kind);
    let override_key = match prefix {
        ".codex" => Some("CODEX_HOME"),
        ".claude" => Some("CLAUDE_CONFIG_DIR"),
        _ => None,
    };
    let root = override_key
        .and_then(environment)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|path| path.join(prefix)))
        .ok_or_else(|| InstallError::message("Could not locate the user configuration folder."))?;
    if !root.is_absolute()
        || root.parent().is_none()
        || root
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(InstallError::message(
            "The user configuration folder must be an absolute directory path without parent traversal.",
        ));
    }
    Ok(root)
}

pub fn preview_global(
    catalog: &Catalog,
    entry: &Entry,
    target: Target,
) -> Result<Plan, InstallError> {
    let root = global_root(target, entry.kind)?;
    preview_at(catalog, entry, target, &root, load_variant)
}

pub(super) struct GlobalRoot {
    pub root: PathBuf,
    pub prefix: PathBuf,
    pub project_prefix: &'static str,
}

pub(super) struct CreatedDirectory {
    parent: Dir,
    name: OsString,
    identity: Handle,
}

pub(super) fn open_destination(
    anchor: &Dir,
    anchor_path: &Path,
    prefix: &Path,
    created: &mut Vec<CreatedDirectory>,
) -> Result<Dir, InstallError> {
    let mut parent = anchor.try_clone()?;
    let mut absolute = anchor_path.to_owned();
    for component in prefix.components() {
        let name = Path::new(component.as_os_str());
        checked_path(&parent, name, true)?;
        let (directory, added) = match parent.open_dir(name) {
            Ok(directory) => (directory, false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let added = match parent.create_dir(name) {
                    Ok(()) => true,
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => false,
                    Err(error) => return Err(error.into()),
                };
                (parent.open_dir(name)?, added)
            }
            Err(error) => return Err(error.into()),
        };
        let identity = Handle::from_file(directory.try_clone()?.into_std_file())?;
        absolute.push(name);
        check_directory_identity(&absolute, &identity)?;
        if added {
            created.push(CreatedDirectory {
                parent,
                name: component.as_os_str().to_owned(),
                identity,
            });
        }
        parent = directory;
    }
    Ok(parent)
}

pub(super) fn remove_created_directories(created: Vec<CreatedDirectory>) {
    for directory in created.into_iter().rev() {
        let current = directory
            .parent
            .open_dir(&directory.name)
            .and_then(|dir| Handle::from_file(dir.into_std_file()));
        if current.is_ok_and(|handle| handle == directory.identity) {
            let _ = directory.parent.remove_dir(directory.name);
        }
    }
}

fn preview_at(
    catalog: &Catalog,
    entry: &Entry,
    target: Target,
    root: &Path,
    load: impl FnOnce(&Source, &Variant) -> Result<Vec<LoadedFile>, InstallError>,
) -> Result<Plan, InstallError> {
    // Keep an open handle to the nearest existing directory. Preview never creates the user root.
    let mut existing = None;
    for ancestor in root.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) => {
                let metadata = Metadata::from_just_metadata(metadata);
                if !metadata.is_dir() || is_redirect(&metadata) {
                    return Err(InstallError::message(format!(
                        "The global destination must use real directories: {}.",
                        ancestor.display()
                    )));
                }
                existing.get_or_insert(ancestor);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    let existing =
        existing.ok_or_else(|| InstallError::message("Could not open the global destination."))?;
    let prefix = root
        .strip_prefix(existing)
        .expect("ancestor of root")
        .to_owned();
    let anchor = fs::canonicalize(existing)?;
    let directory = Dir::open_ambient_dir(&anchor, ambient_authority())?;
    if !prefix.as_os_str().is_empty() {
        checked_path(&directory, &prefix, true)?;
    }
    let location = GlobalRoot {
        root: if prefix.as_os_str().is_empty() {
            anchor.clone()
        } else {
            anchor.join(&prefix)
        },
        prefix,
        project_prefix: project_prefix(target, entry.kind),
    };
    build_preview(
        catalog,
        entry,
        target,
        anchor,
        directory,
        Some(location),
        load,
    )
}

pub(super) fn unsupported_reason(
    entry: &Entry,
    source: &Source,
    variant: &Variant,
) -> Option<&'static str> {
    if !matches!(entry.kind, Kind::Agent | Kind::Skill | Kind::Command) {
        return Some(
            "Global supports reviewed agents, skills, and commands. This component type has no global installation.",
        );
    }
    let reviewed = fingerprint(entry, source, variant).is_some_and(|digest| {
        REVIEWED_VARIANTS
            .lines()
            .any(|line| line.split_once(' ') == Some((&digest, &entry.id)))
    });
    (!reviewed).then_some("This component version has not been reviewed for global installation. Choose Project to review its project support.")
}

fn fingerprint(entry: &Entry, source: &Source, variant: &Variant) -> Option<String> {
    let kind = match entry.kind {
        Kind::Agent => "agent",
        Kind::Skill => "skill",
        Kind::Command => "command",
        _ => return None,
    };
    if variant.files.is_empty() || variant.files.iter().any(|file| file.executable) {
        return None;
    }
    let format = match variant.format {
        Format::Codex => "codex",
        Format::ClaudeCode => "claude_code",
        Format::Portable => "portable",
    };
    let files: Vec<_> = variant
        .files
        .iter()
        .map(|file| {
            (
                &file.path,
                &file.relative_path,
                file.executable,
                &file.sha256,
            )
        })
        .collect();
    let manifest = (
        &entry.id,
        &entry.source,
        kind,
        &entry.description,
        variant.repository.as_ref().unwrap_or(&source.repository),
        format,
        &variant.path,
        variant.upstream_path(),
        &variant.notice,
        files,
    );
    // The pinned download verifies every file hash. Unrelated upstream commits can keep the review.
    Some(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&manifest).ok()?)
    ))
}

#[cfg(test)]
mod tests;
