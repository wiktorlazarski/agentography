mod global;
pub use global::{global_root, preview_global};

use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, File, Permissions, TryLockError},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata, OpenOptions},
};
use same_file::Handle;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::catalog::{self, Catalog, Entry, Format, LoadedFile, Source, Variant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Codex,
    ClaudeCode,
}

impl Target {
    pub const ALL: [Self; 2] = [Self::Codex, Self::ClaudeCode];

    fn format(self) -> Format {
        match self {
            Self::Codex => Format::Codex,
            Self::ClaudeCode => Format::ClaudeCode,
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.format().fmt(f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compatibility {
    Native,
    Converted,
    Manual,
    Unsupported,
}

impl fmt::Display for Compatibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Native => "Native format",
            Self::Converted => "Converted",
            Self::Manual => "Review required",
            Self::Unsupported => "Unavailable for this target",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Add,
    Modify,
    Unchanged,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Add => "Add",
            Self::Modify => "Modify",
            Self::Unchanged => "Unchanged",
        })
    }
}

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("{0}")]
    Message(String),
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("Invalid JSON at line {line}, column {column}.", line = .0.line(), column = .0.column())]
    Json(#[from] serde_json::Error),
}

impl InstallError {
    pub(crate) fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }
}

pub struct Plan {
    project: PathBuf,
    directory: Dir,
    global: Option<global::GlobalRoot>,
    target: Target,
    compatibility: Compatibility,
    notes: Vec<String>,
    files: Vec<Change>,
}

impl fmt::Debug for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Plan")
            .field("project", &self.project)
            .field("target", &self.target)
            .field("compatibility", &self.compatibility)
            .field("file_count", &self.files.len())
            .finish()
    }
}

impl Plan {
    pub fn project(&self) -> &Path {
        self.destination_root()
    }

    pub fn destination_root(&self) -> &Path {
        self.global
            .as_ref()
            .map_or(&self.project, |location| &location.root)
    }

    pub fn is_global(&self) -> bool {
        self.global.is_some()
    }

    fn anchored_path<'a>(&self, path: &'a Path) -> std::borrow::Cow<'a, Path> {
        match &self.global {
            Some(location) if !location.prefix.as_os_str().is_empty() => {
                location.prefix.join(path).into()
            }
            _ => path.into(),
        }
    }

    pub fn target(&self) -> Target {
        self.target
    }

    pub fn compatibility(&self) -> Compatibility {
        self.compatibility
    }

    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    pub fn files(&self) -> &[Change] {
        &self.files
    }

    pub fn is_installable(&self) -> bool {
        self.compatibility != Compatibility::Unsupported
            && self
                .files
                .iter()
                .any(|change| change.action != Action::Unchanged)
    }
}

#[derive(PartialEq, Eq)]
struct Snapshot {
    bytes: Vec<u8>,
    permissions: Permissions,
}

pub struct Change {
    path: PathBuf,
    before: Option<Snapshot>,
    after: Vec<u8>,
    requested_executable: bool,
    action: Action,
}

impl Change {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn before(&self) -> Option<&[u8]> {
        self.before.as_ref().map(|file| file.bytes.as_slice())
    }

    pub fn after(&self) -> &[u8] {
        &self.after
    }

    /// Reports any proposed Unix execute bit, or the source's executable flag elsewhere.
    pub fn executable(&self) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            self.requested_executable
                || self
                    .before
                    .as_ref()
                    .is_some_and(|file| file.permissions.mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        self.requested_executable
    }

    pub fn action(&self) -> Action {
        self.action
    }
}

pub(crate) struct Planner {
    plan: Plan,
    observed: BTreeMap<PathBuf, Option<Snapshot>>,
    before_bytes: usize,
}

impl Planner {
    pub(crate) fn project(&self) -> &Path {
        self.plan.project()
    }

    pub(crate) fn read(&mut self, path: impl AsRef<Path>) -> Result<Option<&[u8]>, InstallError> {
        let path = path.as_ref();
        if !self.observed.contains_key(path) {
            self.observed.insert(
                path.to_path_buf(),
                snapshot(&self.plan.directory, &self.plan.anchored_path(path))?,
            );
        }
        Ok(self.observed[path]
            .as_ref()
            .map(|file| file.bytes.as_slice()))
    }

    pub(crate) fn write(
        &mut self,
        path: impl AsRef<Path>,
        data: Vec<u8>,
        executable: bool,
    ) -> Result<(), InstallError> {
        let path = path.as_ref();
        let path = if let Some(location) = &self.plan.global {
            path.strip_prefix(location.project_prefix)
                .map_err(|_| InstallError::message("This file has no global destination."))?
        } else {
            path
        };
        if self
            .plan
            .files
            .iter()
            .any(|change| colliding_path(path, &change.path))
        {
            return Err(InstallError::message(format!(
                "Multiple component files use the destination {}.",
                path.display()
            )));
        }
        self.read(path)?;
        let before = self.observed.remove(path).flatten();
        self.before_bytes += before.as_ref().map_or(0, |file| file.bytes.len());
        if self.before_bytes > SNAPSHOT_LIMIT as usize {
            return Err(InstallError::message(
                "The existing files are too large to preview together.",
            ));
        }
        let action = match &before {
            None => Action::Add,
            Some(file)
                if file.bytes == data
                    && (!executable || satisfies_executable_request(&file.permissions)) =>
            {
                Action::Unchanged
            }
            Some(_) => Action::Modify,
        };
        self.plan.files.push(Change {
            path: path.to_path_buf(),
            before,
            after: data,
            requested_executable: executable,
            action,
        });
        Ok(())
    }

    pub(crate) fn notice(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.plan.notes.contains(&message) {
            self.plan.notes.push(message);
        }
    }

    pub(crate) fn optional(
        &mut self,
        render: impl FnOnce(&mut Self) -> Result<(), InstallError>,
    ) -> Result<bool, InstallError> {
        if self.plan.compatibility == Compatibility::Unsupported {
            return Ok(false);
        }
        let file_count = self.plan.files.len();
        let before_bytes = self.before_bytes;
        render(self)?;
        if self.plan.compatibility == Compatibility::Unsupported {
            self.plan.files.truncate(file_count);
            self.before_bytes = before_bytes;
            self.plan.compatibility = Compatibility::Manual;
            return Ok(false);
        }
        Ok(true)
    }

    pub(crate) fn converted(&mut self) {
        if self.plan.compatibility == Compatibility::Native {
            self.plan.compatibility = Compatibility::Converted;
        }
    }

    pub(crate) fn manual(&mut self, message: impl Into<String>) {
        if self.plan.compatibility != Compatibility::Unsupported {
            self.plan.compatibility = Compatibility::Manual;
        }
        self.notice(message);
    }

    pub(crate) fn unsupported(&mut self, message: impl Into<String>) {
        self.plan.compatibility = Compatibility::Unsupported;
        self.notice(message);
    }
}

pub fn preview(
    catalog: &Catalog,
    entry: &Entry,
    project: &Path,
    target: Target,
) -> Result<Plan, InstallError> {
    preview_with(catalog, entry, project, target, load_variant)
}

fn load_variant(source: &Source, variant: &Variant) -> Result<Vec<LoadedFile>, InstallError> {
    catalog::load(source, variant).map_err(|error| InstallError::message(error.to_string()))
}

fn preview_with(
    catalog: &Catalog,
    entry: &Entry,
    project: &Path,
    target: Target,
    load: impl FnOnce(&Source, &Variant) -> Result<Vec<LoadedFile>, InstallError>,
) -> Result<Plan, InstallError> {
    let project = fs::canonicalize(project)?;
    let directory = Dir::open_ambient_dir(&project, ambient_authority())?;
    build_preview(catalog, entry, target, project, directory, None, load)
}

fn build_preview(
    catalog: &Catalog,
    entry: &Entry,
    target: Target,
    project: PathBuf,
    directory: Dir,
    global: Option<global::GlobalRoot>,
    load: impl FnOnce(&Source, &Variant) -> Result<Vec<LoadedFile>, InstallError>,
) -> Result<Plan, InstallError> {
    let source = catalog
        .source(&entry.source)
        .ok_or_else(|| InstallError::message("Catalog source is missing."))?;
    let mut planner = Planner {
        plan: Plan {
            project,
            directory,
            global,
            target,
            compatibility: Compatibility::Native,
            notes: Vec::new(),
            files: Vec::new(),
        },
        observed: BTreeMap::new(),
        before_bytes: 0,
    };
    let variant = entry.variants.iter().min_by_key(|variant| {
        (
            variant.files.is_empty(),
            variant.format != target.format(),
            variant.format != Format::Portable,
        )
    });
    let Some(variant) = variant else {
        planner.unsupported("This entry has no installable artifact.");
        return Ok(planner.plan);
    };
    if planner.plan.is_global()
        && let Some(reason) = global::unsupported_reason(entry, source, variant)
    {
        planner.unsupported(reason);
        return Ok(planner.plan);
    }
    if variant.files.is_empty() {
        planner.unsupported(
            variant
                .notice
                .as_deref()
                .unwrap_or("The upstream entry has no project-local artifact."),
        );
        return Ok(planner.plan);
    }
    if let Some(notice) = &variant.notice {
        planner.notice(notice);
    }
    if let Some(reason) = crate::formats::unsupported_reason(entry.kind, target) {
        planner.unsupported(reason);
        return Ok(planner.plan);
    }
    if variant.format != target.format() && variant.format != Format::Portable {
        planner.converted();
    }
    let files = load(source, variant)?;
    crate::formats::render(&mut planner, entry, variant, &files, target)?;
    if planner.plan.compatibility == Compatibility::Unsupported {
        planner.plan.files.clear();
    }
    Ok(planner.plan)
}

fn lock_project(project: &Path) -> Result<File, InstallError> {
    let temp = Dir::open_ambient_dir(std::env::temp_dir(), ambient_authority())?;
    let key = Sha256::digest(project.as_os_str().as_encoded_bytes());
    // Older app versions must contend for the same project lock.
    let name = format!("engineering-agents-marketplace-{key:x}.lock");
    checked_path(&temp, Path::new(&name), false)?;
    let file = temp
        .open_with(
            name,
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true),
        )?
        .into_std();
    // Keep the lock file so a later process always locks the same inode.
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(InstallError::message(
            "An installation is already running in this project. Wait for it to finish, then preview again.",
        )),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

pub fn apply(plan: &Plan) -> Result<usize, InstallError> {
    if plan.compatibility == Compatibility::Unsupported {
        return Err(InstallError::message(
            "This preview has no supported installation.",
        ));
    }
    // Both targets can share an override, and a project can contain that same configuration folder.
    let destination = plan.destination_root();
    let lock_root = if plan.is_global()
        && [".codex", ".agents", ".claude"]
            .iter()
            .any(|prefix| destination.ends_with(prefix))
    {
        destination.parent().unwrap_or(destination)
    } else {
        destination
    };
    let _guard = lock_project(lock_root)?;
    let anchor_id = Handle::from_file(plan.directory.try_clone()?.into_std_file())?;
    let Some(location) = plan
        .global
        .as_ref()
        .filter(|location| !location.prefix.as_os_str().is_empty())
    else {
        return apply_files(plan, &plan.directory, || {
            check_directory_identity(destination, &anchor_id)
        });
    };
    check_directory_identity(&plan.project, &anchor_id)?;
    if plan.files.is_empty() {
        return Ok(0);
    }
    let mut created = Vec::new();
    let result = (|| {
        let root = global::open_destination(
            &plan.directory,
            &plan.project,
            &location.prefix,
            &mut created,
        )?;
        let root_id = Handle::from_file(root.try_clone()?.into_std_file())?;
        apply_files(plan, &root, || {
            check_directory_identity(&plan.project, &anchor_id)?;
            check_directory_identity(destination, &root_id)
        })
    })();
    if result.is_err() {
        global::remove_created_directories(created);
    }
    result
}

fn check_directory_identity(path: &Path, identity: &Handle) -> Result<(), InstallError> {
    if Handle::from_path(path).is_ok_and(|handle| &handle == identity)
        && fs::canonicalize(path).is_ok_and(|canonical| canonical == path)
    {
        Ok(())
    } else {
        Err(InstallError::message(
            "The destination folder moved. Preview the changes again.",
        ))
    }
}

fn apply_files(
    plan: &Plan,
    root: &Dir,
    mut check_root: impl FnMut() -> Result<(), InstallError>,
) -> Result<usize, InstallError> {
    check_root()?;
    for change in &plan.files {
        check_preimage(root, change)?;
    }
    if !plan.is_installable() {
        return Ok(0);
    }
    let staging = cap_tempfile::tempdir_in(root)?;
    #[cfg(unix)]
    {
        use cap_std::fs::{Permissions, PermissionsExt};
        staging.set_permissions(".", Permissions::from_mode(0o700))?;
    }
    let mut created_dirs = Vec::new();
    let mut published = Vec::new();
    let result = (|| {
        let mut staged = Vec::new();
        for (index, change) in plan
            .files
            .iter()
            .filter(|change| change.action != Action::Unchanged)
            .enumerate()
        {
            ensure_parents(root, &change.path, &mut created_dirs)?;
            let name = format!("{index}.new");
            let permissions = change.before.as_ref().map(|file| file.permissions.clone());
            let permissions = stage(
                &staging,
                &name,
                &change.after,
                permissions,
                change.requested_executable,
            )?;
            staged.push((change, name, permissions));
        }
        for (change, name, permissions) in staged {
            check_root()?;
            check_preimage(root, change)?;
            if change.action == Action::Add {
                staging.hard_link(&name, root, &change.path)?;
            } else {
                staging.rename(&name, root, &change.path)?;
            }
            published.push((change, name, permissions));
        }
        check_root()?;
        Ok(published.len())
    })();

    if let Err(error) = result {
        let mut failed = Vec::new();
        for (change, name, permissions) in published.into_iter().rev() {
            if restore(root, &staging, change, &name, permissions).is_err() {
                failed.push(change.path.display().to_string());
            }
        }
        for directory in created_dirs.iter().rev() {
            let _ = root.remove_dir(directory);
        }
        if !failed.is_empty() {
            return Err(InstallError::message(format!(
                "{error} Could not roll back {}. Review those files before retrying.",
                failed.join(", ")
            )));
        }
        return Err(error);
    }
    result
}

fn check_preimage(project: &Dir, change: &Change) -> Result<(), InstallError> {
    if snapshot(project, &change.path)? != change.before {
        return Err(InstallError::message(format!(
            "{} changed since the preview. Preview the changes again.",
            change.path.display()
        )));
    }
    Ok(())
}

fn restore(
    project: &Dir,
    staging: &Dir,
    change: &Change,
    name: &str,
    permissions: Permissions,
) -> Result<(), InstallError> {
    if snapshot(project, &change.path)?
        .is_none_or(|file| file.bytes != change.after || file.permissions != permissions)
    {
        return Err(InstallError::message("The written file has changed."));
    }
    match &change.before {
        None => project.remove_file(&change.path)?,
        Some(file) => {
            stage(
                staging,
                name,
                &file.bytes,
                Some(file.permissions.clone()),
                false,
            )?;
            staging.rename(name, project, &change.path)?;
        }
    }
    Ok(())
}

const SNAPSHOT_LIMIT: u64 = 64 * 1024 * 1024;

fn snapshot(project: &Dir, relative: &Path) -> Result<Option<Snapshot>, InstallError> {
    checked_path(project, relative, false)?;
    let file = match project.open(relative) {
        Ok(file) => file.into_std(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(InstallError::message(
            "The destination must be a regular file.",
        ));
    }
    let mut bytes = Vec::new();
    file.take(SNAPSHOT_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > SNAPSHOT_LIMIT {
        return Err(InstallError::message(format!(
            "{} is too large to preview.",
            relative.display()
        )));
    }
    Ok(Some(Snapshot {
        bytes,
        permissions: metadata.permissions(),
    }))
}

fn checked_path(project: &Dir, relative: &Path, is_directory: bool) -> Result<(), InstallError> {
    let invalid = || InstallError::message(format!("Unsafe project path {}.", relative.display()));
    if relative.as_os_str().is_empty() {
        return Err(invalid());
    }
    let mut parts = relative.components().peekable();
    let mut path = PathBuf::new();
    let mut missing = false;
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return Err(invalid());
        };
        let name_text = name.to_str().ok_or_else(invalid)?;
        if !safe_file_name(name_text) {
            return Err(invalid());
        }
        path.push(name);
        if missing {
            continue;
        }
        let directory = parts.peek().is_some() || is_directory;
        match project.symlink_metadata(&path) {
            Ok(metadata)
                if is_redirect(&metadata)
                    || (directory && !metadata.is_dir())
                    || (!directory && !metadata.is_file()) =>
            {
                return Err(invalid());
            }
            Ok(_) => {
                // A case-insensitive lookup can resolve an existing file under a different name.
                let parent = path
                    .parent()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let mut exact = false;
                for entry in project.read_dir(parent)? {
                    if entry?.file_name() == name {
                        exact = true;
                        break;
                    }
                }
                if !exact {
                    return Err(invalid());
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => missing = true,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn safe_file_name(name: &str) -> bool {
    if name.ends_with(['.', ' '])
        || name.eq_ignore_ascii_case(".git")
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*'))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}

fn colliding_path(left: &Path, right: &Path) -> bool {
    let mut left = left.components();
    let mut right = right.components();
    loop {
        match (left.next(), right.next()) {
            (Some(a), Some(b)) if a == b => {}
            (Some(a), Some(b)) => return a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
            _ => return true,
        }
    }
}

fn is_redirect(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_std::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

fn ensure_parents(
    project: &Dir,
    relative: &Path,
    created: &mut Vec<PathBuf>,
) -> Result<(), InstallError> {
    let mut directories: Vec<_> = relative
        .ancestors()
        .skip(1)
        .filter(|path| !path.as_os_str().is_empty())
        .collect();
    directories.reverse();
    for directory in directories {
        checked_path(project, directory, true)?;
        match project.create_dir(directory) {
            Ok(()) => created.push(directory.to_path_buf()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                checked_path(project, directory, true)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn stage(
    staging: &Dir,
    name: &str,
    bytes: &[u8],
    permissions: Option<Permissions>,
    executable: bool,
) -> io::Result<Permissions> {
    let mut file = staging
        .open_with(name, OpenOptions::new().create_new(true).write(true))?
        .into_std();
    file.write_all(bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = permissions.unwrap_or(file.metadata()?.permissions()).mode();
        let mode = if executable {
            mode | 0o100 | ((mode & 0o444) >> 2)
        } else {
            mode
        };
        file.set_permissions(Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    {
        let _ = executable;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
    }
    file.sync_all()?;
    Ok(file.metadata()?.permissions())
}

fn satisfies_executable_request(permissions: &Permissions) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.mode() & 0o100 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = permissions;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Asset, Kind};

    fn planner_at(path: &Path) -> Planner {
        Planner {
            plan: Plan {
                project: path.canonicalize().unwrap(),
                directory: Dir::open_ambient_dir(path, ambient_authority()).unwrap(),
                global: None,
                target: Target::Codex,
                compatibility: Compatibility::Native,
                notes: Vec::new(),
                files: Vec::new(),
            },
            observed: BTreeMap::new(),
            before_bytes: 0,
        }
    }

    #[cfg(unix)]
    #[test]
    fn preview_reports_execute_bits_preserved_by_apply() {
        use std::os::unix::fs::PermissionsExt;

        let project = tempfile::tempdir().unwrap();
        let mut planner = planner_at(project.path());
        let cases = [
            ("owner.txt", 0o700, true),
            ("group.txt", 0o654, true),
            ("other.txt", 0o641, true),
            ("plain.txt", 0o644, false),
        ];
        for (name, mode, executable) in cases {
            let path = project.path().join(name);
            fs::write(&path, b"old").unwrap();
            fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
            planner.write(name, b"new".to_vec(), false).unwrap();
            let change = planner.plan.files().last().unwrap();
            assert_eq!(change.action(), Action::Modify);
            assert_eq!(change.executable(), executable, "{name}");
        }
        assert_eq!(apply(&planner.plan).unwrap(), cases.len());
        for (name, mode, _) in cases {
            let path = project.path().join(name);
            assert_eq!(fs::read(&path).unwrap(), b"new");
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, mode);
        }
    }

    #[test]
    fn new_and_repeated_installs_preview_the_requested_execute_flag() {
        let project = tempfile::tempdir().unwrap();
        for (action, writes) in [(Action::Add, 2), (Action::Unchanged, 0)] {
            let mut planner = planner_at(project.path());
            for (name, requested) in [("plain.txt", false), ("executable.txt", true)] {
                planner.write(name, b"new".to_vec(), requested).unwrap();
                let change = planner.plan.files().last().unwrap();
                assert_eq!(change.action(), action);
                assert_eq!(change.executable(), requested);
            }
            assert_eq!(apply(&planner.plan).unwrap(), writes);
        }
    }

    #[test]
    fn a_stale_preview_does_not_write_any_of_its_files() {
        let project = tempfile::tempdir().unwrap();
        let existing = project.path().join("existing.toml");
        fs::write(&existing, b"old").unwrap();
        let mut planner = planner_at(project.path());
        assert_eq!(
            planner.read("existing.toml").unwrap(),
            Some(b"old".as_slice())
        );
        fs::write(&existing, b"external edit").unwrap();
        planner
            .write(".codex/agents/new.toml", b"new".to_vec(), false)
            .unwrap();
        planner
            .write("existing.toml", b"merged".to_vec(), false)
            .unwrap();
        assert_eq!(planner.plan.files()[1].before(), Some(b"old".as_slice()));
        assert!(
            apply(&planner.plan)
                .unwrap_err()
                .to_string()
                .contains("changed since the preview")
        );
        assert!(!project.path().join(".codex").exists());
        assert_eq!(fs::read(existing).unwrap(), b"external edit");
    }

    #[test]
    fn planned_paths_are_relative_and_cannot_collide() {
        let project = tempfile::tempdir().unwrap();
        let mut planner = planner_at(project.path());
        assert!(planner.write("../outside", Vec::new(), false).is_err());
        assert!(planner.write(".codex/a:b", Vec::new(), false).is_err());
        planner
            .write(".agents/skills/Sample/SKILL.md", Vec::new(), false)
            .unwrap();
        assert!(
            planner
                .write(".agents/skills/sample/script.py", Vec::new(), false)
                .is_err()
        );
        assert!(
            planner
                .write(".agents/skills/Sample", Vec::new(), false)
                .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn project_symlinks_are_rejected_after_preview() {
        let project = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let mut planner = planner_at(project.path());
        planner
            .write(".codex/agents/new.toml", b"new".to_vec(), false)
            .unwrap();
        std::os::unix::fs::symlink(outside.path(), project.path().join(".codex")).unwrap();
        assert!(apply(&planner.plan).is_err());
        assert!(
            planner_at(project.path())
                .read(".codex/config.toml")
                .is_err()
        );
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_project_allows_only_one_active_install() {
        let project = tempfile::tempdir().unwrap();
        let mut planner = planner_at(project.path());
        planner
            .write(".codex/config.toml", b"new".to_vec(), false)
            .unwrap();
        let lock = lock_project(planner.plan.project()).unwrap();
        assert!(
            apply(&planner.plan)
                .unwrap_err()
                .to_string()
                .contains("already running")
        );
        assert!(!project.path().join(".codex").exists());
        drop(lock);
        assert_eq!(apply(&planner.plan).unwrap(), 1);
    }

    #[test]
    fn known_unsupported_packages_can_be_previewed_offline() {
        let catalog = Catalog::bundled().unwrap();
        let project = tempfile::tempdir().unwrap();
        let package = |kind| {
            catalog
                .entries
                .iter()
                .find(|entry| entry.kind == kind)
                .unwrap()
        };
        for (kind, target, reason) in [
            (Kind::Sandbox, Target::Codex, "sandbox launcher"),
            (Kind::Sandbox, Target::ClaudeCode, "sandbox launcher"),
            (Kind::Mod, Target::Codex, "TypeScript function hooks"),
        ] {
            let plan = preview_with(&catalog, package(kind), project.path(), target, |_, _| {
                panic!("unexpected download for {kind} on {target}")
            })
            .unwrap();
            assert_eq!(plan.compatibility(), Compatibility::Unsupported);
            assert!(plan.notes().iter().any(|note| note.contains(reason)));
            assert!(plan.files().is_empty());
            assert!(!plan.is_installable());
        }
        let offline = preview_with(
            &catalog,
            package(Kind::Mod),
            project.path(),
            Target::ClaudeCode,
            |_, _| Err(InstallError::message("offline")),
        )
        .unwrap_err();
        assert_eq!(offline.to_string(), "offline");
        assert_eq!(project.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn prefers_a_native_agent_and_converts_a_codex_only_agent_for_claude() {
        let catalog = Catalog {
            sources: vec![Source {
                id: "source".into(),
                name: "Source".into(),
                repository: "owner/repo".into(),
                revision: "a".repeat(40),
            }],
            entries: Vec::new(),
        };
        let variant = |format, path: &str| Variant {
            format,
            path: path.into(),
            files: vec![Asset {
                path: path.into(),
                sha256: "a".repeat(64),
                executable: false,
                relative_path: None,
            }],
            notice: None,
            repository: None,
            revision: None,
            upstream_path: None,
        };
        let mut entry = Entry {
            id: "source:reviewer".into(),
            source: "source".into(),
            kind: Kind::Agent,
            category: "Testing".into(),
            discovery_category: None,
            discovery_topic: None,
            name: "reviewer".into(),
            description: "Review changes".into(),
            variants: vec![
                variant(Format::Codex, ".codex/agents/reviewer.toml"),
                variant(Format::ClaudeCode, ".claude/agents/reviewer.md"),
            ],
        };
        let claude =
            b"---\nname: reviewer\ndescription: Review changes\n---\nNative Claude directions.\n";
        let codex = br#"name = 'reviewer'
description = 'Review changes'
developer_instructions = 'Review every requirement.'
model_reasoning_effort = 'high'
"#;
        let load = |_: &Source, variant: &Variant| {
            let bytes: &[u8] = if variant.format == Format::Codex {
                codex
            } else {
                claude
            };
            Ok(vec![LoadedFile {
                path: variant.path.clone(),
                data: bytes.into(),
                executable: false,
                relative_path: None,
            }])
        };
        let project = tempfile::tempdir().unwrap();
        let native =
            preview_with(&catalog, &entry, project.path(), Target::ClaudeCode, load).unwrap();
        assert_eq!(native.compatibility(), Compatibility::Native);
        assert_eq!(native.files()[0].after(), claude);

        entry.variants.pop();
        let plan =
            preview_with(&catalog, &entry, project.path(), Target::ClaudeCode, load).unwrap();
        assert_eq!(plan.compatibility(), Compatibility::Manual);
        assert!(
            plan.notes()
                .iter()
                .any(|note| note.contains("model_reasoning_effort"))
        );
        let change = &plan.files()[0];
        assert_eq!(change.path(), Path::new(".claude/agents/reviewer.md"));
        let text = std::str::from_utf8(change.after()).unwrap();
        assert_eq!(
            text.split_once("\n---\n").unwrap().1,
            "Review every requirement."
        );
        assert_eq!(apply(&plan).unwrap(), 1);
        assert_eq!(
            fs::read(project.path().join(change.path())).unwrap(),
            change.after()
        );
    }
}
