//! The rows of the person's settings `servers` (bench/HOST.md `[host.live-tools]`): where a server of tools is.

use crate::model::base_of;
use crate::secret_name_problem;
use crate::secrets::is_variable;
use crate::tool::server_name_problem;
use std::collections::BTreeMap;
use wb_base::Value;

/// One row, read and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerRow {
    /// A program run as a child, and the names of the person's variables it is given.
    Command { command: Vec<String>, env: Vec<String> },
    /// A server over HTTP, as written, with its origin and the name of the secret it is sent.
    Url {
        url: String,
        origin: String,
        secret: Option<String>,
    },
}

/// The rows, by the name a `Tool` says as its `server`.
pub type Servers = BTreeMap<String, ServerRow>;

/// What reads a row of one kind.
type Reader = fn(&Value) -> Result<ServerRow, String>;

/// `member` of `entry` as a list of strings.
fn strings(entry: &Value, member: &str) -> Option<Vec<String>> {
    let list = entry.get(member)?.as_array()?;
    list.iter().map(|v| v.as_str().map(str::to_string)).collect()
}

fn command_of(entry: &Value) -> Result<ServerRow, String> {
    let command = strings(entry, "command").filter(|c| c.first().is_some_and(|p| !p.is_empty()));
    let command = command.ok_or("`command` is a list of strings, the program first")?;
    let env = match entry.get("env") {
        None => Some(Vec::new()),
        Some(_) => strings(entry, "env").filter(|e| e.iter().all(|n| is_variable(n))),
    };
    let env = env.ok_or("`env` is a list of the names of environment variables, never their values")?;
    Ok(ServerRow::Command { command, env })
}

fn url_of(entry: &Value) -> Result<ServerRow, String> {
    let url = entry.get("url").and_then(Value::as_str).ok_or("`url` is a string")?;
    let (url, origin) = base_of(url).map_err(|why| format!("`url` is none: {why}"))?;
    let secret = match entry.get("secret") {
        None => None,
        Some(Value::String(s)) => Some(s.to_string()),
        Some(_) => return Err("`secret` is a string".to_string()),
    };
    if let Some(why) = secret.as_deref().and_then(secret_name_problem) {
        return Err(format!("`secret` is no name: {why}"));
    }
    Ok(ServerRow::Url {
        url: url.to_string(),
        origin: origin.to_string(),
        secret,
    })
}

fn row_of(entry: &Value) -> Result<ServerRow, String> {
    let Value::Object(o) = entry else {
        return Err("it is an object, `{\"command\": [...]}` or `{\"url\": …}`".to_string());
    };
    let (members, read): (&[&str], Reader) = match (entry.get("command").is_some(), entry.get("url").is_some()) {
        (true, false) => (&["command", "env"], command_of),
        (false, true) => (&["url", "secret"], url_of),
        _ => return Err("it has `command` or `url`, one of the two".to_string()),
    };
    if let Some((member, _)) = o.iter().find(|(k, _)| !members.contains(&k.as_str())) {
        return Err(format!(
            "it has no `{member}`: a row is `command` and `env`, or `url` and `secret`"
        ));
    }
    read(entry)
}

/// The rows of `servers`, the settings' member of that name.
pub(crate) fn servers_of(servers: &Value) -> Result<Servers, String> {
    let Value::Object(servers) = servers else {
        return Err("`servers` is an object, by the server's name".to_string());
    };
    servers
        .iter()
        .map(|(name, entry)| {
            if let Some(why) = server_name_problem(name) {
                return Err(format!("`servers` has a key that is no name: {why}"));
            }
            let row = row_of(entry).map_err(|why| format!("server `{name}`: {why}"))?;
            Ok((name.to_string(), row))
        })
        .collect()
}
