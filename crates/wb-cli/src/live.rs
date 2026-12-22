//! `wb run --live` (bench/HOST.md `[host.live]`, `[host.live-models]`): what the named origins and the Program's
//! models need of this machine, found before anything runs.

use std::collections::BTreeMap;
use wb_commands::Exit;
use wb_core::headless::{KeptWriter, Live, Page};
use wb_host::ask::{Fallback, ModelScope, model_scopes};
use wb_host::model::{Models, Row};
use wb_host::secrets::PersonSettings;
use wb_live::{Curl, Limits};

/// What the person asked to be performed.
pub struct Asked<'a> {
    pub origins: &'a [&'a str],
    /// `--live models`.
    pub models: bool,
    /// `--deny host.model`: no model is asked, so none needs a row.
    pub models_denied: bool,
    pub settings: Option<&'a str>,
    pub most: u32,
}

/// What performs `asked` for `page`'s run, and what to say before it starts: the exit code and why when something it
/// needs is missing.
pub fn live_of(page: &Page, asked: &Asked, keep: KeptWriter) -> Result<(Live, Vec<String>), (Exit, String)> {
    if !page.opened() {
        let why = "`--live`: the Program does not open; `wb check` or a run without `--live` says why";
        return Err((Exit::Target, why.to_string()));
    }
    let origins = asked.origins;
    let destinations = page.destinations();
    let scopes = wb_host::scopes(&destinations);
    for origin in origins {
        if !scopes.iter().any(|s| s.origin == *origin) {
            let mut has: Vec<&str> = scopes.iter().map(|s| s.origin.as_str()).collect();
            has.dedup();
            let has = if has.is_empty() {
                "none".to_string()
            } else {
                has.join(", ")
            };
            return Err((
                Exit::Target,
                format!("`--live {origin}`: the Program has no endpoint for it. Its origins: {has}"),
            ));
        }
    }
    let env = |name: &str| std::env::var_os(name);
    let file = asked.settings.map(std::path::Path::new);
    let PersonSettings {
        secrets: bindings,
        models,
    } = wb_live::load(file, &env).map_err(|why| (Exit::Target, why))?;
    let needs: Vec<wb_host::Scope> = scopes
        .into_iter()
        .filter(|s| origins.contains(&s.origin.as_str()))
        .collect();
    let value = |name: &str| std::env::var(name).ok();
    let mut secrets = wb_host::secrets::bind(&bindings, &needs, &value).map_err(|why| (Exit::Target, why))?;
    let mut notes = Vec::new();
    if asked.models && !asked.models_denied {
        let rows = reached(&model_scopes(&destinations), &models, &mut notes).map_err(|why| (Exit::Target, why))?;
        let rows: Vec<&Row> = rows.into_values().collect();
        secrets.extend(wb_host::secrets::bind_models(&bindings, &rows, &value).map_err(|why| (Exit::Target, why))?);
    }
    let withheld: Vec<String> = bindings.into_values().map(|b| b.env).collect();
    let curl = Curl::new(std::env::vars_os(), &withheld, Limits::default(), std::env::temp_dir());
    if !curl.present() {
        return Err((
            Exit::Env,
            "`--live` needs `curl` in an absolute folder of the PATH, and none ran".to_string(),
        ));
    }
    let live = Live {
        origins: origins.iter().map(|o| o.to_string()).collect(),
        models: asked.models.then_some(models),
        secrets,
        transport: Box::new(curl),
        keep,
        most: asked.most,
    };
    Ok((live, notes))
}

/// The rows the run's models can reach, by key: an error for a model that none of them can answer.
fn reached<'m>(
    scopes: &[ModelScope],
    models: &'m Models,
    notes: &mut Vec<String>,
) -> Result<BTreeMap<&'m str, &'m Row>, String> {
    if scopes.is_empty() {
        return Err("`--live models`: the Program has no `Model`".to_string());
    }
    let mut out = BTreeMap::new();
    for scope in scopes {
        let model = format!("`host.model {scope}`");
        if scope.search {
            return Err(format!(
                "`--live models` offers no search, and {model} searches: run without `--live models`, or take \
                 `search: true` out"
            ));
        }
        let tier = scope.tier.word();
        let prefer = scope.prefer.as_deref();
        let first = prefer.and_then(|name| models.get(name));
        let may_fall = prefer.is_none() || scope.fallback == Fallback::Tier;
        let second = models.get(tier).filter(|_| may_fall);
        if first.is_none() && second.is_none() {
            let (key, or) = match prefer {
                Some(name) if may_fall => (name, format!(" (or a row `{tier}`)")),
                Some(name) => (name, String::new()),
                None => (tier, String::new()),
            };
            return Err(format!(
                "the settings have no row for {model}: add `\"{key}\": {{\"api\": \"<chat or messages>\", \"url\": \
                 \"<base>\", \"model\": \"<the provider's name>\", \"secret\": \"<name>\"}}` under `models`{or}"
            ));
        }
        if let (Some(name), None) = (prefer, first) {
            let note = format!("the settings have no row `{name}`: an ask that prefers it goes to the row `{tier}`");
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        out.extend(first.into_iter().chain(second).map(|row| (row.key.as_str(), row)));
    }
    Ok(out)
}
