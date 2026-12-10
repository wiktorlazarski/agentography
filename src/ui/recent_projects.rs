use std::{
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use cap_tempfile::TempFile;

const FILE: &str = "recent-projects.json";
const LIMIT: usize = 8;
// Enough for eight maximum-length Windows paths in Serde's native UTF-16 representation.
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

pub(super) fn load(directory: &Path) -> Vec<PathBuf> {
    Dir::open_ambient_dir(directory, ambient_authority())
        .and_then(|directory| read(&directory))
        .unwrap_or_default()
}

fn read(directory: &Dir) -> io::Result<Vec<PathBuf>> {
    let file = match directory.open(FILE) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Ok(Vec::new());
    }

    let paths = serde_json::from_slice::<Vec<OsString>>(&bytes).unwrap_or_default();
    let mut projects = Vec::new();
    for path in paths.into_iter().map(PathBuf::from) {
        if path.is_absolute() && !projects.contains(&path) {
            projects.push(path);
            if projects.len() == LIMIT {
                break;
            }
        }
    }
    Ok(projects)
}

pub(super) fn remember(projects: &mut Vec<PathBuf>, path: &Path) {
    if path.is_absolute() {
        projects.retain(|project| project != path);
        projects.insert(0, path.to_owned());
        projects.truncate(LIMIT);
    }
}

pub(super) fn save(directory: &Path, path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected an absolute project path",
        ));
    }
    update(directory, |projects| remember(projects, path))
}

pub(super) fn remove(directory: &Path, path: &Path) -> io::Result<()> {
    update(directory, |projects| {
        projects.retain(|project| project != path)
    })
}

fn update(directory: &Path, edit: impl FnOnce(&mut Vec<PathBuf>)) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    // Keep the lock on a separate inode so replacing the history preserves mutual exclusion.
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("recent-projects.lock"))?;
    lock.lock()?;
    let directory = Dir::open_ambient_dir(directory, ambient_authority())?;
    let mut projects = read(&directory)?;
    edit(&mut projects);
    let paths: Vec<_> = projects.iter().map(|project| project.as_os_str()).collect();
    let mut file = TempFile::new(&directory)?;
    #[cfg(unix)]
    {
        use cap_std::fs::{Permissions, PermissionsExt};
        file.as_file()
            .set_permissions(Permissions::from_mode(0o600))?;
    }
    file.write_all(&serde_json::to_vec(&paths)?)?;
    file.replace(FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Barrier, thread};

    #[test]
    fn keeps_eight_recent_absolute_paths_and_promotes_an_existing_choice() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings");
        let paths: Vec<_> = (0..10).map(|i| temp.path().join(i.to_string())).collect();
        for path in &paths {
            save(&settings, path).unwrap();
        }
        save(&settings, &paths[3]).unwrap();
        assert_eq!(
            load(&settings),
            [3, 9, 8, 7, 6, 5, 4, 2].map(|i| paths[i].clone())
        );
        assert!(!paths[3].exists());
        assert!(save(&settings, Path::new("relative")).is_err());
    }

    #[test]
    fn missing_or_corrupt_history_recovers_with_the_next_confirmed_root() {
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("settings");
        let root = temp.path().ancestors().last().unwrap();
        assert!(load(&settings).is_empty());
        assert!(!settings.exists());
        fs::create_dir(&settings).unwrap();
        fs::write(settings.join(FILE), b"{").unwrap();
        assert!(load(&settings).is_empty());
        save(&settings, root).unwrap();
        assert_eq!(load(&settings), [root]);
    }

    #[test]
    fn removing_one_folder_keeps_another_instances_newer_history() {
        let prefs = tempfile::tempdir().unwrap();
        let removed = prefs.path().join("removed");
        let newest = prefs.path().join("newest");
        save(prefs.path(), &removed).unwrap();
        save(prefs.path(), &newest).unwrap();
        remove(prefs.path(), &removed).unwrap();
        assert_eq!(load(prefs.path()), [newest]);
    }

    #[test]
    fn concurrent_confirmations_are_merged() {
        let settings = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (0..LIMIT)
            .map(|i| settings.path().join(i.to_string()))
            .collect();
        let barrier = Barrier::new(paths.len());
        thread::scope(|scope| {
            for path in &paths {
                scope.spawn(|| {
                    barrier.wait();
                    save(settings.path(), path).unwrap();
                });
            }
        });
        let mut recent = load(settings.path());
        recent.sort();
        assert_eq!(recent, paths);
    }

    #[cfg(unix)]
    #[test]
    fn round_trips_non_utf8_folder_names() {
        use std::os::unix::ffi::OsStrExt;
        let temp = tempfile::tempdir().unwrap();
        let path = temp
            .path()
            .join(std::ffi::OsStr::from_bytes(b"project-\xff"));
        save(temp.path(), &path).unwrap();
        assert_eq!(load(temp.path()), [path]);
    }
}
