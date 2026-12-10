mod source;

use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use iced::{Task, futures::channel::mpsc};

const BUILD: Option<&str> = option_env!("AGENTOGRAPHY_BUILD_REVISION");
pub(crate) const WORKER: &str = "--install-app-update";
pub(crate) const VERSION: &str = "--app-update-revision";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Building,
    WaitingForExit,
    Installed,
    Failed,
    Superseded,
}

impl Status {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Building => "Building an app update. You can keep working.",
            Self::WaitingForExit => {
                "Update ready. It will install automatically when you close agentography."
            }
            Self::Installed => {
                "App updated. The new version will open next time you launch agentography."
            }
            Self::Superseded => "The installed app changed while the update was building.",
            Self::Failed => "The app update failed. agentography will try again next launch.",
        }
    }
}

pub(crate) fn revision() -> Option<&'static str> {
    BUILD.filter(|revision| source::valid_revision(revision))
}

pub(crate) fn startup(config: Option<&Path>) -> Task<Status> {
    let (Some(installed), Some(config), Ok(exe)) = (revision(), config, env::current_exe()) else {
        return Task::none();
    };
    if install_directory(&exe).is_none() || !has_receipt(&exe, installed) {
        return Task::none();
    }
    let config = config.to_owned();
    let (events, receiver) = mpsc::unbounded();
    std::thread::spawn(move || match source::available(installed) {
        Ok(Some(_)) => {
            if let Err(error) = monitor(&exe, &config, &events) {
                eprintln!("App update failed: {error}");
                let _ = events.unbounded_send(Status::Failed);
            }
        }
        Ok(None) => {}
        Err(error) => eprintln!("{error}"),
    });
    Task::stream(receiver)
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn monitor(exe: &Path, config: &Path, events: &mpsc::UnboundedSender<Status>) -> Result<()> {
    fs::create_dir_all(config)?;
    // Windows locks a running executable. Run the updater from the per-user settings
    // folder so the installer can replace the app after the window closes.
    #[cfg(windows)]
    let worker = {
        use cap_std::{ambient_authority, fs::Dir};
        use sha2::{Digest, Sha256};
        fn digest(path: &Path) -> io::Result<[u8; 32]> {
            let mut digest = Sha256::new();
            io::copy(&mut fs::File::open(path)?, &mut digest)?;
            Ok(digest.finalize().into())
        }
        let cached = config.join("app-update-worker.exe");
        let expected = digest(exe)?;
        if digest(&cached).ok() != Some(expected) {
            let directory = Dir::open_ambient_dir(config, ambient_authority())?;
            let mut copy = cap_tempfile::TempFile::new(&directory)?;
            io::copy(&mut fs::File::open(exe)?, &mut copy)?;
            if let Err(error) = copy.replace("app-update-worker.exe")
                && digest(&cached).ok() != Some(expected)
            {
                return Err(error.into());
            }
        }
        cached
    };
    #[cfg(not(windows))]
    let worker = exe;
    let mut command = Command::new(worker);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .current_dir(config)
        .arg(WORKER)
        .arg(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    // The Windows worker waits for this pipe to close before publishing.
    let _until_exit = child.stdin.take();
    if let Some(output) = child.stdout.take() {
        for line in io::BufReader::new(output).lines() {
            let status = match line?.as_str() {
                "building" => Status::Building,
                "waiting" => Status::WaitingForExit,
                "installed" => Status::Installed,
                "superseded" => Status::Superseded,
                _ => continue,
            };
            let _ = events.unbounded_send(status);
        }
    }
    if !child.wait()?.success() {
        return Err("The update worker did not finish successfully.".into());
    }
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
const APP_ID: &str = "io.github.wiktorlazarski.engineering-agents-marketplace";

fn install_directory(exe: &Path) -> Option<&Path> {
    if !exe.is_absolute()
        || exe.file_name()? != format!("agentography{}", env::consts::EXE_SUFFIX).as_str()
    {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let macos = exe.parent()?;
        let contents = macos.parent()?;
        let bundle = contents.parent()?;
        if macos.file_name()? == "MacOS"
            && contents.file_name()? == "Contents"
            && bundle.file_name()? == "agentography.app"
            && contents.join("Info.plist").is_file()
        {
            return bundle.parent();
        }
    }
    #[cfg(any(windows, target_os = "linux"))]
    {
        let folder = exe.parent()?;
        let name = if cfg!(windows) {
            "agentography"
        } else {
            APP_ID
        };
        if folder.file_name()? == name
            && fs::read_to_string(folder.join(".app-id")).ok()?.trim() == APP_ID
        {
            return folder.parent();
        }
    }
    None
}

fn report(event: &str) {
    // A user can close the window while the independent worker is compiling.
    let _ = writeln!(io::stdout().lock(), "{event}");
}

fn has_receipt(exe: &Path, expected: &str) -> bool {
    let Some(folder) = exe.parent() else {
        return false;
    };
    #[cfg(target_os = "macos")]
    let receipt = folder
        .with_file_name("Resources")
        .join(".app-update-revision");
    #[cfg(not(target_os = "macos"))]
    let receipt = folder.join(".app-update-revision");
    fs::symlink_metadata(&receipt).is_ok_and(|meta| meta.is_file() && meta.len() == 40)
        && fs::read(receipt).is_ok_and(|value| value == expected.as_bytes())
}

fn built_revision(exe: &Path, expected: &str) -> Result<()> {
    use std::time::{Duration, Instant};
    let mut child = Command::new(exe)
        .arg(VERSION)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("The built app did not respond to its version check.".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let output = child.wait_with_output()?;
    if !output.status.success() || output.stdout.trim_ascii() != expected.as_bytes() {
        return Err("The built app did not report the expected revision.".into());
    }
    Ok(())
}

pub(crate) fn worker(exe: PathBuf, config: &Path) -> Result<()> {
    let installed = revision().ok_or("Unknown build revision.")?;
    let directory = install_directory(&exe).ok_or("Unrecognized desktop installation.")?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config.join("app-update.lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Ok(()),
        Err(fs::TryLockError::Error(error)) => return Err(error.into()),
    }
    if !has_receipt(&exe, installed) {
        return Ok(());
    }
    // Recheck under the worker's lock: the branch or the installation may have
    // moved since the window started its check.
    let Some(next) = source::available(installed)? else {
        return Ok(());
    };
    report("building");
    let mut temp = tempfile::Builder::new();
    temp.prefix("agentography-update-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        temp.permissions(fs::Permissions::from_mode(0o700));
    }
    let work = temp.tempdir()?;
    let binary = source::prepare(&next, work.path())?;
    built_revision(&binary, &next)?;
    #[cfg(windows)]
    {
        report("waiting");
        io::copy(&mut io::stdin().lock(), &mut io::sink())?;
    }
    if !has_receipt(&exe, installed) {
        report("superseded");
        return Ok(());
    }
    let source = work.path().join("source");
    let mut installer = installer_command(directory, &source)?;
    let result = installer
        .current_dir(&source)
        .env("EAM_INSTALL_BINARY", binary)
        .env("EAM_INSTALL_EXPECTED_REVISION", installed)
        .env("EAM_INSTALL_NEXT_REVISION", &next)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    if result.code() == Some(75) {
        report("superseded");
        return Ok(());
    }
    if !result.success() {
        return Err(format!("The installer exited with {result}.").into());
    }
    report("installed");
    Ok(())
}

#[cfg(unix)]
fn installer_command(directory: &Path, source: &Path) -> Result<Command> {
    let mut installer = Command::new("/bin/bash");
    #[cfg(target_os = "macos")]
    installer.env("EAM_INSTALL_APPLICATIONS_DIR", directory);
    #[cfg(target_os = "linux")]
    installer.env("XDG_DATA_HOME", directory);
    installer.arg(source.join("install.sh"));
    Ok(installer)
}

#[cfg(windows)]
fn installer_command(directory: &Path, source: &Path) -> Result<Command> {
    use std::os::windows::process::CommandExt;
    let mut installer = Command::new("powershell.exe");
    installer.creation_flags(0x0800_0000);
    installer.env_remove("EAM_INSTALL_ROOT");
    if directory
        .join("agentography")
        .join(".custom-install-root")
        .is_file()
    {
        if !directory
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(std::ffi::OsStr::new("Programs")))
        {
            return Err("The installation has moved outside its configured directory.".into());
        }
        installer.env(
            "EAM_INSTALL_ROOT",
            directory.parent().ok_or("Invalid install root.")?,
        );
    } else {
        let local = env::var_os("LOCALAPPDATA").ok_or("Missing Local AppData directory.")?;
        if !same_file::is_same_file(PathBuf::from(local).join("Programs"), directory)? {
            return Err("The installation has moved outside its configured directory.".into());
        }
    }
    // Other open windows also hold the executable. Paths travel as environment
    // values so Windows PowerShell never interprets an installation path as code.
    let wait_and_install = r"
        $ErrorActionPreference = 'Stop'
        $target = $env:AGENTOGRAPHY_INSTALLED_EXE -replace '^\\\\\?\\UNC\\', '\\' -replace '^\\\\\?\\', ''
        do {
            $apps = @(Get-Process -Name agentography -ErrorAction SilentlyContinue |
                Where-Object { $_.Path -eq $target })
            foreach ($app in $apps) { $app.WaitForExit() }
        } while ($apps.Count)
        & $env:AGENTOGRAPHY_INSTALL_SCRIPT
        exit $LASTEXITCODE
    ";
    installer
        .env(
            "AGENTOGRAPHY_INSTALLED_EXE",
            directory.join("agentography").join("agentography.exe"),
        )
        .env("AGENTOGRAPHY_INSTALL_SCRIPT", source.join("install.ps1"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "RemoteSigned",
            "-Command",
            wait_and_install,
        ]);
    Ok(installer)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_packaged_desktop_binary_can_trigger_updates() {
        let temp = tempfile::tempdir().unwrap();
        let name = format!("agentography{}", env::consts::EXE_SUFFIX);
        assert!(install_directory(&temp.path().join(&name)).is_none());
        #[cfg(target_os = "macos")]
        let folder = temp.path().join("agentography.app/Contents/MacOS");
        #[cfg(target_os = "linux")]
        let folder = temp.path().join(APP_ID);
        #[cfg(windows)]
        let folder = temp.path().join("agentography");
        fs::create_dir_all(&folder).unwrap();
        let exe = folder.join(name);
        assert!(install_directory(&exe).is_none());
        #[cfg(target_os = "macos")]
        fs::write(folder.parent().unwrap().join("Info.plist"), "<plist/>").unwrap();
        #[cfg(any(target_os = "linux", windows))]
        fs::write(folder.join(".app-id"), APP_ID).unwrap();
        assert_eq!(install_directory(&exe), Some(temp.path()));
        #[cfg(target_os = "macos")]
        let receipt = folder
            .with_file_name("Resources")
            .join(".app-update-revision");
        #[cfg(not(target_os = "macos"))]
        let receipt = folder.join(".app-update-revision");
        fs::create_dir_all(receipt.parent().unwrap()).unwrap();
        let sha = "a".repeat(40);
        assert!(!has_receipt(&exe, &sha));
        fs::write(&receipt, &sha).unwrap();
        assert!(has_receipt(&exe, &sha));
        assert!(!has_receipt(&exe, &"b".repeat(40)));
        fs::write(&receipt, format!("{sha}\n")).unwrap();
        assert!(!has_receipt(&exe, &sha));
    }
}
