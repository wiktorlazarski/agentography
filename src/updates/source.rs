use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use serde::Deserialize;

const REPOSITORY: &str = "https://github.com/wiktorlazarski/agentography.git";
const COMPARE: &str = "https://api.github.com/repos/wiktorlazarski/agentography/compare";

pub(super) fn valid_revision(revision: &str) -> bool {
    revision.len() == 40
        && revision
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn available(installed: &str) -> Result<Option<String>, String> {
    if !valid_revision(installed) {
        return Ok(None);
    }

    // main is the base so the same response pins its SHA and proves ancestry.
    // GitHub omits the (potentially large) changed-file list after the first page.
    let response = ureq::AgentBuilder::new()
        .user_agent("agentography-update")
        .timeout(Duration::from_secs(8))
        .redirects(0)
        .build()
        .get(&format!("{COMPARE}/main...{installed}?per_page=1&page=2"))
        .set("Accept", "application/vnd.github+json")
        .call();
    match response {
        Ok(response) if response.status() == 200 => {
            available_from(response.into_reader().take(128 * 1024), installed)
        }
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Ok(response) => Err(format!("GitHub returned status {}.", response.status())),
        Err(error) => Err(format!("Could not check for an update: {error}")),
    }
}

fn available_from(reader: impl Read, installed: &str) -> Result<Option<String>, String> {
    #[derive(Deserialize)]
    struct Commit {
        sha: String,
    }
    #[derive(Deserialize)]
    struct Comparison {
        status: String,
        base_commit: Commit,
        merge_base_commit: Commit,
    }

    let comparison: Comparison = serde_json::from_reader(reader)
        .map_err(|error| format!("Could not read the GitHub comparison: {error}"))?;
    let tip = comparison.base_commit.sha;
    Ok((comparison.status == "behind"
        && comparison.merge_base_commit.sha == installed
        && installed != tip
        && valid_revision(&tip))
    .then_some(tip))
}

pub(super) fn prepare(revision: &str, work: &Path) -> Result<PathBuf, String> {
    if !valid_revision(revision) {
        return Err("Invalid Agentography update revision.".into());
    }
    let source = work.join("source");
    fs::create_dir(&source)
        .map_err(|error| format!("Could not create the update checkout: {error}"))?;
    checkout(&source, REPOSITORY, revision)?;

    let mut cargo = tool("cargo", &source)?;
    cargo
        .env_remove("RUSTUP_TOOLCHAIN")
        .env_remove("CARGO_BUILD_TARGET")
        .env("AGENTOGRAPHY_BUILD_REVISION", revision)
        .args([
            "install",
            "--locked",
            "--path",
            ".",
            "--bin",
            "agentography",
            "--no-track",
            "--target-dir",
        ])
        .arg(source.join("target"))
        .arg("--root")
        .arg(work);
    run(cargo, "build the update with Cargo")?;
    let binary = work
        .join("bin")
        .join(format!("agentography{}", env::consts::EXE_SUFFIX));
    if !binary.is_file() {
        return Err("Cargo did not produce the Agentography executable.".into());
    }
    Ok(binary)
}

fn checkout(source: &Path, repository: &str, revision: &str) -> Result<(), String> {
    let steps: &[(&[&str], &str)] = &[
        (
            &["init", "--quiet", "--template="],
            "initialize the update checkout",
        ),
        (
            &["remote", "add", "origin", repository],
            "set the update repository",
        ),
        (
            &["fetch", "--depth=1", "--no-tags", "origin", revision],
            "download the update",
        ),
        (
            &["checkout", "--quiet", "--detach", revision],
            "check out the pinned update",
        ),
    ];
    for (args, action) in steps {
        let mut git = tool("git", source)?;
        git.args(*args);
        run(git, action)?;
    }
    let head = tool("git", source)?
        .args(["rev-parse", "--verify", "HEAD"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("Could not verify the update checkout: {error}"))?;
    if !head.status.success() || head.stdout.trim_ascii() != revision.as_bytes() {
        return Err("The update checkout does not match the selected revision.".into());
    }
    Ok(())
}

fn tool(name: &str, directory: &Path) -> Result<Command, String> {
    // Finder and Start menu launches may not inherit the shell's rustup PATH.
    let cargo_bin = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".cargo")))
        .map(|home| home.join("bin"));
    let cargo = cargo_bin
        .as_ref()
        .map(|bin| bin.join(format!("cargo{}", env::consts::EXE_SUFFIX)));
    let program = cargo
        .as_deref()
        .filter(|path| name == "cargo" && path.is_file())
        .unwrap_or_else(|| Path::new(name));
    let mut command = Command::new(program);
    command.current_dir(directory).stdin(Stdio::null());
    let path = env::var_os("PATH").unwrap_or_default();
    let paths = cargo_bin.into_iter().chain(env::split_paths(&path));
    command.env(
        "PATH",
        env::join_paths(paths).map_err(|error| error.to_string())?,
    );
    // A Git hook can launch the app with another checkout's GIT_DIR and index.
    for (key, _) in env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command.env("GIT_TERMINAL_PROMPT", "0");
    // The update checkout uses the official URL and no inherited hooks or URL rewrites.
    if name == "git" {
        command.env("GIT_CONFIG_NOSYSTEM", "1").env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    Ok(command)
}

fn run(mut command: Command, action: &str) -> Result<(), String> {
    let status = command
        .stdout(Stdio::null())
        .status()
        .map_err(|error| format!("Could not {action}: {error}"))?;
    if !status.success() {
        return Err(format!("Could not {action} ({status})."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_only_a_pinned_descendant_of_the_installed_commit() {
        let installed = "1".repeat(40);
        let latest = "2".repeat(40);
        let other = "3".repeat(40);
        for (status, tip, common, expected) in [
            (
                "behind",
                latest.as_str(),
                installed.as_str(),
                Some(latest.clone()),
            ),
            ("identical", &installed, &installed, None),
            ("ahead", &latest, &latest, None),
            ("diverged", &latest, &other, None),
            ("behind", &latest, &other, None),
            ("behind", "main", &installed, None),
        ] {
            let body = serde_json::json!({
                "status": status, "base_commit": {"sha": tip}, "merge_base_commit": {"sha": common}
            });
            assert_eq!(
                available_from(body.to_string().as_bytes(), &installed).unwrap(),
                expected
            );
        }
        assert!(available_from(&b"{}"[..], &installed).is_err());
        assert_eq!(available("main").unwrap(), None);
    }

    #[test]
    fn fetches_the_selected_commit_when_the_branch_advances() {
        let tmp = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let output = tool("git", tmp.path())
                .unwrap()
                .args([
                    "-c",
                    "user.name=Updater Test",
                    "-c",
                    "user.email=test@example.com",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "--quiet", "--template="]);
        fs::write(tmp.path().join("version"), "selected").unwrap();
        git(&["add", "version"]);
        git(&["commit", "--quiet", "-m", "selected"]);
        let selected = git(&["rev-parse", "HEAD"]);
        fs::write(tmp.path().join("version"), "newer").unwrap();
        git(&["commit", "--quiet", "-am", "newer"]);
        let work = tempfile::tempdir().unwrap();
        checkout(work.path(), tmp.path().to_str().unwrap(), &selected).unwrap();
        assert_eq!(
            fs::read_to_string(work.path().join("version")).unwrap(),
            "selected"
        );
        assert!(prepare("--help", work.path()).is_err());
        assert!(!work.path().join("source").exists());
    }
}
