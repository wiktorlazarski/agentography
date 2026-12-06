use serde_json::{Value, json};
use toml_edit::{Item, Table};

use crate::catalog::{Format, LoadedFile, Variant};
use crate::install::{InstallError, Planner, Target};

use super::config::{
    Object, parse_toml, project_json, project_toml, same_item, source_json, write_json, write_toml,
};

const CLAUDE_MCP: &str = ".mcp.json";

pub(super) fn render(
    planner: &mut Planner,
    variant: &Variant,
    primary: &LoadedFile,
    target: Target,
) -> Result<(), InstallError> {
    let source = if variant.format == Format::Codex {
        Target::Codex
    } else {
        Target::ClaudeCode
    };
    if source == Target::Codex && target == Target::Codex {
        let text = std::str::from_utf8(&primary.data)
            .map_err(|_| InstallError::message("Codex MCP configuration is not UTF-8 text."))?;
        let document = parse_toml(text, &primary.path)?;
        let servers = document
            .get("mcp_servers")
            .and_then(Item::as_table_like)
            .ok_or_else(|| {
                InstallError::message("The Codex MCP definition is missing its mcp_servers table.")
            })?;
        return install_codex(
            planner,
            servers
                .iter()
                .map(|(name, spec)| (name.to_owned(), spec.clone())),
        );
    }

    let mut definition = match source {
        Target::ClaudeCode => source_json(primary)?,
        Target::Codex => {
            let text = std::str::from_utf8(&primary.data)
                .map_err(|_| InstallError::message("Codex MCP configuration is not UTF-8 text."))?;
            let table = text.parse::<toml::Table>().map_err(|_| {
                InstallError::message("The upstream Codex MCP definition is invalid TOML.")
            })?;
            serde_json::to_value(table)?
                .as_object()
                .cloned()
                .unwrap_or_default()
        }
    };
    let key = if source == Target::ClaudeCode {
        "mcpServers"
    } else {
        "mcp_servers"
    };
    let Some(servers) = definition
        .remove(key)
        .and_then(|value| value.as_object().cloned())
    else {
        planner.unsupported("The upstream definition contains no MCP server configuration.");
        return Ok(());
    };
    if !definition.is_empty() {
        let names = definition
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        planner.notice(format!(
            "Upstream MCP registry information is omitted from the project config: {names}."
        ));
    }
    let mut output = Object::new();
    for (name, value) in servers {
        let Some(server) = value.as_object() else {
            planner.manual(format!(
                "Skipped `{name}` because its MCP configuration is not an object."
            ));
            continue;
        };
        let mapped = match (source, target) {
            (Target::ClaudeCode, Target::Codex) => to_codex(server),
            (Target::Codex, Target::ClaudeCode) => to_claude(server),
            _ => check_transport(server).map(|_| {
                let mut native = server.clone();
                native.remove("description");
                native.remove("descrption");
                (native, Vec::new())
            }),
        };
        match mapped {
            Ok((server, notices)) => {
                for note in notices {
                    planner.manual(format!("MCP server `{name}`: {note}"));
                }
                let serialized = Value::Object(server);
                if serialized.to_string().contains("${") || serialized.to_string().contains("YOUR_")
                {
                    planner.notice(format!("Set the environment values or credential placeholders required by `{name}` before connecting."));
                }
                output.insert(name, serialized);
            }
            Err(reason) => planner.manual(format!("Skipped `{name}`: {reason}")),
        }
    }
    if output.is_empty() {
        planner.unsupported(format!(
            "No MCP server in this entry can be configured for {target}."
        ));
        return Ok(());
    }
    planner.notice("The selected tool can start the configured MCP program or connect to its endpoint when it loads the project.");
    match target {
        Target::ClaudeCode => install_claude(planner, output),
        Target::Codex => {
            let table = toml::Value::try_from(output).map_err(|_| {
                InstallError::message(
                    "The translated MCP server configuration cannot be written as TOML.",
                )
            })?;
            let text = toml::to_string(&toml::Table::from_iter([("mcp_servers".into(), table)]))
                .map_err(|error| InstallError::message(error.to_string()))?;
            let doc = parse_toml(&text, "converted MCP servers")?;
            let servers = doc["mcp_servers"].as_table_like().ok_or_else(|| {
                InstallError::message(
                    "The translated MCP configuration is missing its server table.",
                )
            })?;
            install_codex(
                planner,
                servers
                    .iter()
                    .map(|(name, spec)| (name.to_owned(), spec.clone())),
            )
        }
    }
}

fn install_claude(planner: &mut Planner, mapped: Object) -> Result<(), InstallError> {
    let mut config = project_json(planner, CLAUDE_MCP)?;
    let servers = config
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Object::new()))
        .as_object_mut()
        .ok_or_else(|| {
            InstallError::message("The existing .mcp.json mcpServers value must be an object.")
        })?;
    for (name, server) in mapped {
        if servers
            .get(&name)
            .is_some_and(|existing| existing != &server)
        {
            planner.notice(format!(
                "The existing MCP definition `{name}` will be replaced."
            ));
        }
        servers.insert(name, server);
    }
    planner.notice("Claude Code may ask you to approve the project MCP servers before use.");
    write_json(planner, CLAUDE_MCP, config)
}

fn install_codex(
    planner: &mut Planner,
    mapped: impl Iterator<Item = (String, Item)>,
) -> Result<(), InstallError> {
    let mut config = project_toml(planner)?;
    let servers = config
        .entry("mcp_servers")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or_else(|| {
            InstallError::message("The existing Codex mcp_servers value must be a table.")
        })?;
    for (name, server) in mapped {
        if let Some(existing) = servers.get(&name) {
            if same_item(existing, &server) {
                continue;
            }
            planner.notice(format!(
                "The existing MCP definition `{name}` will be replaced."
            ));
        }
        servers.insert(&name, server);
    }
    write_toml(planner, config)
}

#[derive(Clone, Copy)]
enum Transport {
    Stdio,
    Http,
    Sse,
}

fn check_transport(server: &Object) -> Result<Transport, String> {
    if let Some(args) = server.get("args")
        && !args
            .as_array()
            .is_some_and(|args| args.iter().all(Value::is_string))
    {
        return Err("STDIO arguments must be a list of strings.".into());
    }
    for key in ["env", "headers", "http_headers", "env_http_headers"] {
        string_map(server, key)?;
    }
    let command = server
        .get("command")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let url = server
        .get("url")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    match (server.get("type").and_then(Value::as_str), command, url) {
        (None | Some("stdio"), Some(_), None) => Ok(Transport::Stdio),
        (None | Some("http" | "streamable-http"), None, Some(_)) => Ok(Transport::Http),
        (Some("sse"), None, Some(_)) => Ok(Transport::Sse),
        (_, Some(_), Some(_)) => {
            Err("it ambiguously specifies both a command and an endpoint.".into())
        }
        (Some(other), _, _) => Err(format!(
            "the `{other}` transport is missing its required command or URL, or is incompatible."
        )),
        _ => Err("it has no valid command or URL.".into()),
    }
}

fn to_codex(server: &Object) -> Result<(Object, Vec<String>), String> {
    let mut data = Object::new();
    let common = ["type", "description", "descrption"];
    let preserved: &[&str] = match check_transport(server)? {
        Transport::Stdio => {
            copy_literal(server, &mut data, &["command", "args"])?;
            let mut env = Object::new();
            let mut env_vars = Vec::new();
            for (name, value) in string_map(server, "env")? {
                if value.contains("${") {
                    if variable(value) == Some(name) {
                        env_vars.push(value[2..value.len() - 1].to_owned());
                    } else {
                        return Err(format!(
                            "the `{name}` environment value needs variable interpolation Codex does not perform for MCP processes."
                        ));
                    }
                } else {
                    env.insert(name.into(), value.into());
                }
            }
            insert_object(&mut data, "env", env);
            if !env_vars.is_empty() {
                data.insert("env_vars".into(), json!(env_vars));
            }
            &["command", "args", "env"]
        }
        Transport::Http => {
            copy_literal(server, &mut data, &["url"])?;
            let mut static_headers = Object::new();
            let mut env_headers = Object::new();
            for (name, value) in string_map(server, "headers")? {
                if let Some(var) = variable(value) {
                    env_headers.insert(name.into(), var.into());
                } else if name.eq_ignore_ascii_case("authorization")
                    && let Some(var) = value.strip_prefix("Bearer ").and_then(variable)
                {
                    data.insert("bearer_token_env_var".into(), var.into());
                } else if value.contains("${") {
                    return Err(format!(
                        "the `{name}` HTTP header uses interpolation that Codex does not support."
                    ));
                } else {
                    static_headers.insert(name.into(), value.into());
                }
            }
            insert_object(&mut data, "http_headers", static_headers);
            insert_object(&mut data, "env_http_headers", env_headers);
            &["url", "headers"]
        }
        Transport::Sse => return Err(
            "Codex requires Streamable HTTP or STDIO. This server uses the legacy SSE transport."
                .into(),
        ),
    };
    Ok((data, omitted(server, &common, preserved)))
}

fn to_claude(server: &Object) -> Result<(Object, Vec<String>), String> {
    if server.get("enabled").and_then(Value::as_bool) == Some(false) {
        return Err("the server was disabled in Codex. Project registration would enable it in Claude Code.".into());
    }
    let mut data = Object::new();
    let preserved: &[&str] = match check_transport(server)? {
        Transport::Stdio => {
            data.insert("type".into(), "stdio".into());
            copy_literal(server, &mut data, &["command", "args"])?;
            let mut env: Object = string_map(server, "env")?
                .into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect();
            if let Some(vars) = server.get("env_vars") {
                let vars = vars.as_array().ok_or("env_vars must be a list.")?;
                for value in vars {
                    let name = value
                        .as_str()
                        .or_else(|| {
                            if value
                                .get("source")
                                .and_then(Value::as_str)
                                .is_none_or(|source| source == "local")
                            {
                                value.get("name").and_then(Value::as_str)
                            } else {
                                None
                            }
                        })
                        .filter(|name| valid_env_name(name))
                        .ok_or(
                            "Claude Code cannot read a remote MCP process environment variable.",
                        )?;
                    env.entry(name)
                        .or_insert_with(|| format!("${{{name}}}").into());
                }
            }
            insert_object(&mut data, "env", env);
            &["command", "args", "env", "env_vars"]
        }
        Transport::Http => {
            if server
                .get("auth")
                .and_then(Value::as_str)
                .is_some_and(|auth| auth != "oauth")
                || server.contains_key("http_headers_helper")
            {
                return Err(
                    "the Codex HTTP authentication policy needs manual setup in Claude Code."
                        .into(),
                );
            }
            data.insert("type".into(), "http".into());
            copy_literal(server, &mut data, &["url"])?;
            let mut headers: Object = string_map(server, "http_headers")?
                .into_iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect();
            for (name, variable) in string_map(server, "env_http_headers")? {
                if !valid_env_name(variable) {
                    return Err("an HTTP header references an invalid environment variable.".into());
                }
                headers.insert(name.into(), format!("${{{variable}}}").into());
            }
            if let Some(name) = server.get("bearer_token_env_var").and_then(Value::as_str) {
                if !valid_env_name(name) {
                    return Err(
                        "the bearer token references an invalid environment variable.".into(),
                    );
                }
                headers.retain(|key, _| !key.eq_ignore_ascii_case("authorization"));
                headers.insert("Authorization".into(), format!("Bearer ${{{name}}}").into());
            }
            insert_object(&mut data, "headers", headers);
            &[
                "url",
                "auth",
                "http_headers",
                "env_http_headers",
                "bearer_token_env_var",
            ]
        }
        Transport::Sse => return Err("the Codex source has no portable MCP transport.".into()),
    };
    Ok((
        data,
        omitted(server, &["description", "enabled", "type"], preserved),
    ))
}

fn copy_literal(server: &Object, mapped: &mut Object, keys: &[&str]) -> Result<(), String> {
    for &key in keys {
        if let Some(value) = server.get(key) {
            if value.to_string().contains("${") {
                return Err(format!(
                    "the `{key}` value contains environment interpolation that cannot be preserved exactly."
                ));
            }
            mapped.insert(key.into(), value.clone());
        }
    }
    Ok(())
}

fn string_map<'a>(server: &'a Object, key: &str) -> Result<Vec<(&'a str, &'a str)>, String> {
    let Some(value) = server.get(key) else {
        return Ok(Vec::new());
    };
    let values = value
        .as_object()
        .ok_or_else(|| format!("`{key}` must be an object of string values."))?;
    values
        .iter()
        .map(|(key, value)| {
            value
                .as_str()
                .map(|value| (key.as_str(), value))
                .ok_or_else(|| format!("`{key}` must be a string."))
        })
        .collect()
}

fn insert_object(data: &mut Object, name: &str, values: Object) {
    if !values.is_empty() {
        data.insert(name.into(), Value::Object(values));
    }
}

fn variable(value: &str) -> Option<&str> {
    value
        .strip_prefix("${")?
        .strip_suffix('}')
        .filter(|name| valid_env_name(name))
}

fn valid_env_name(name: &str) -> bool {
    name.starts_with(|ch: char| ch == '_' || ch.is_ascii_alphabetic())
        && name
            .chars()
            .all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
}

fn omitted(server: &Object, metadata: &[&str], preserved: &[&str]) -> Vec<String> {
    let fields = server
        .keys()
        .map(String::as_str)
        .filter(|key| !metadata.contains(key) && !preserved.contains(key))
        .collect::<Vec<_>>();
    if fields.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "re-create these omitted settings in the target tool if needed: {}.",
            fields.join(", ")
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_header_and_bearer_environment_names_round_trip() {
        let original = json!({"type":"http", "url":"https://example.test/mcp", "headers": {
            "Authorization": "Bearer ${ACCESS_TOKEN}", "X-Service": "${SERVICE_NAME}", "X-Static": "Marketplace"}});
        let (codex, notices) = to_codex(original.as_object().unwrap()).unwrap();
        assert!(notices.is_empty());
        assert_eq!(codex["bearer_token_env_var"], "ACCESS_TOKEN");
        assert_eq!(codex["env_http_headers"]["X-Service"], "SERVICE_NAME");
        let (claude, notices) = to_claude(&codex).unwrap();
        assert!(notices.is_empty());
        assert_eq!(Value::Object(claude), original);
    }

    #[test]
    fn refuses_unsupported_mcp_transport_and_interpolation() {
        let sse = json!({"type":"sse", "url":"https://example.test/sse"});
        let variable_arg = json!({"command":"example", "args":["${ARG}"]});
        assert!(to_codex(sse.as_object().unwrap()).is_err());
        assert!(to_codex(variable_arg.as_object().unwrap()).is_err());
    }
}
