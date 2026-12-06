use std::path::Path;

use serde_json::{Map, Value};
use toml_edit::{DocumentMut, Item, TableLike};

use crate::catalog::{Format, LoadedFile, Variant};
use crate::install::{InstallError, Planner, Target};

use super::hooks;

pub(super) const CLAUDE_SETTINGS: &str = ".claude/settings.json";
pub(super) const CODEX_CONFIG: &str = ".codex/config.toml";
pub(super) type Object = Map<String, Value>;

pub(super) fn settings(
    planner: &mut Planner,
    variant: &Variant,
    primary: &LoadedFile,
    files: &[LoadedFile],
    target: Target,
) -> Result<(), InstallError> {
    if variant.format == Format::Codex {
        let text = std::str::from_utf8(&primary.data)
            .map_err(|_| InstallError::message("Codex settings are not UTF-8 text."))?;
        let incoming = parse_toml(text, &primary.path)?;
        if target == Target::Codex {
            let mut current = project_toml(planner)?;
            merge_toml(current.as_table_mut(), incoming.as_table());
            return write_toml(planner, current);
        }
        let values = text
            .parse::<toml::Table>()
            .map_err(|_| InstallError::message("Codex settings are invalid TOML."))?;
        let hooks_input = values.get("hooks").map(serde_json::to_value).transpose()?;
        return convert_settings(
            planner,
            variant,
            primary,
            files,
            target,
            values.keys().map(String::as_str),
            hooks_input,
        );
    }

    let mut incoming = source_json(primary)?;
    for metadata in ["description", "tags", "$schema"] {
        incoming.remove(metadata);
    }
    if target == Target::Codex {
        let hooks_input = incoming.remove("hooks");
        return convert_settings(
            planner,
            variant,
            primary,
            files,
            target,
            incoming.keys().map(String::as_str),
            hooks_input,
        );
    }
    if incoming.contains_key("files") {
        planner.unsupported("This preset installs companion files outside the project settings layout. Claude Code requires custom themes in your user settings folder.");
        return Ok(());
    }
    let Some(support) =
        hooks::supporting_files(planner, primary, files, &incoming, target, target)?
    else {
        return Ok(());
    };
    // Companion scripts are installed ahead of the settings that can execute them.
    for file in support {
        planner.write(file.destination, file.data.to_vec(), file.executable)?;
    }
    merge_settings(planner, incoming)
}

fn convert_settings<'a>(
    planner: &mut Planner,
    variant: &Variant,
    primary: &LoadedFile,
    files: &[LoadedFile],
    target: Target,
    fields: impl Iterator<Item = &'a str>,
    hooks_input: Option<Value>,
) -> Result<(), InstallError> {
    let skipped = fields.filter(|key| *key != "hooks").collect::<Vec<_>>();
    if let Some(hook_definition) = hooks_input {
        if !skipped.is_empty() {
            planner.manual(format!(
                "These settings need separate configuration in {target}: {}.",
                skipped.join(", ")
            ));
        }
        hooks::from_settings(planner, variant, primary, files, target, hook_definition)
    } else {
        planner.unsupported(format!("This settings preset does not map to a project-local {target} configuration. Source fields: {}.", skipped.join(", ")));
        Ok(())
    }
}

pub(super) fn merge_settings(
    planner: &mut Planner,
    mut incoming: Object,
) -> Result<(), InstallError> {
    let mut current = project_json(planner, CLAUDE_SETTINGS)?;
    if let Some(hook_definition) = incoming.remove("hooks") {
        hooks::merge_events(&mut current, hook_definition, CLAUDE_SETTINGS)?;
    }
    merge_objects(&mut current, incoming);
    write_json(planner, CLAUDE_SETTINGS, current)
}

fn merge_objects(current: &mut Object, incoming: Object) {
    for (key, value) in incoming {
        let old = current.entry(key.clone()).or_insert(Value::Null);
        match (old, value) {
            (Value::Object(old), Value::Object(new)) if key == "permissions" => {
                for (key, value) in new {
                    let old = old.entry(key.clone()).or_insert(Value::Null);
                    match (old, value) {
                        (Value::Array(old), Value::Array(new))
                            if ["allow", "ask", "deny", "additionalDirectories"]
                                .contains(&key.as_str()) =>
                        {
                            append_unique(old, new)
                        }
                        (old, value) => *old = value,
                    }
                }
            }
            (Value::Object(old), Value::Object(new)) if key == "env" => old.extend(new),
            (old, value) => *old = value,
        }
    }
}

pub(super) fn append_unique<T: PartialEq>(current: &mut Vec<T>, incoming: Vec<T>) {
    for item in incoming {
        if !current.contains(&item) {
            current.push(item);
        }
    }
}

pub(super) fn source_json(file: &LoadedFile) -> Result<Object, InstallError> {
    serde_json::from_slice::<Object>(&file.data).map_err(|_| {
        InstallError::message(format!(
            "The upstream file {} must contain a valid JSON object.",
            file.path
        ))
    })
}

pub(super) fn project_json(planner: &mut Planner, path: &str) -> Result<Object, InstallError> {
    match planner.read(path)? {
        Some(old) => serde_json::from_slice::<Object>(old).map_err(|_| {
            InstallError::message(format!(
                "Repair the existing {path} JSON before previewing this install."
            ))
        }),
        None => Ok(Object::new()),
    }
}

pub(super) fn write_json(
    planner: &mut Planner,
    path: &str,
    data: Object,
) -> Result<(), InstallError> {
    let contents = match planner.read(path)? {
        Some(old) if serde_json::from_slice::<Object>(old).is_ok_and(|value| value == data) => {
            old.to_vec()
        }
        _ => {
            let mut output = serde_json::to_vec_pretty(&data)?;
            output.push(b'\n');
            output
        }
    };
    planner.write(path, contents, false)
}

pub(super) fn project_toml(planner: &mut Planner) -> Result<DocumentMut, InstallError> {
    match planner.read(CODEX_CONFIG)? {
        Some(old) => {
            let text = std::str::from_utf8(old)
                .map_err(|_| InstallError::message("Existing Codex config is not UTF-8 text."))?;
            parse_toml(text, CODEX_CONFIG)
        }
        None => Ok(DocumentMut::new()),
    }
}

pub(super) fn parse_toml(text: &str, path: &str) -> Result<DocumentMut, InstallError> {
    text.parse().map_err(|_| {
        InstallError::message(format!(
            "Repair the TOML in {path} before previewing this install."
        ))
    })
}

pub(super) fn write_toml(planner: &mut Planner, data: DocumentMut) -> Result<(), InstallError> {
    planner.write(
        Path::new(CODEX_CONFIG),
        data.to_string().into_bytes(),
        false,
    )
}

fn merge_toml(current: &mut dyn TableLike, incoming: &dyn TableLike) {
    for (key, value) in incoming.iter() {
        match (current.get_mut(key), value.as_table_like()) {
            (Some(current), Some(new))
                if current.is_table_like() && !matches!(key, "mcp_servers") =>
            {
                if let Some(current) = current.as_table_like_mut() {
                    merge_toml(current, new);
                }
            }
            (Some(current), Some(new)) if key == "mcp_servers" => {
                if let Some(current) = current.as_table_like_mut() {
                    for (name, server) in new.iter() {
                        current.insert(name, server.clone());
                    }
                } else {
                    *current = value.clone();
                }
            }
            (Some(old), _) if same_item(old, value) => {}
            _ => {
                current.insert(key, value.clone());
            }
        }
    }
}

pub(super) fn same_item(old: &Item, new: &Item) -> bool {
    let mut old_doc = DocumentMut::new();
    let mut new_doc = DocumentMut::new();
    old_doc.insert("value", old.clone());
    new_doc.insert("value", new.clone());
    let old = old_doc.to_string().parse::<toml::Table>();
    let new = new_doc.to_string().parse::<toml::Table>();
    matches!((old, new), (Ok(old), Ok(new)) if old == new)
}
