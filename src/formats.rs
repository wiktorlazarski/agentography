use std::path::Path;

use crate::catalog::{Entry, Format, Kind, LoadedFile, Variant};
use crate::install::{InstallError, Planner, Target};

mod config;
mod hooks;
mod mcp;
mod packages;
mod prompts;

pub(crate) fn unsupported_reason(kind: Kind, target: Target) -> Option<&'static str> {
    match (kind, target) {
        (Kind::Sandbox, _) => Some(
            "This upstream sandbox launcher requires provider access and separate runtime setup. It has no project-local install through Agent Part Picker.",
        ),
        (Kind::Mod, Target::Codex) => Some(
            "Codex does not load Claude Code TypeScript function hooks. The mod needs a Codex-specific implementation.",
        ),
        _ => None,
    }
}

pub(crate) fn render(
    planner: &mut Planner,
    entry: &Entry,
    variant: &Variant,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    if matches!(entry.kind, Kind::Mod | Kind::Plugin | Kind::Template) {
        return packages::render(planner, entry, variant, files, target);
    }
    let Some(primary) = files.iter().find(|file| file.path == variant.path) else {
        planner.unsupported("The upstream source does not provide an installable definition.");
        return Ok(());
    };

    match entry.kind {
        Kind::Agent => render_agent(planner, variant.format, primary, files, target),
        Kind::Skill => prompts::skill(
            planner,
            &entry.description,
            variant.format,
            primary,
            &files.iter().collect::<Vec<_>>(),
            variant.upstream_path(),
            target,
        ),
        Kind::Command | Kind::Loop => prompts::recipe(
            planner,
            entry.kind,
            &entry.description,
            variant.format,
            primary,
            target,
        ),
        Kind::Hook => hooks::render(planner, variant, primary, files, target),
        Kind::Mcp => mcp::render(planner, variant, primary, target),
        Kind::Setting => config::settings(planner, variant, primary, files, target),
        Kind::Mod | Kind::Plugin | Kind::Sandbox | Kind::Template => Ok(()),
    }
}

fn asset_relative<'a>(file: &'a LoadedFile, root: &Path) -> Result<&'a Path, InstallError> {
    if let Some(path) = &file.relative_path {
        return Ok(Path::new(path));
    }
    let path = Path::new(&file.path);
    path.strip_prefix(root).map_err(|_| {
        InstallError::message(format!(
            "Upstream file {} is outside the component bundle.",
            file.path
        ))
    })
}

fn legal_filename(path: &Path) -> Option<&str> {
    if path.components().count() != 1 {
        return None;
    }
    let name = path.to_str()?;
    let stem = name.split('.').next()?;
    ["LICENSE", "LICENCE", "NOTICE", "COPYING"]
        .iter()
        .any(|candidate| stem.eq_ignore_ascii_case(candidate))
        .then_some(name)
}

fn render_agent(
    planner: &mut Planner,
    format: Format,
    file: &LoadedFile,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    let root = Path::new(match target {
        Target::ClaudeCode => ".claude",
        Target::Codex => ".codex",
    });
    let source_path = Path::new(&file.path);
    let mut path = root.join("agents").join(
        source_path
            .file_name()
            .ok_or_else(|| InstallError::message("Agent definition is missing a filename."))?,
    );
    path.set_extension(match target {
        Target::ClaudeCode => "md",
        Target::Codex => "toml",
    });
    let Ok(text) = std::str::from_utf8(&file.data) else {
        planner.unsupported("The agent definition is not UTF-8 text.");
        return Ok(());
    };

    let bytes = match (format, target) {
        (Format::ClaudeCode | Format::Portable, target) => {
            let (metadata, body, repaired) = match markdown(text) {
                Ok((metadata, body)) => (metadata, body, false),
                Err(()) => {
                    let Some((metadata, body)) = repair_markdown_description(text) else {
                        planner.unsupported(
                            "The agent has invalid YAML frontmatter. Repair it before installing.",
                        );
                        return Ok(());
                    };
                    planner.converted();
                    planner.notice("Repaired the upstream YAML description quoting while preserving the agent instructions.");
                    (metadata, body, true)
                }
            };
            let (Some(name), Some(description)) = (
                yaml_string(&metadata, "name"),
                yaml_string(&metadata, "description"),
            ) else {
                planner.unsupported("The agent needs a name and description in its frontmatter.");
                return Ok(());
            };
            if target == Target::ClaudeCode {
                if !valid_claude_name(name) {
                    planner.unsupported("Claude Code cannot load this agent name. Edit its frontmatter name before using it.");
                    return Ok(());
                }
                if repaired {
                    write_markdown(&metadata, body)?
                } else {
                    file.data.clone()
                }
            } else {
                for field in metadata.keys().filter_map(serde_yaml_ng::Value::as_str) {
                    match field {
                        "name" | "description" => {}
                        "color" | "emoji" | "vibe" => planner.notice(format!("Codex omits the upstream `{field}` metadata.")),
                        "model" if yaml_string(&metadata, field) == Some("inherit") => {}
                        "tools" | "disallowedTools" | "permissionMode" => planner.manual(format!("Codex agents inherit the parent agent's permissions. Configure equivalent restrictions in Codex for upstream `{field}` before using this agent.")),
                        _ => planner.manual(format!("Claude Code's `{field}` setting has no automatic agent mapping. Review that behavior in Codex.")),
                    }
                }
                let doc = toml::Table::from_iter([
                    ("name".into(), toml::Value::String(name.into())),
                    (
                        "description".into(),
                        toml::Value::String(description.into()),
                    ),
                    (
                        "developer_instructions".into(),
                        toml::Value::String(body.into()),
                    ),
                ]);
                toml::to_string(&doc)
                    .map_err(|error| InstallError::message(error.to_string()))?
                    .into_bytes()
            }
        }
        (Format::Codex, target) => {
            let Ok(doc) = text.parse::<toml::Table>() else {
                planner.unsupported("The agent definition contains invalid TOML.");
                return Ok(());
            };
            let (Some(name), Some(description), Some(body)) = (
                toml_string(&doc, "name"),
                toml_string(&doc, "description"),
                doc.get("developer_instructions")
                    .and_then(toml::Value::as_str),
            ) else {
                planner.unsupported(
                    "Codex requires the agent's name, description, and developer instructions.",
                );
                return Ok(());
            };
            if target == Target::Codex {
                file.data.clone()
            } else {
                for field in doc.keys().filter(|key| {
                    !["name", "description", "developer_instructions"].contains(&key.as_str())
                }) {
                    planner.manual(format!("Codex's `{field}` setting has no automatic agent mapping. Review that behavior in Claude Code."));
                }
                let name = if valid_claude_name(name) {
                    name
                } else {
                    planner.manual("The original name is invalid in Claude Code. The preview uses the filename as the agent name.");
                    source_path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .filter(|stem| valid_claude_name(stem))
                        .unwrap_or("imported-agent")
                };
                let metadata = serde_yaml_ng::Mapping::from_iter([
                    ("name".into(), name.into()),
                    ("description".into(), description.into()),
                ]);
                write_markdown(&metadata, body)?
            }
        }
    };
    if files.iter().any(|asset| asset.path != file.path) {
        let stem = path
            .file_stem()
            .ok_or_else(|| InstallError::message("Agent definition is missing a filename stem."))?;
        let scripts = root.join("scripts").join(stem);
        let licenses = root.join("licenses").join(stem);
        let mut has_scripts = false;
        let upstream_root = source_path.parent().ok_or_else(|| {
            InstallError::message("Agent definition is missing an upstream directory.")
        })?;
        for asset in files.iter().filter(|asset| asset.path != file.path) {
            let relative = asset_relative(asset, upstream_root)?;
            let destination = if !asset.executable && legal_filename(relative).is_some() {
                licenses.join(relative)
            } else {
                has_scripts = true;
                scripts.join(relative)
            };
            planner.write(destination, asset.data.clone(), asset.executable)?;
        }
        if has_scripts {
            planner.manual(format!(
                "Update this agent's machine-specific paths to use the companion files under {}.",
                scripts.display()
            ));
        }
    }
    planner.write(path, bytes, false)
}

fn markdown(text: &str) -> Result<(serde_yaml_ng::Mapping, &str), ()> {
    let (header, body) = markdown_parts(text)?;
    let metadata = serde_yaml_ng::from_str(header).map_err(|_| ())?;
    Ok((metadata, body))
}

fn markdown_parts(text: &str) -> Result<(&str, &str), ()> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().ok_or(())?;
    if first.trim_end_matches(['\r', '\n']) != "---" {
        return Err(());
    }
    let mut offset = first.len();
    for line in lines {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Ok((&text[first.len()..offset], &text[offset + line.len()..]));
        }
        offset += line.len();
    }
    Err(())
}

fn repair_markdown_description(text: &str) -> Option<(serde_yaml_ng::Mapping, &str)> {
    let (header, body) = markdown_parts(text).ok()?;
    let mut repaired = String::new();
    let mut found = false;
    for line in header.lines() {
        if let Some(value) = line.strip_prefix("description:").map(str::trim)
            && value.contains(": ")
            && !value.starts_with(['"', '\'', '|', '>', '[', '{'])
        {
            if found {
                return None;
            }
            // JSON strings are valid double-quoted YAML scalars.
            repaired.push_str("description: ");
            repaired.push_str(&serde_json::to_string(value).ok()?);
            found = true;
        } else {
            repaired.push_str(line);
        }
        repaired.push('\n');
    }
    if !found {
        return None;
    }
    let metadata = serde_yaml_ng::from_str(&repaired).ok()?;
    Some((metadata, body))
}

fn write_markdown(metadata: &serde_yaml_ng::Mapping, body: &str) -> Result<Vec<u8>, InstallError> {
    let yaml = serde_yaml_ng::to_string(metadata)
        .map_err(|error| InstallError::message(error.to_string()))?;
    Ok(format!("---\n{yaml}---\n{body}").into_bytes())
}

fn yaml_string<'a>(metadata: &'a serde_yaml_ng::Mapping, key: &str) -> Option<&'a str> {
    metadata
        .get(key)?
        .as_str()
        .filter(|value| !value.trim().is_empty())
}

fn toml_string<'a>(metadata: &'a toml::Table, key: &str) -> Option<&'a str> {
    metadata
        .get(key)?
        .as_str()
        .filter(|value| !value.trim().is_empty())
}

fn valid_claude_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && !name.contains(':') && name.chars().count() <= 256
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_round_trips_metadata_and_body_delimiters() {
        let source = "---\r\nname: styled\r\ndescription: 'Use a: \"quote\"'\r\n---\r\n\r\nAn instruction.\r\n---\r\nMore instructions\\.\n";
        let (metadata, body) = markdown(source).unwrap();
        assert_eq!(
            yaml_string(&metadata, "description"),
            Some("Use a: \"quote\"")
        );
        let serialized = String::from_utf8(write_markdown(&metadata, body).unwrap()).unwrap();
        assert_eq!(markdown(&serialized), Ok((metadata, body)));
    }

    #[test]
    fn repairs_an_unquoted_description_without_changing_other_fields() {
        let source = "---\nname: styled\ndescription: Preview files. Example: \"a: quote\"\nmodel: inherit\n---\n\nOriginal instructions.\n";
        assert!(markdown(source).is_err());
        let (metadata, body) = repair_markdown_description(source).unwrap();
        assert_eq!(
            yaml_string(&metadata, "description"),
            Some("Preview files. Example: \"a: quote\"")
        );
        assert_eq!(yaml_string(&metadata, "model"), Some("inherit"));
        assert_eq!(body, "\nOriginal instructions.\n");
    }
}
