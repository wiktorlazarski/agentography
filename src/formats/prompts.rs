use std::path::Path;

use serde_yaml_ng::{Mapping, Value};

use crate::catalog::{Format, Kind, LoadedFile};
use crate::install::{InstallError, Planner, Target};

use super::{asset_relative, markdown, write_markdown, yaml_string};

const CODEX_POLICY: &str = "agents/openai.yaml";

pub(super) fn skill(
    planner: &mut Planner,
    description: &str,
    format: Format,
    primary: &LoadedFile,
    files: &[&LoadedFile],
    upstream_path: &str,
    target: Target,
) -> Result<(), InstallError> {
    let root = Path::new(&primary.path)
        .parent()
        .ok_or_else(|| InstallError::message("Skill is missing the upstream folder."))?;
    let slug = root
        .file_name()
        .or_else(|| Path::new(upstream_path).parent()?.file_name())
        .ok_or_else(|| InstallError::message("Skill is missing the upstream folder name."))?;
    let dest = Path::new(skill_root(target)).join(slug);
    let Ok(text) = std::str::from_utf8(&primary.data) else {
        planner.unsupported("The skill definition is not UTF-8 text.");
        return Ok(());
    };

    let policy_file = files
        .iter()
        .copied()
        .find(|file| asset_relative(file, root).is_ok_and(|path| path == Path::new(CODEX_POLICY)));
    let mut policy_update = None;
    let mut content = primary.data.clone();
    match (format, target) {
        (Format::ClaudeCode | Format::Portable, Target::Codex) => {
            let Some((mut metadata, body)) = read_recipe(planner, text) else {
                return Ok(());
            };
            let disabled = model_disabled(&metadata);
            let mut field_changed = strip_claude_metadata(planner, &mut metadata);
            field_changed |= fill_description(&mut metadata, description);
            if yaml_string(&metadata, "name").is_none() {
                metadata.insert("name".into(), slug.to_string_lossy().as_ref().into());
                planner.notice("Added the bundle folder name to the Codex skill frontmatter.");
                field_changed = true;
            }
            if disabled {
                policy_update = Some(codex_policy(policy_file)?);
                planner.converted();
                planner.notice("Codex policy keeps this skill out of automatic invocation.");
            }
            report_claude_recipe_syntax(planner, body);
            if field_changed {
                planner.converted();
                content = write_markdown(&metadata, body)?;
            }
        }
        (Format::Codex | Format::Portable, Target::ClaudeCode) => {
            if let Some(policy) = policy_file {
                let metadata = serde_yaml_ng::from_slice::<Mapping>(&policy.data)
                    .map_err(|_| InstallError::message("Codex skill metadata is invalid YAML."))?;
                if matches!(
                    metadata
                        .get("policy")
                        .and_then(|value| value.get("allow_implicit_invocation")),
                    Some(Value::Bool(false))
                ) {
                    let Some((mut head, body)) = read_recipe(planner, text) else {
                        return Ok(());
                    };
                    if !model_disabled(&head) {
                        head.insert("disable-model-invocation".into(), true.into());
                        content = write_markdown(&head, body)?;
                        planner.converted();
                        planner.notice(
                            "Claude Code frontmatter keeps this skill out of automatic invocation.",
                        );
                    }
                }
                if metadata.contains_key("dependencies") || metadata.contains_key("interface") {
                    planner.manual("Claude Code ignores Codex UI metadata and dependency declarations. Configure required tools separately.");
                }
            }
        }
        _ => {}
    }

    let dest_policy = dest.join(CODEX_POLICY);
    for file in files.iter().filter(|file| file.path != primary.path) {
        let relative = asset_relative(file, root)?;
        if relative == Path::new(CODEX_POLICY) && policy_update.is_some() {
            continue;
        }
        planner.write(dest.join(relative), file.data.clone(), file.executable)?;
    }
    if let Some(data) = policy_update {
        planner.write(dest_policy, data, false)?;
    }
    planner.write(dest.join("SKILL.md"), content, primary.executable)
}

pub(super) fn recipe(
    planner: &mut Planner,
    kind: Kind,
    description: &str,
    format: Format,
    file: &LoadedFile,
    target: Target,
) -> Result<(), InstallError> {
    let path = Path::new(&file.path);
    let filename = path
        .file_name()
        .ok_or_else(|| InstallError::message("Recipe is missing a filename."))?;
    let Ok(text) = std::str::from_utf8(&file.data) else {
        planner.unsupported("The recipe is not UTF-8 text.");
        return Ok(());
    };

    if target == Target::ClaudeCode {
        if kind == Kind::Loop {
            loop_notes(planner, text, target);
            return planner.write(
                Path::new(".claude/loops").join(filename),
                file.data.clone(),
                false,
            );
        }
        let parent = Path::new(".claude/commands");
        let mut relative = file
            .path
            .strip_prefix(".claude/commands/")
            .map(str::to_owned)
            .or_else(|| {
                file.path
                    .split_once("/components/commands/")
                    .and_then(|(_, path)| path.split_once('/'))
                    .map(|(_, path)| path.to_owned())
            })
            .unwrap_or_default();
        if relative.is_empty() {
            relative = filename.to_string_lossy().into_owned();
        }
        if format == Format::Codex {
            planner.manual("Review the custom prompt's argument substitutions, tool names, and relative file references in Claude Code.");
        }
        return planner.write(parent.join(relative), file.data.clone(), false);
    }

    let Some((mut metadata, body)) = read_recipe(planner, text) else {
        return Ok(());
    };
    if kind == Kind::Loop {
        loop_notes(planner, text, target);
        for field in [
            "category",
            "interval",
            "stop-condition",
            "components",
            "tags",
        ] {
            metadata.remove(field);
        }
    } else {
        report_claude_recipe_syntax(planner, body);
    }
    let disabled = model_disabled(&metadata) || kind == Kind::Loop;
    strip_claude_metadata(planner, &mut metadata);
    fill_description(&mut metadata, description);
    let slug = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| InstallError::message("Recipe is missing a filename stem."))?;
    if yaml_string(&metadata, "name").is_none() {
        metadata.insert("name".into(), slug.into());
    }
    let dest = Path::new(skill_root(target)).join(slug);
    planner.converted();
    planner.notice("Use this recipe as a Codex skill.");
    if disabled {
        planner.write(dest.join(CODEX_POLICY), codex_policy(None)?, false)?;
    }
    planner.write(
        dest.join("SKILL.md"),
        write_markdown(&metadata, body)?,
        false,
    )
}

fn skill_root(target: Target) -> &'static str {
    match target {
        Target::Codex => ".agents/skills",
        Target::ClaudeCode => ".claude/skills",
    }
}

fn read_recipe<'a>(planner: &mut Planner, text: &'a str) -> Option<(Mapping, &'a str)> {
    if text.lines().next().is_none_or(|line| line != "---") {
        return Some((Mapping::new(), text));
    }
    markdown(text).ok().or_else(|| {
        planner.unsupported(
            "The Markdown definition has invalid YAML frontmatter. Repair it before converting.",
        );
        None
    })
}

fn fill_description(metadata: &mut Mapping, description: &str) -> bool {
    if yaml_string(metadata, "description").is_some() {
        return false;
    }
    let description = if description.trim().is_empty() {
        "Instructions from the upstream catalog."
    } else {
        description
    };
    metadata.insert("description".into(), description.into());
    true
}

fn model_disabled(metadata: &Mapping) -> bool {
    matches!(
        metadata.get("disable-model-invocation"),
        Some(Value::Bool(true))
    ) || yaml_string(metadata, "disable-model-invocation").is_some_and(|value| {
        ["yes", "on", "true", "1"]
            .iter()
            .any(|word| value.eq_ignore_ascii_case(word))
    }) || metadata
        .get("disable-model-invocation")
        .and_then(Value::as_u64)
        == Some(1)
}

fn strip_claude_metadata(planner: &mut Planner, metadata: &mut Mapping) -> bool {
    let mut changed = false;
    for field in [
        "allowed-tools",
        "argument-hint",
        "arguments",
        "context",
        "agent",
        "hooks",
        "model",
        "effort",
        "user-invocable",
        "paths",
        "shell",
        "when_to_use",
        "disable-model-invocation",
    ] {
        if metadata.remove(field).is_some() {
            changed = true;
            if field != "disable-model-invocation" {
                planner.manual(format!("Codex does not apply the Claude Code `{field}` frontmatter. Review how to reproduce that behavior before using the skill."));
            }
        }
    }
    changed
}

fn report_claude_recipe_syntax(planner: &mut Planner, body: &str) {
    if ["$ARGUMENTS", "$0", "$1", "${CLAUDE_", "!`", "!bash"]
        .iter()
        .any(|needle| body.contains(needle))
    {
        planner.manual("The instructions contain Claude Code argument, environment, or shell substitutions. Adapt those instructions before relying on them in Codex.");
    }
}

fn loop_notes(planner: &mut Planner, text: &str, target: Target) {
    let runner = match target {
        Target::ClaudeCode => "Start the loop from Claude Code when you are ready.",
        Target::Codex => {
            "Replace the Claude /loop invocation in the recipe with your Codex scheduling setup."
        }
    };
    planner.manual(format!("This installs the loop recipe only. {runner}"));
    if let Ok((head, _)) = markdown(text)
        && let Some(items) = head.get("components").and_then(Value::as_sequence)
    {
        let names = items.iter().filter_map(Value::as_str).collect::<Vec<_>>();
        if !names.is_empty() {
            planner.manual(format!(
                "Install the referenced components before using this loop: {}.",
                names.join(", ")
            ));
        }
    }
}

fn codex_policy(existing: Option<&LoadedFile>) -> Result<Vec<u8>, InstallError> {
    let mut data = existing
        .map(|file| serde_yaml_ng::from_slice::<Mapping>(&file.data))
        .transpose()
        .map_err(|_| InstallError::message("Codex skill metadata is invalid YAML."))?
        .unwrap_or_default();
    let mut policy = data
        .remove("policy")
        .and_then(|value| value.as_mapping().cloned())
        .unwrap_or_default();
    policy.insert("allow_implicit_invocation".into(), false.into());
    data.insert("policy".into(), policy.into());
    serde_yaml_ng::to_string(&data)
        .map(String::into_bytes)
        .map_err(|error| InstallError::message(error.to_string()))
}
