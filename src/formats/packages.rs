use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::catalog::{Entry, Format, Kind, LoadedFile, Variant};
use crate::install::{InstallError, Planner, Target};

use super::{asset_relative, config, markdown, prompts, render_agent};

const CODEX_MARKETPLACE: &str = ".agents/plugins/marketplace.json";
const CLAUDE_PLUGIN_MANIFEST: &str = ".claude-plugin/plugin.json";

pub(super) fn render(
    planner: &mut Planner,
    entry: &Entry,
    variant: &Variant,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    match entry.kind {
        Kind::Plugin | Kind::Mod => plugin(planner, entry, variant, files, target),
        Kind::Template => template(planner, variant, files, target),
        Kind::Sandbox => {
            planner.unsupported("This upstream sandbox launcher requires provider access and separate runtime setup. It has no project-local install through the marketplace.");
            Ok(())
        }
        _ => Ok(()),
    }
}

fn plugin(
    planner: &mut Planner,
    entry: &Entry,
    variant: &Variant,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    if entry.kind == Kind::Mod && target == Target::Codex {
        planner.unsupported("Codex does not load Claude Code TypeScript function hooks. The mod needs a Codex-specific implementation.");
        return Ok(());
    }
    let Some(primary) = files.iter().find(|file| file.path == variant.path) else {
        planner.unsupported("The upstream bundle does not provide a complete plugin manifest.");
        return Ok(());
    };
    let root = plugin_root(Path::new(&variant.path))?;
    let claude_manifest = if target == Target::ClaudeCode {
        files
            .iter()
            .find(|file| Path::new(&file.path) == root.join(CLAUDE_PLUGIN_MANIFEST))
    } else {
        None
    };
    let activation_manifest = claude_manifest.unwrap_or(primary);
    let manifest = config::source_json(activation_manifest)?;
    let Some(name) = manifest
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| plugin_name(name))
    else {
        planner.unsupported("The source plugin manifest lacks a portable plugin name.");
        return Ok(());
    };
    let native = claude_manifest.is_some()
        || matches!(
            (variant.format, target),
            (Format::ClaudeCode | Format::Portable, Target::ClaudeCode)
                | (Format::Codex | Format::Portable, Target::Codex)
        );
    if !native {
        return extract_skills(planner, variant, files, target, root);
    }

    if entry.kind == Kind::Mod {
        let config_path = root.join("hooks/hooks.json");
        let modules = files
            .iter()
            .find(|file| Path::new(&file.path) == config_path)
            .map(config::source_json)
            .transpose()?
            .and_then(|object| object.get("modules").and_then(Value::as_array).cloned())
            .unwrap_or_default();
        if modules.is_empty()
            || modules.iter().any(|module| {
                let Some(name) = module.as_str() else {
                    return true;
                };
                !files.iter().any(|file| {
                    Path::new(&file.path) == root.join("hooks").join(name.trim_start_matches("./"))
                })
            })
        {
            planner.unsupported(
                "The mod is missing a function-hook module referenced by its manifest.",
            );
            return Ok(());
        }
        planner.notice("Claude Code function-hook mods require a compatible Claude Code version and a trusted project.");
    }

    if let Some(fields) = manifest.get("userConfig").and_then(Value::as_object)
        && !fields.is_empty()
    {
        planner.manual(format!(
            "Set the plugin options in the target tool before using them: {}.",
            fields
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let destination = match target {
        Target::ClaudeCode => Path::new(".claude/skills").join(name),
        Target::Codex => Path::new("plugins").join(name),
    };
    for file in files
        .iter()
        .filter(|file| file.path != activation_manifest.path)
    {
        planner.write(
            destination.join(asset_relative(file, root)?),
            file.data.clone(),
            file.executable,
        )?;
    }
    planner.write(
        destination.join(asset_relative(activation_manifest, root)?),
        activation_manifest.data.clone(),
        activation_manifest.executable,
    )?;
    match target {
        Target::ClaudeCode => {
            if claude_manifest.is_none() {
                let metadata = to_claude_manifest(planner, manifest);
                let mut bytes = serde_json::to_vec_pretty(&metadata)?;
                bytes.push(b'\n');
                planner.write(destination.join(CLAUDE_PLUGIN_MANIFEST), bytes, false)?;
            }
            planner.notice(format!("Use a Claude Code version that supports project plugin discovery. To load the plugin for one session, select its directory with `claude --plugin-dir {}`.", destination.display()));
            Ok(())
        }
        Target::Codex => register_codex(planner, name, &entry.category),
    }
}

fn to_claude_manifest(planner: &mut Planner, mut manifest: config::Object) -> config::Object {
    let mut skipped = Vec::new();
    manifest.retain(|key, _| {
        if [
            "name",
            "description",
            "version",
            "author",
            "homepage",
            "repository",
            "license",
            "keywords",
        ]
        .contains(&key.as_str())
        {
            true
        } else {
            skipped.push(key.clone());
            false
        }
    });
    planner.converted();
    planner.notice("Generated .claude-plugin/plugin.json so Claude Code can discover the standard plugin components.");
    if !skipped.is_empty() {
        planner.manual(format!(
            "Review the plugin settings omitted by the generated Claude Code manifest: {}.",
            skipped.join(", ")
        ));
    }
    manifest
}

fn plugin_root(manifest: &Path) -> Result<&Path, InstallError> {
    let parent = manifest
        .parent()
        .ok_or_else(|| InstallError::message("The plugin manifest has no upstream directory."))?;
    if parent
        .file_name()
        .and_then(|part| part.to_str())
        .is_some_and(|part| matches!(part, ".claude-plugin" | ".codex-plugin"))
    {
        parent
            .parent()
            .ok_or_else(|| InstallError::message("The plugin manifest has no bundle root."))
    } else {
        Ok(parent)
    }
}

fn plugin_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
}

fn register_codex(planner: &mut Planner, name: &str, category: &str) -> Result<(), InstallError> {
    let source_path = format!("./plugins/{name}");
    let mut config = config::project_json(planner, CODEX_MARKETPLACE)?;
    if config.is_empty() {
        config.insert("name".into(), "engineering-agents-marketplace".into());
        config.insert(
            "interface".into(),
            json!({"displayName": "Engineering Agents Marketplace"}),
        );
    }
    let marketplace_name = config
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| InstallError::message("The existing Codex marketplace needs a name."))?
        .to_owned();
    let plugins = config
        .entry("plugins")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(|| {
            InstallError::message("The existing Codex marketplace plugins value must be an array.")
        })?;
    if let Some(existing) = plugins
        .iter()
        .find(|item| item.get("name").and_then(Value::as_str) == Some(name))
    {
        if existing
            .get("source")
            .and_then(|source| source.get("path"))
            .and_then(Value::as_str)
            != Some(source_path.as_str())
        {
            planner.unsupported(format!("The project marketplace already has a `{name}` plugin registered at a different source."));
            return Ok(());
        }
    } else {
        plugins.push(json!({"name": name, "source": {"source": "local", "path": source_path}, "policy": {"installation": "AVAILABLE", "authentication": "ON_INSTALL"}, "category": category}));
    }
    planner.manual(format!("Restart Codex and enable `{name}` from the `{marketplace_name}` marketplace in the Plugins Directory."));
    config::write_json(planner, CODEX_MARKETPLACE, config)
}

fn extract_skills(
    planner: &mut Planner,
    variant: &Variant,
    files: &[LoadedFile],
    target: Target,
    root: &Path,
) -> Result<(), InstallError> {
    let skills_dir = root.join("skills");
    let mut installed = 0;
    for skill in files.iter().filter(|file| {
        Path::new(&file.path)
            .strip_prefix(&skills_dir)
            .is_ok_and(|rel| rel.ends_with("SKILL.md"))
    }) {
        let path = Path::new(&skill.path);
        let Some(parent) = path.parent() else {
            continue;
        };
        let Some((head, _)) = std::str::from_utf8(&skill.data)
            .ok()
            .and_then(|text| markdown(text).ok())
        else {
            planner.manual(format!(
                "Skipped the plugin skill {} because its Markdown frontmatter is invalid.",
                path.display()
            ));
            continue;
        };
        if head.is_empty() {
            continue;
        }
        let mut bundle = files
            .iter()
            .filter(|file| Path::new(&file.path).starts_with(parent))
            .collect::<Vec<_>>();
        let legal_files = inherited_legal_files(files, root, &bundle, parent);
        bundle.extend(&legal_files);
        prompts::skill(
            planner,
            "",
            variant.format,
            skill,
            &bundle,
            &skill.path,
            target,
        )?;
        installed += 1;
    }
    if installed == 0 {
        planner.unsupported(format!("The plugin has no native package for {target}, and no portable bundled skills could be extracted."));
    } else {
        planner.manual(format!("Only the bundled skills are installed for {target}. The plugin manifest, runtime hooks, MCP connections and plugin-level resources require separate adaptation."));
    }
    Ok(())
}

fn inherited_legal_files(
    package_files: &[LoadedFile],
    package_root: &Path,
    skill_files: &[&LoadedFile],
    skill_root: &Path,
) -> Vec<LoadedFile> {
    let mut inherited = Vec::new();
    for file in package_files {
        let Some(name) = asset_relative(file, package_root)
            .ok()
            .filter(|path| path.components().count() == 1)
            .and_then(Path::to_str)
        else {
            continue;
        };
        let name_stem = name.split('.').next().unwrap_or(name);
        if !["LICENSE", "LICENCE", "NOTICE", "COPYING"]
            .iter()
            .any(|stem| name_stem.eq_ignore_ascii_case(stem))
        {
            continue;
        }
        let existing = skill_files.iter().find(|candidate| {
            asset_relative(candidate, skill_root)
                .ok()
                .and_then(Path::to_str)
                .is_some_and(|path| path.eq_ignore_ascii_case(name))
        });
        if existing.is_some_and(|candidate| candidate.data == file.data) {
            continue;
        }
        let destination = if existing.is_none() {
            name.to_owned()
        } else {
            // The component and plugin may have distinct copyright terms.
            format!("PLUGIN-{name}")
        };
        inherited.push(LoadedFile {
            path: file.path.clone(),
            data: file.data.clone(),
            executable: false,
            relative_path: Some(destination),
        });
    }
    inherited
}

fn template(
    planner: &mut Planner,
    variant: &Variant,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    let root = Path::new(&variant.path);
    let mut settings = None;
    let mut count = 0;
    for file in files {
        let relative = asset_relative(file, root)?;
        let rebased;
        let relative = if variant.format == Format::ClaudeCode && relative.starts_with("agents") {
            rebased = Path::new(".claude").join(relative);
            &rebased
        } else {
            relative
        };
        let path = relative.to_string_lossy().replace('\\', "/");
        match (target, path.as_str()) {
            (_, "CLAUDE.md" | "AGENTS.md") => template_guidance(planner, file, target)?,
            (Target::ClaudeCode, config::CLAUDE_SETTINGS) => {
                settings = Some(file);
                continue;
            }
            (Target::Codex, config::CLAUDE_SETTINGS | config::CODEX_CONFIG) => {
                settings = Some(file);
                continue;
            }
            (Target::ClaudeCode, ".mcp.json") => {
                if !planner
                    .optional(|planner| super::mcp::render(planner, variant, file, target))?
                {
                    continue;
                }
            }
            (_, path) if path.starts_with(".claude/agents/") => {
                if !planner.optional(|planner| {
                    render_agent(planner, Format::ClaudeCode, file, &[], target)
                })? {
                    continue;
                }
            }
            (Target::ClaudeCode, path) if path.starts_with(".claude/") => {
                planner.write(relative, file.data.clone(), file.executable)?;
            }
            (Target::Codex, path) if path.starts_with(".claude/commands/") => {
                let text = std::str::from_utf8(&file.data)
                    .map_err(|_| InstallError::message("Template command is not UTF-8 text."))?;
                if text.starts_with("---\n") && markdown(text).is_err() {
                    planner.manual(format!(
                        "Skipped {path} because its YAML frontmatter is invalid."
                    ));
                    continue;
                }
                prompts::recipe(planner, Kind::Command, "", Format::ClaudeCode, file, target)?;
            }
            (Target::Codex, path)
                if path.starts_with(".codex/") || path.starts_with(".agents/") =>
            {
                planner.write(relative, file.data.clone(), file.executable)?;
            }
            (_, path)
                if path.starts_with(".claude/")
                    || path.starts_with(".codex/")
                    || path.starts_with(".agents/") =>
            {
                planner.manual(format!(
                    "Skipped {path}. This part of the template has no automatic target mapping."
                ));
                continue;
            }
            _ => continue,
        }
        count += 1;
    }
    if let Some(file) = settings
        && planner.optional(|planner| config::settings(planner, variant, file, &[], target))?
    {
        count += 1;
    }
    if count == 0 {
        planner.unsupported("The template contains reference material and has no installable project configuration." );
    }
    Ok(())
}

fn template_guidance(
    planner: &mut Planner,
    file: &LoadedFile,
    target: Target,
) -> Result<(), InstallError> {
    let path = match target {
        Target::ClaudeCode => "CLAUDE.md",
        Target::Codex => "AGENTS.md",
    };
    let contents = match planner.read(path)? {
        Some(old) if old.ends_with(&file.data) => old.to_vec(),
        Some(old) if !old.is_empty() => {
            let mut merged = old.to_vec();
            merged.extend_from_slice(b"\n\n");
            merged.extend_from_slice(&file.data);
            planner.notice(format!(
                "The template guidance is appended to the existing {path}."
            ));
            merged
        }
        _ => file.data.clone(),
    };
    planner.write(PathBuf::from(path), contents, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracted_skill_keeps_its_own_and_the_plugin_license() {
        let file = |path: &str, data: &[u8]| LoadedFile {
            path: path.into(),
            data: data.to_vec(),
            executable: false,
            relative_path: None,
        };
        let package = [
            file("plugin/LICENSE", b"Plugin terms"),
            file("plugin/skills/demo/LICENSE", b"Skill terms"),
        ];
        let inherited = inherited_legal_files(
            &package,
            Path::new("plugin"),
            &[&package[1]],
            Path::new("plugin/skills/demo"),
        );
        assert_eq!(inherited.len(), 1);
        assert_eq!(
            inherited[0].relative_path.as_deref(),
            Some("PLUGIN-LICENSE")
        );
        assert_eq!(inherited[0].data, b"Plugin terms");
    }
}
