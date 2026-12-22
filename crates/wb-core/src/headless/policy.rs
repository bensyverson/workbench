//! `wb run --policy <file>` (bench/HOST.md `[host.policy]`): the writes a place with nobody to ask allows. Without a
//! file, the responses stand for the person too.

use wb_base::{Value, parse};
use wb_host::{Destination, origin_problem};

/// The methods a `Fetch` has (bench/packages/host, `Method`).
const METHODS: [&str; 6] = ["get", "head", "post", "put", "patch", "delete"];

/// One write that may be performed.
#[derive(Clone, Debug)]
enum Allow {
    /// An origin, and a method and a path where the row names them.
    Fetch {
        to: String,
        method: Option<String>,
        path: Option<String>,
    },
    /// A tool of a server. Its input is not matched.
    Invoke { server: String, tool: String },
}

#[derive(Clone, Debug)]
pub(crate) struct Policy {
    allow: Vec<Allow>,
}

impl Policy {
    /// Reads `text`, `{"allow": [<row>, …]}`, whole: a key it does not know refuses it, so that no narrowing is lost
    /// to a spelling.
    pub(crate) fn read(text: &str) -> Result<Policy, String> {
        let j = parse(text).map_err(|_| "it is not JSON".to_string())?;
        let Value::Object(top) = &j else {
            return Err("it is an object, `{\"allow\": [...]}`".to_string());
        };
        if let Some((key, _)) = top.iter().find(|(k, _)| *k != "allow") {
            return Err(format!("it has no `{key}`: only `allow`"));
        }
        let rows = j
            .get("allow")
            .and_then(Value::as_array)
            .ok_or("`allow` is an array of rows")?;
        let allow = rows
            .iter()
            .enumerate()
            .map(|(i, r)| row(r).map_err(|e| format!("row {}: {e}", i + 1)))
            .collect::<Result<_, _>>()?;
        Ok(Policy { allow })
    }

    /// Whether a row allows the write `request`, a `Fetch` or an `Invoke` as the log writes it. The query, the
    /// headers, the body and the input are not matched.
    pub(crate) fn allows(&self, request: &Value) -> bool {
        let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_string();
        let to = request.get("to").unwrap_or(&Value::Null);
        match Destination::of(to) {
            Some(Destination::Endpoint) => {
                let origin = text(to.get("origin"));
                let (method, path) = (text(request.get("method")), text(request.get("path")));
                self.allow.iter().any(|a| match a {
                    Allow::Fetch { to, method: m, path: p } => {
                        *to == origin
                            && m.as_ref().is_none_or(|m| *m == method)
                            && p.as_ref().is_none_or(|p| *p == path)
                    }
                    Allow::Invoke { .. } => false,
                })
            }
            Some(Destination::Tool) => {
                let (server, name) = (text(to.get("server")), text(to.get("name")));
                self.allow
                    .iter()
                    .any(|a| matches!(a, Allow::Invoke { server: s, tool: t } if *s == server && *t == name))
            }
            // no write goes to a model, and nothing else is known
            Some(Destination::Model) | None => false,
        }
    }
}

fn row(r: &Value) -> Result<Allow, String> {
    let Value::Object(o) = r else {
        return Err("a row is an object".to_string());
    };
    let invoke = match o.get("request").and_then(Value::as_str) {
        Some("fetch") => false,
        Some("invoke") => true,
        _ => return Err("`request` is \"fetch\" or \"invoke\"".to_string()),
    };
    let keys: &[&str] = if invoke {
        &["request", "server", "tool"]
    } else {
        &["request", "to", "method", "path"]
    };
    if let Some((key, _)) = o.iter().find(|(k, _)| !keys.contains(&k.as_str())) {
        return Err(format!("a row has no `{key}`"));
    }
    let text = |key: &str| match o.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.to_string())),
        Some(_) => Err(format!("`{key}` is a string")),
    };
    if invoke {
        let both = "an invoke row needs `server` and `tool`";
        let server = text("server")?.ok_or(both)?;
        let tool = text("tool")?.ok_or(both)?;
        return Ok(Allow::Invoke { server, tool });
    }
    let to = text("to")?.ok_or("a row needs `to`, an origin")?;
    if let Some(why) = origin_problem(&to) {
        return Err(format!("`to` is no origin: {why}"));
    }
    let method = text("method")?;
    if method.as_deref().is_some_and(|m| !METHODS.contains(&m)) {
        return Err(format!("`method` is one of {}", METHODS.join(", ")));
    }
    let path = text("path")?;
    if path.as_deref().is_some_and(|p| !p.starts_with('/')) {
        return Err("`path` starts with `/`".to_string());
    }
    Ok(Allow::Fetch { to, method, path })
}
