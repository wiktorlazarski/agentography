use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::catalog::{Format, LoadedFile, Variant};
use crate::install::{InstallError, Planner, Target};

use super::config::{
    CLAUDE_SETTINGS, Object, append_unique, project_json, source_json, write_json,
};

const CODEX_HOOKS: &str = ".codex/hooks.json";

pub(super) fn render(
    planner: &mut Planner,
    variant: &Variant,
    primary: &LoadedFile,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    let mut input = source_json(primary)?;
    let Some(hooks) = input.remove("hooks") else {
        planner.unsupported(
            "The upstream JSON is a hook reference. It contains no runnable hook registration.",
        );
        return Ok(());
    };
    install_hooks(planner, variant, primary, files, target, hooks, input)
}

pub(super) fn from_settings(
    planner: &mut Planner,
    variant: &Variant,
    primary: &LoadedFile,
    files: &[LoadedFile],
    target: Target,
    hooks: Value,
) -> Result<(), InstallError> {
    install_hooks(
        planner,
        variant,
        primary,
        files,
        target,
        hooks,
        Object::new(),
    )
}

fn install_hooks(
    planner: &mut Planner,
    variant: &Variant,
    primary: &LoadedFile,
    files: &[LoadedFile],
    target: Target,
    mut hooks: Value,
    mut metadata: Object,
) -> Result<(), InstallError> {
    let source = match variant.format {
        Format::Codex => Target::Codex,
        Format::ClaudeCode | Format::Portable => Target::ClaudeCode,
    };
    metadata.insert("hooks".into(), hooks.clone());
    let Some(support) = supporting_files(planner, primary, files, &metadata, source, target)?
    else {
        return Ok(());
    };
    if source != target {
        translate(planner, &mut hooks, target, &support)?;
    }
    if hooks.as_object().is_some_and(Object::is_empty) {
        planner.unsupported(format!(
            "This component has no hook handlers that can be installed for {target}."
        ));
        return Ok(());
    }
    let path = match target {
        Target::Codex => CODEX_HOOKS,
        Target::ClaudeCode => CLAUDE_SETTINGS,
    };
    let mut config = project_json(planner, path)?;
    merge_events(&mut config, hooks, path)?;
    for file in support {
        planner.write(file.destination, file.data.to_vec(), file.executable)?;
    }
    if target == Target::Codex {
        planner.notice("Review and trust the installed project hook in Codex before it can run.");
    }
    write_json(planner, path, config)
}

pub(super) fn merge_events(
    config: &mut Object,
    hooks: Value,
    path: &str,
) -> Result<(), InstallError> {
    let events = hooks.as_object().ok_or_else(|| {
        InstallError::message("The upstream hooks value must be an object of events.")
    })?;
    let current = config
        .entry("hooks")
        .or_insert_with(|| Value::Object(Object::new()));
    let current = current.as_object_mut().ok_or_else(|| {
        InstallError::message(format!("The existing hooks in {path} must be an object."))
    })?;
    for (event, registers) in events {
        let current = current
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()));
        let current = current.as_array_mut().ok_or_else(|| {
            InstallError::message(format!(
                "The existing {event} hooks in {path} must be an array."
            ))
        })?;
        let registers = registers.as_array().ok_or_else(|| {
            InstallError::message(format!("The upstream {event} hooks must be an array."))
        })?;
        for register in registers {
            let incoming = register.as_object().ok_or_else(|| {
                InstallError::message(format!(
                    "The upstream {event} hook registration must be an object."
                ))
            })?;
            let handlers = incoming
                .get("hooks")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    InstallError::message(format!(
                        "The upstream {event} registration does not contain a hooks array."
                    ))
                })?;
            if handlers
                .iter()
                .any(|handler| handler.get("type").and_then(Value::as_str).is_none())
            {
                return Err(InstallError::message(format!(
                    "The upstream {event} registration has a handler without a type."
                )));
            }
            if current.contains(register) {
                continue;
            }
            let equivalent = current
                .iter_mut()
                .filter_map(Value::as_object_mut)
                .find(|group| {
                    group.len() == incoming.len()
                        && group
                            .iter()
                            .all(|(key, value)| key == "hooks" || incoming.get(key) == Some(value))
                });
            if let Some(matching) = equivalent
                .and_then(|group| group.get_mut("hooks"))
                .and_then(Value::as_array_mut)
            {
                append_unique(matching, handlers.clone());
            } else {
                current.push(register.clone());
            }
        }
    }
    Ok(())
}

fn translate(
    planner: &mut Planner,
    hooks: &mut Value,
    target: Target,
    support: &[SupportingFile<'_>],
) -> Result<(), InstallError> {
    let events = hooks.as_object_mut().ok_or_else(|| {
        InstallError::message("The upstream hooks value must be an object of events.")
    })?;
    events.retain(|event, groups| {
        if ![
            "PreToolUse",
            "PostToolUse",
            "PermissionRequest",
            "PreCompact",
            "PostCompact",
            "UserPromptSubmit",
            "Stop",
            "SessionStart",
            "SessionEnd",
            "SubagentStart",
            "SubagentStop",
        ]
        .contains(&event.as_str())
        {
            planner.manual(format!(
                "Skipped `{event}` because it has no equivalent hook event for the selected target."
            ));
            return false;
        }
        let Some(groups) = groups.as_array_mut() else {
            planner.manual(format!(
                "Skipped the malformed `{event}` hook registration."
            ));
            return false;
        };
        groups.retain_mut(|group| translate_group(planner, event, group, target, support));
        !groups.is_empty()
    });
    if !events.is_empty() {
        planner.manual(format!("Verify the command's input JSON, output, shell dependencies and exit behavior in {target} before relying on the hook."));
    }
    Ok(())
}

fn translate_group(
    planner: &mut Planner,
    event: &str,
    group: &mut Value,
    target: Target,
    support: &[SupportingFile<'_>],
) -> bool {
    let Some(group) = group.as_object_mut() else {
        planner.manual(format!("Skipped a malformed `{event}` registration."));
        return false;
    };
    if group
        .keys()
        .any(|key| !["matcher", "hooks"].contains(&key.as_str()))
    {
        planner.manual(format!(
            "Skipped a `{event}` group with event filters that cannot be translated safely."
        ));
        return false;
    }
    if let Some(matcher) = group.get_mut("matcher") {
        let Some(pattern) = matcher.as_str() else {
            planner.manual(format!(
                "Skipped a `{event}` group with a non-text matcher."
            ));
            return false;
        };
        let Some(converted) = translate_matcher(planner, event, pattern, target) else {
            return false;
        };
        *matcher = converted.into();
    }
    let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
        planner.manual(format!("Skipped a `{event}` group with no handler list."));
        return false;
    };
    handlers.retain_mut(|handler| translate_handler(planner, event, handler, target, support));
    !handlers.is_empty()
}

fn translate_matcher(
    planner: &mut Planner,
    event: &str,
    matcher: &str,
    target: Target,
) -> Option<String> {
    if matches!(matcher, "" | "*" | ".*") {
        return Some(matcher.into());
    }
    match event {
        "PreToolUse" | "PostToolUse" | "PermissionRequest" => {
            let anchored = matcher.starts_with('^') && matcher.ends_with('$');
            let bare = matcher
                .strip_prefix('^')
                .and_then(|value| value.strip_suffix('$'))
                .unwrap_or(matcher);
            let mut mapped = Vec::new();
            let mut skipped = Vec::new();
            for name in bare.split('|') {
                match name {
                    "Edit" | "Write" | "MultiEdit" | "apply_patch" if target == Target::Codex => {
                        mapped.push("apply_patch")
                    }
                    "Bash" | "Edit" | "Write" | "Agent" => mapped.push(name),
                    "apply_patch" if target == Target::ClaudeCode => {
                        mapped.extend(["Edit", "Write"])
                    }
                    name if name.starts_with("mcp__")
                        && name.chars().all(|ch| {
                            ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '*')
                        }) =>
                    {
                        mapped.push(name)
                    }
                    _ => skipped.push(name),
                }
            }
            if !skipped.is_empty() {
                planner.manual(format!(
                    "Skipped `{event}` tool matchers without a proven mapping: {}.",
                    skipped.join(", ")
                ));
            }
            if bare.contains("Edit") || bare.contains("Write") || bare.contains("apply_patch") {
                planner.manual("Edit and Write can match the same patch operation in Codex. Review the hook for the target tool's file-edit events.");
            }
            if mapped.is_empty() {
                return None;
            }
            mapped.sort_unstable();
            mapped.dedup();
            let joined = mapped.join("|");
            Some(if anchored {
                format!("^(?:{joined})$")
            } else {
                joined
            })
        }
        "Stop" | "UserPromptSubmit" => {
            planner.manual(format!(
                "Skipped `{event}` because its `{matcher}` filter is not portable."
            ));
            None
        }
        "SessionEnd" if matcher != "other" => {
            planner.manual(format!("Skipped the `{matcher}` session-end filter because the tools use different end reasons."));
            None
        }
        "SessionStart" if matcher.contains("fork") => {
            planner.manual("Skipped the SessionStart `fork` filter because the tools use different start sources.");
            None
        }
        _ => Some(matcher.into()),
    }
}

fn translate_handler(
    planner: &mut Planner,
    event: &str,
    handler: &mut Value,
    target: Target,
    support: &[SupportingFile<'_>],
) -> bool {
    let Some(handler) = handler.as_object_mut() else {
        planner.manual(format!("Skipped a malformed `{event}` handler."));
        return false;
    };
    let kind = handler
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    if kind != "command" {
        planner.manual(format!("Skipped `{event}` handler type `{kind}`. Its runtime behavior has no automatic conversion to {target}."));
        return false;
    }
    let extra = handler
        .keys()
        .filter(|key| {
            !["type", "command", "timeout", "statusMessage", "async"].contains(&key.as_str())
        })
        .map(String::as_str)
        .collect::<Vec<_>>();
    if !extra.is_empty() {
        planner.manual(format!(
            "Skipped a `{event}` command using nonportable handler settings: {}.",
            extra.join(", ")
        ));
        return false;
    }
    if target == Target::Codex
        && event == "SessionEnd"
        && handler
            .get("timeout")
            .and_then(Value::as_u64)
            .is_some_and(|seconds| seconds > 3)
    {
        planner
            .manual("Skipped a SessionEnd hook with a timeout above Codex's three-second limit.");
        return false;
    }
    let Some(command) = handler.get_mut("command") else {
        planner.manual(format!("Skipped a `{event}` handler with no command."));
        return false;
    };
    let Some(mut updated) = command.as_str().map(str::to_owned) else {
        planner.manual(format!(
            "Skipped a `{event}` handler with an invalid command."
        ));
        return false;
    };
    for file in support {
        if let Some(path) = file.destination.to_str() {
            updated = updated.replace(&file.source_destination, &path.replace('\\', "/"));
        }
    }
    let variables = runtime_variables(&updated).collect::<Vec<_>>();
    if variables.iter().any(|name| {
        (target == Target::Codex && name.starts_with("CLAUDE_") && *name != "CLAUDE_PROJECT_DIR")
            || (target == Target::ClaudeCode && name.starts_with("CODEX_"))
    }) {
        planner.manual(format!("Skipped a `{event}` command whose runtime environment variables are specific to the source tool."));
        return false;
    }
    if variables.contains(&"CLAUDE_PROJECT_DIR") && target == Target::Codex {
        let Some(command) = command_with_project_root(planner.project(), &updated) else {
            planner.manual(format!("Skipped a `{event}` command that needs the Claude project directory variable. Set it in a target-compatible command before installing this hook."));
            return false;
        };
        updated = command;
        planner.manual("The preview sets CLAUDE_PROJECT_DIR to this project folder to preserve script resolution from subdirectories. Update that path if you move or share the project.");
    }
    *command = updated.into();
    true
}

fn runtime_variables(command: &str) -> impl Iterator<Item = &str> {
    command.split('$').skip(1).map(|literal| {
        literal
            .strip_prefix('{')
            .unwrap_or(literal)
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .next()
            .unwrap_or_default()
    })
}

fn command_with_project_root(project: &Path, command: &str) -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    let root = project.to_str()?.replace('\'', "'\"'\"'");
    Some(format!("export CLAUDE_PROJECT_DIR='{root}'; {command}"))
}

pub(super) struct SupportingFile<'a> {
    source_destination: String,
    pub destination: PathBuf,
    pub data: &'a [u8],
    pub executable: bool,
}

#[derive(Deserialize)]
struct SupportDeclaration {
    source: String,
    destination: String,
    executable: Option<bool>,
}

pub(super) fn supporting_files<'a>(
    planner: &mut Planner,
    primary: &LoadedFile,
    files: &'a [LoadedFile],
    config: &Object,
    source: Target,
    target: Target,
) -> Result<Option<Vec<SupportingFile<'a>>>, InstallError> {
    let upstream = Path::new(&primary.path).parent().ok_or_else(|| {
        InstallError::message("The hook definition has no upstream parent folder.")
    })?;
    let source_root = if source == Target::ClaudeCode {
        ".claude"
    } else {
        ".codex"
    };
    let target_root = if target == Target::ClaudeCode {
        ".claude"
    } else {
        ".codex"
    };
    let mut declared = BTreeMap::new();
    if let Some(list) = config.get("supportingFiles") {
        let list: Vec<SupportDeclaration> = serde_json::from_value(list.clone()).map_err(|_| {
            InstallError::message("The upstream supportingFiles declaration is invalid.")
        })?;
        for file in list {
            let destination = file
                .destination
                .strip_prefix("./")
                .unwrap_or(&file.destination)
                .to_owned();
            if !(destination.starts_with(&format!("{source_root}/hooks/"))
                || destination.starts_with(&format!("{source_root}/scripts/")))
            {
                planner.unsupported(format!("The required companion file {} needs a destination outside the project hook/script layout.", file.destination));
                return Ok(None);
            }
            declared.insert(upstream.join(file.source), (destination, file.executable));
        }
    }
    let commands = Value::Object(config.clone()).to_string();
    let mut found = Vec::new();
    for file in files.iter().filter(|file| file.path != primary.path) {
        let path = Path::new(&file.path);
        let Some(relative) = path.strip_prefix(upstream).ok().and_then(Path::to_str) else {
            continue;
        };
        let placement = declared.remove(path).or_else(|| {
            ["hooks", "scripts"]
                .into_iter()
                .map(|directory| format!("{source_root}/{directory}/{relative}"))
                .find(|candidate| commands.contains(candidate))
                .map(|destination| (destination, None))
        });
        let Some((source_destination, overwrite_mode)) = placement else {
            continue;
        };
        if ["~/", "$HOME/", "${HOME}/"]
            .iter()
            .any(|home| commands.contains(&format!("{home}{source_destination}")))
        {
            planner.unsupported(format!("A hook command references {source_destination} in your home directory. The project install cannot supply that file there."));
            return Ok(None);
        }
        let destination = PathBuf::from(source_destination.replacen(source_root, target_root, 1));
        found.push(SupportingFile {
            source_destination,
            destination,
            data: &file.data,
            executable: overwrite_mode.unwrap_or(file.executable),
        });
    }
    if !declared.is_empty() {
        let missing = declared
            .keys()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        planner.unsupported(format!(
            "The source is missing required companion files: {missing}."
        ));
        return Ok(None);
    }
    Ok(Some(found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merging_preserves_existing_groups_and_deduplicates_handlers() {
        let mut current = json!({"env": {"FLAG": "1"}, "hooks": {"Stop": [
            {"hooks": [{"type": "command", "command": "echo first"}]},
        ]}})
        .as_object()
        .unwrap()
        .clone();
        let update = json!({"Stop": [{"hooks": [
            {"type": "command", "command": "echo first"},
            {"type": "command", "command": "echo second"},
        ]}]});
        merge_events(&mut current, update.clone(), "settings.json").unwrap();
        let once = current.clone();
        merge_events(&mut current, update, "settings.json").unwrap();
        assert_eq!(current, once);
        assert_eq!(current["env"]["FLAG"], "1");
        assert_eq!(
            current["hooks"]["Stop"][0]["hooks"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    #[cfg(not(windows))]
    fn project_directory_binding_quotes_the_selected_folder() {
        let command = "python3 \"${CLAUDE_PROJECT_DIR}/.codex/hooks/report.py\"";
        assert_eq!(
            runtime_variables(command).collect::<Vec<_>>(),
            ["CLAUDE_PROJECT_DIR"]
        );
        assert_eq!(
            command_with_project_root(Path::new("/tmp/app's files"), command).unwrap(),
            "export CLAUDE_PROJECT_DIR='/tmp/app'\"'\"'s files'; python3 \"${CLAUDE_PROJECT_DIR}/.codex/hooks/report.py\""
        );
    }
}
