//! The rows of the person's settings `models` (bench/HOST.md `[host.live]`): where a model is served.

use super::{Format, chat, messages};
use crate::ask::Tier;
use crate::{origin_problem, secret_name_problem};
use std::collections::BTreeMap;
use wb_base::Value;

/// Which of the two request formats a row's server speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Api {
    /// Chat Completions.
    Chat,
    /// Anthropic's Messages.
    Messages,
}

impl Api {
    pub(super) fn format(self) -> &'static dyn Format {
        match self {
            Api::Chat => &chat::Chat,
            Api::Messages => &messages::Messages,
        }
    }
}

/// One row, read and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its key: a tier's word, or a name a Program prefers.
    pub key: String,
    pub api: Api,
    /// The base, with no trailing `/`.
    pub url: String,
    /// `url`'s origin: the only one the row's secret is sent to.
    pub origin: String,
    /// The provider's name for the model.
    pub model: String,
    pub secret: Option<String>,
}

pub type Models = BTreeMap<String, Row>;

/// The longest name of a model.
const LONGEST_NAME: usize = 200;

/// The keys a tier's row has.
const TIERS: [Tier; 3] = [Tier::Fast, Tier::Balanced, Tier::Best];

/// The members of a row.
const MEMBERS: [&str; 4] = ["api", "url", "model", "secret"];

/// Whether `name` is a model's name: 1 to 200 visible ASCII characters.
pub fn is_model_name(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_graphic())
}

/// `url` as a base and its origin, if a path can be added to it.
fn base_of(url: &str) -> Result<(&str, &str), &'static str> {
    let authority = url.find("://").map_or(url.len(), |at| at + 3);
    let path = url[authority..].find('/').map_or(url.len(), |at| authority + at);
    let (origin, rest) = url.split_at(path);
    if let Some(why) = origin_problem(origin) {
        return Err(why);
    }
    if !rest.bytes().all(|b| b.is_ascii_graphic() && !b"?#\\".contains(&b)) {
        return Err("its path is visible ASCII, with no `?`, `#` or `\\`");
    }
    Ok((url.trim_end_matches('/'), origin))
}

fn row_of(key: &str, entry: &Value) -> Result<Row, String> {
    let Value::Object(o) = entry else {
        return Err("it is an object, `{\"api\": …, \"url\": …}`".to_string());
    };
    if let Some((member, _)) = o.iter().find(|(k, _)| !MEMBERS.contains(&k.as_str())) {
        return Err(format!("it has no `{member}`: only `api`, `url`, `model` and `secret`"));
    }
    let text = |member: &str| match entry.get(member) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("`{member}` is a string")),
    };
    let needed = |member: &str| text(member)?.ok_or_else(|| format!("it needs `{member}`, a string"));
    let api = match needed("api")? {
        "chat" => Api::Chat,
        "messages" => Api::Messages,
        _ => return Err("`api` is `chat` or `messages`".to_string()),
    };
    let (url, origin) = base_of(needed("url")?).map_err(|why| format!("`url` is no base: {why}"))?;
    let model = match text("model")? {
        Some(model) if is_model_name(model) => model,
        Some(_) => {
            return Err(format!(
                "`model` is the provider's name for it, 1 to {LONGEST_NAME} visible ASCII characters"
            ));
        }
        None if TIERS.iter().any(|t| t.word() == key) => {
            return Err("it needs `model`, the provider's name for it: a tier's word is none".to_string());
        }
        None => key,
    };
    let secret = text("secret")?;
    if let Some(why) = secret.and_then(secret_name_problem) {
        return Err(format!("`secret` is no name: {why}"));
    }
    Ok(Row {
        key: key.to_string(),
        api,
        url: url.to_string(),
        origin: origin.to_string(),
        model: model.to_string(),
        secret: secret.map(str::to_string),
    })
}

/// The rows of `models`, the settings' member of that name.
pub(crate) fn rows_of(models: &Value) -> Result<Models, String> {
    let Value::Object(models) = models else {
        return Err("`models` is an object, by a tier's word or a model's name".to_string());
    };
    models
        .iter()
        .map(|(key, entry)| {
            if !is_model_name(key) {
                return Err(format!(
                    "`models` has a key that is no name: a tier's word, or 1 to {LONGEST_NAME} visible ASCII characters"
                ));
            }
            let row = row_of(key, entry).map_err(|why| format!("model `{key}`: {why}"))?;
            Ok((key.clone(), row))
        })
        .collect()
}
