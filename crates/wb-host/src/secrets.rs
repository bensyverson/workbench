//! The person's settings and the rule that binds a secret to an origin (bench/HOST.md `[host.secret]`). Pure: the
//! file's text and the environment are given. No message repeats a value.

use crate::mcp::{ServerRow, Servers, servers_of};
use crate::model::{Models, Row, rows_of};
use crate::{Scope, origin_problem, secret_name_problem};
use std::collections::BTreeMap;
use wb_abi::schema::key_value;
use wb_base::{Value, parse};

/// A value's length: at least 8, so that the echo search does not match by chance.
const VALUE_BYTES: std::ops::RangeInclusive<usize> = key_value::MIN as usize..=key_value::MAX as usize;

/// A variable's name as a message may repeat it: not one with a lowercase letter, which may be a key pasted where the
/// name goes.
fn shown_variable(name: &str) -> Option<&str> {
    (!name.bytes().any(|b| b.is_ascii_lowercase())).then_some(name)
}

/// The variable of a secret's entry, in a message's words.
fn its_variable(name: &str) -> String {
    match shown_variable(name) {
        Some(name) => format!("the variable {name}"),
        None => "the variable its `env` names".to_string(),
    }
}

/// The variable `name`, entry `at` (from 0) of a server row's `env`, in a message's words.
pub fn row_variable(at: usize, name: &str) -> String {
    match shown_variable(name) {
        Some(name) => format!("the variable {name}"),
        None => format!("the variable of entry {} of `env`", at + 1),
    }
}

/// What the settings say of one secret: the one origin it may be sent to and the variable that holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub origin: String,
    pub env: String,
}

pub(crate) fn is_variable(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    name.bytes().next().is_some_and(|b| !b.is_ascii_digit()) && name.bytes().all(plain)
}

/// The person's settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersonSettings {
    pub secrets: BTreeMap<String, Binding>,
    pub models: Models,
    pub servers: Servers,
}

/// Reads the settings' text, `{"secrets": {…}, "models": {…}, "servers": {…}}`, whole: a key it does not know refuses it.
pub fn read_settings(text: &str) -> Result<PersonSettings, String> {
    let j = parse(text).map_err(|_| "it is not JSON".to_string())?;
    let Value::Object(top) = &j else {
        return Err("it is an object, `{\"secrets\": {...}, \"models\": {...}, \"servers\": {...}}`".to_string());
    };
    let known = |k: &str| matches!(k, "secrets" | "models" | "servers");
    if let Some((key, _)) = top.iter().find(|(k, _)| !known(k)) {
        return Err(format!("it has no `{key}`: only `secrets`, `models` and `servers`"));
    }
    Ok(PersonSettings {
        secrets: j.get("secrets").map(secrets_of).transpose()?.unwrap_or_default(),
        models: j.get("models").map(rows_of).transpose()?.unwrap_or_default(),
        servers: j.get("servers").map(servers_of).transpose()?.unwrap_or_default(),
    })
}

fn secrets_of(secrets: &Value) -> Result<BTreeMap<String, Binding>, String> {
    let Value::Object(secrets) = secrets else {
        return Err("`secrets` is an object, by the secret's name".to_string());
    };
    secrets
        .iter()
        .map(|(name, entry)| {
            if let Some(why) = secret_name_problem(name) {
                return Err(format!("`secrets` has a key that is no name: {why}"));
            }
            let binding = binding_of(entry).map_err(|why| format!("secret `{name}`: {why}"))?;
            Ok((name.clone(), binding))
        })
        .collect()
}

fn binding_of(entry: &Value) -> Result<Binding, String> {
    let Value::Object(o) = entry else {
        return Err("it is an object, `{\"origin\": …, \"env\": …}`".to_string());
    };
    if let Some((key, _)) = o.iter().find(|(k, _)| !matches!(k.as_str(), "origin" | "env")) {
        return Err(format!("it has no `{key}`: only `origin` and `env`"));
    }
    let text = |key: &str| {
        let value = entry.get(key).and_then(Value::as_str);
        value.ok_or_else(|| format!("it needs `{key}`, a string"))
    };
    let origin = text("origin")?;
    if let Some(why) = origin_problem(origin) {
        return Err(format!("`origin` is no origin: {why}"));
    }
    let env = text("env")?;
    if !is_variable(env) {
        return Err("`env` is the name of an environment variable (letters, digits and `_`), never the value".into());
    }
    Ok(Binding {
        origin: origin.to_string(),
        env: env.to_string(),
    })
}

/// The values a run holds, each with the origin it is bound to. `Debug` shows no value.
#[derive(Clone, Default)]
pub struct Secrets {
    held: Vec<Held>,
}

#[derive(Clone)]
struct Held {
    name: String,
    origin: String,
    value: String,
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.held.iter().map(|h| (&h.name, &h.origin)))
            .finish()
    }
}

impl Secrets {
    /// Holds what `other` holds too: a run's echo search covers every value it has.
    pub fn extend(&mut self, other: Secrets) {
        self.held.extend(other.held);
    }

    /// Holds `value` to be searched for, and to be sent nowhere.
    pub fn search_for(&mut self, value: String) {
        self.held.push(Held {
            name: String::new(),
            origin: String::new(),
            value,
        });
    }

    /// The value of `name`, for a request to `origin` alone.
    pub fn value_for(&self, name: &str, origin: &str) -> Option<&str> {
        let held = self.held.iter().find(|h| h.name == name && h.origin == origin);
        held.map(|h| h.value.as_str())
    }

    /// Whether `bytes` hold the value of any secret, as it is.
    pub fn found_in(&self, bytes: &[u8]) -> bool {
        self.held.iter().any(|h| holds(bytes, h.value.as_bytes()))
    }
}

fn holds(bytes: &[u8], value: &[u8]) -> bool {
    let Some((&first, _)) = value.split_first() else {
        return false;
    };
    let mut at = 0;
    while let Some(i) = bytes[at..].iter().position(|&b| b == first) {
        at += i;
        if bytes[at..].starts_with(value) {
            return true;
        }
        at += 1;
    }
    false
}

/// The values of the secrets the rows `rows` name, each bound to its row's origin, as [`bind`] does for endpoints.
pub fn bind_models(
    bindings: &BTreeMap<String, Binding>,
    rows: &[&Row],
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Secrets, String> {
    let mut out = Secrets::default();
    for row in rows {
        let Some(name) = &row.secret else { continue };
        let what = format!("settings row `{}`", row.key);
        out.held.push(row_secret(bindings, &what, name, &row.origin, env)?);
    }
    Ok(out)
}

/// The secret `name` that the row `what` of the settings sends to `origin`.
fn row_secret(
    bindings: &BTreeMap<String, Binding>,
    what: &str,
    name: &str,
    origin: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Held, String> {
    let Some(binding) = bindings.get(name) else {
        // the name is not repeated: it may be a key, pasted where its name goes
        let names: Vec<&str> = bindings.keys().map(String::as_str).collect();
        let has = if names.is_empty() {
            "none".to_string()
        } else {
            names.join(", ")
        };
        return Err(format!(
            "{what}: its `secret` is no name under `secrets` (there: {has}). Add `\"<name>\": {{\"origin\": \
             \"{origin}\", \"env\": \"<VARIABLE>\"}}` there, and write that name in the row"
        ));
    };
    if binding.origin != origin {
        return Err(format!(
            "{what} sends secret `{name}` to {origin}, and `secrets` gives it to another origin ({}): it is not \
             sent",
            its_variable(&binding.env)
        ));
    }
    held(name, binding, env).map_err(|why| format!("{what}: {why}"))
}

/// What the row `row` of the server `name` binds: the secrets the run then holds, and the variables a child is given,
/// by name and value. Each of those values is searched for in every answer.
pub fn bind_server(
    bindings: &BTreeMap<String, Binding>,
    name: &str,
    row: &ServerRow,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<(Secrets, Vec<(String, String)>), String> {
    let what = format!("settings server `{name}`");
    let mut secrets = Secrets::default();
    let mut given = Vec::new();
    match row {
        ServerRow::Url {
            origin,
            secret: Some(secret),
            ..
        } => secrets.held.push(row_secret(bindings, &what, secret, origin, env)?),
        ServerRow::Url { secret: None, .. } => {}
        ServerRow::Command { env: variables, .. } => {
            for (at, variable) in variables.iter().enumerate() {
                let value = usable(env(variable)).ok_or_else(|| {
                    let which = row_variable(at, variable);
                    format!("{what}: {which} is not set to {}", a_value())
                })?;
                secrets.search_for(value.clone());
                given.push((variable.clone(), value));
            }
        }
    }
    Ok((secrets, given))
}

/// What a variable's value must be.
fn a_value() -> String {
    format!(
        "a value of {} to {} visible ASCII characters",
        VALUE_BYTES.start(),
        VALUE_BYTES.end()
    )
}

fn usable(value: Option<String>) -> Option<String> {
    value.filter(|v| VALUE_BYTES.contains(&v.len()) && v.bytes().all(|b| b.is_ascii_graphic()))
}

/// The value of `binding`'s variable, if it holds a usable one.
fn held(name: &str, binding: &Binding, env: &dyn Fn(&str) -> Option<String>) -> Result<Held, String> {
    let (origin, variable) = (&binding.origin, &binding.env);
    let value = usable(env(variable)).ok_or_else(|| {
        format!(
            "secret `{name}` for {origin}: {} is not set to {}",
            its_variable(variable),
            a_value()
        )
    })?;
    Ok(Held {
        name: name.to_string(),
        origin: origin.clone(),
        value,
    })
}

/// The values of the secrets `needs` names, each bound to the origin that needs it: an error when the settings give a
/// secret no entry for that origin, or its variable holds no usable value. `env` answers a variable's value.
pub fn bind(
    bindings: &BTreeMap<String, Binding>,
    needs: &[Scope],
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Secrets, String> {
    let mut out = Secrets::default();
    for scope in needs {
        let Some(name) = &scope.secret else { continue };
        let origin = &scope.origin;
        let Some(binding) = bindings.get(name) else {
            return Err(format!(
                "the settings give secret `{name}` no entry, and {origin} is sent it: add `\"{name}\": {{\"origin\": \
                 \"{origin}\", \"env\": \"<VARIABLE>\"}}` under `secrets`"
            ));
        };
        if binding.origin != *origin {
            return Err(format!(
                "the Program sends secret `{name}` to {origin}, and the settings give it to another origin ({}): it \
                 is not sent",
                its_variable(&binding.env)
            ));
        }
        out.held.push(held(name, binding, env)?);
    }
    Ok(out)
}
