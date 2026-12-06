use std::{
    env, fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use cap_tempfile::TempFile;
use serde::{Deserialize, Serialize};

const FILE: &str = "appearance.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub(super) const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub(super) fn load(directory: &Path) -> Self {
        fs::File::open(directory.join(FILE))
            .ok()
            .and_then(|file| serde_json::from_reader(file).ok())
            .unwrap_or_default()
    }

    pub(super) fn save(self, directory: &Path) -> io::Result<()> {
        fs::create_dir_all(directory)?;
        let directory = Dir::open_ambient_dir(directory, ambient_authority())?;
        let mut file = TempFile::new(&directory)?;
        serde_json::to_writer(&mut file, &self)?;
        file.write_all(b"\n")?;
        file.replace(FILE)
    }
}

impl fmt::Display for Appearance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        })
    }
}

pub(super) fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = env::home_dir()?.join("Library/Application Support");
    #[cfg(windows)]
    let base = PathBuf::from(env::var_os("APPDATA")?);
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".config")))?;
    // Keep saved appearance and recent projects available across the app rename.
    base.is_absolute()
        .then(|| base.join("engineering-agents-marketplace"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_appearance_survives_restart_and_invalid_preferences_fall_back_to_system() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("settings");
        assert_eq!(Appearance::load(&directory), Appearance::System);
        for appearance in [Appearance::Dark, Appearance::Light, Appearance::System] {
            appearance.save(&directory).unwrap();
            assert_eq!(Appearance::load(&directory), appearance);
        }
        fs::write(directory.join(FILE), b"invalid").unwrap();
        assert_eq!(Appearance::load(&directory), Appearance::System);
    }
}
