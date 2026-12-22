//! `wb run --live` (bench/HOST.md `[host.live]`, `[host.live-models]`, `[host.live-tools]`): what the named origins,
//! the Program's models and the named servers need of this machine, found before anything runs.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::time::Instant;
use wb_commands::Exit;
use wb_core::headless::{KeptWriter, Live, Page};
use wb_host::ask::{Fallback, ModelScope, model_scopes};
use wb_host::caller::ToolServer;
use wb_host::mcp::{self, OpenError, Remote, RemoteRow, ServerRow, Servers};
use wb_host::model::{Models, Row};
use wb_host::secrets::{PersonSettings, Secrets};
use wb_host::tool::ToolScope;
use wb_live::{Curl, Limits, Local, Spawn, every_server_is_given};

/// What the person asked to be performed.
pub struct Asked<'a> {
    pub origins: &'a [&'a str],
    /// `--live models`.
    pub models: bool,
    /// `--deny host.model`: no model is asked, so none needs a row.
    pub models_denied: bool,
    /// `--live server:<name>`'s names.
    pub servers: &'a [&'a str],
    /// `--deny host.tool`: no server is started, so none needs a row.
    pub tools_denied: bool,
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
        servers,
    } = wb_live::load(file, &env).map_err(|why| (Exit::Target, why))?;
    let needs: Vec<wb_host::Scope> = scopes
        .into_iter()
        .filter(|s| origins.contains(&s.origin.as_str()))
        .collect();
    let tools = wb_host::tool::tool_scopes(&destinations);
    // every row is found before anything is bound or started
    let named = match asked.tools_denied {
        true => Vec::new(),
        false => rows_named(asked.servers, &tools, &servers).map_err(|why| (Exit::Target, why))?,
    };
    let value = |name: &str| std::env::var(name).ok();
    let mut secrets = wb_host::secrets::bind(&bindings, &needs, &value).map_err(|why| (Exit::Target, why))?;
    let mut notes = Vec::new();
    if asked.models && !asked.models_denied {
        let rows = reached(&model_scopes(&destinations), &models, &mut notes).map_err(|why| (Exit::Target, why))?;
        let rows: Vec<&Row> = rows.into_values().collect();
        secrets.extend(wb_host::secrets::bind_models(&bindings, &rows, &value).map_err(|why| (Exit::Target, why))?);
    }
    let mut bound = Vec::new();
    for (name, row) in named {
        let (held, given) =
            wb_host::secrets::bind_server(&bindings, name, row, &value).map_err(|why| (Exit::Target, why))?;
        secrets.extend(held);
        bound.push((name, row, given));
    }
    let withheld: Vec<String> = bindings.into_values().map(|b| b.env).collect();
    let curl = || Curl::new(std::env::vars_os(), &withheld, Limits::default(), std::env::temp_dir());
    let transport = curl();
    let remote = bound.iter().any(|(_, row, _)| matches!(row, ServerRow::Url { .. }));
    // local servers alone ask nothing of the network
    let needs_curl = !origins.is_empty() || asked.models || remote;
    if needs_curl && !transport.present() {
        return Err((
            Exit::Env,
            "`--live` needs `curl` in an absolute folder of the PATH, and none ran".to_string(),
        ));
    }
    // and no server is given a variable that another server's row names, but what every server is given anyway
    let theirs = servers.values().flat_map(|row| match row {
        ServerRow::Command { env, .. } => env.as_slice(),
        ServerRow::Url { .. } => &[],
    });
    let theirs = theirs.filter(|name| !every_server_is_given(name));
    let not_passed: Vec<String> = withheld.iter().chain(theirs).cloned().collect();
    let mut opened: BTreeMap<String, Box<dyn ToolServer>> = BTreeMap::new();
    // a server opened before one that fails is dropped with `opened`, which ends it
    for (name, row, given) in bound {
        let server = open(name, row, &given, Box::new(curl()), &secrets, &not_passed)?;
        listed(name, server.as_ref(), &tools).map_err(|why| (Exit::Target, why))?;
        opened.insert(name.to_string(), server);
    }
    let live = Live {
        origins: origins.iter().map(|o| o.to_string()).collect(),
        models: asked.models.then_some(models),
        secrets,
        servers: opened,
        transport: Box::new(transport),
        keep,
        most: asked.most,
    };
    Ok((live, notes))
}

/// `names` as one list, or `none`.
fn list<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let mut names: Vec<String> = names.into_iter().map(wb_host::line).collect();
    names.dedup();
    if names.is_empty() {
        return "none".to_string();
    }
    names.join(", ")
}

/// The settings' row of each server `names`, each one the Program has a `Tool` of.
fn rows_named<'a>(
    names: &[&'a str],
    tools: &[ToolScope],
    servers: &'a Servers,
) -> Result<Vec<(&'a str, &'a ServerRow)>, String> {
    names
        .iter()
        .map(|&name| {
            let flag = format!("`--live server:{}`", wb_host::line(name));
            if !tools.iter().any(|t| t.server == name) {
                let has = list(tools.iter().map(|t| t.server.as_str()));
                return Err(format!("{flag}: the Program has no `Tool` of it. Its servers: {has}"));
            }
            let (key, row) = servers.get_key_value(name).ok_or_else(|| {
                let name = wb_host::line(name);
                format!(
                    "{flag}: the settings have no server `{name}`: add `\"{name}\": {{\"command\": [\"<program>\", \
                     \"<argument>\"], \"env\": [\"<VARIABLE>\"]}}` or `\"{name}\": {{\"url\": \
                     \"https://<host>/<path>\", \"secret\": \"<name>\"}}` under `servers`"
                )
            })?;
            Ok((key.as_str(), row))
        })
        .collect()
}

/// The server of `row`, started or reached, its tools listed.
fn open(
    name: &str,
    row: &ServerRow,
    env: &[(String, String)],
    transport: Box<Curl>,
    secrets: &Secrets,
    withheld: &[String],
) -> Result<Box<dyn ToolServer>, (Exit, String)> {
    let refused = |e: OpenError| match e {
        OpenError::Binds(why) => (Exit::Target, why),
        OpenError::Server(why) => (Exit::Env, why),
    };
    let limits = mcp::Limits::default();
    Ok(match row {
        ServerRow::Command { command, .. } => {
            let vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
            let spawn = Spawn {
                name,
                command,
                env,
                vars,
                withheld,
                secrets: secrets.clone(),
                limits,
            };
            Box::new(Local::open(spawn).map_err(refused)?)
        }
        ServerRow::Url { url, origin, secret } => {
            let row = RemoteRow {
                name,
                url,
                origin,
                secret: secret.as_deref(),
            };
            let start = Instant::now();
            let remote = Remote::open(row, transport, secrets.clone(), limits, &|| start.elapsed());
            Box::new(remote.map_err(refused)?)
        }
    })
}

/// That `server` lists every tool of it that the Program has.
fn listed(name: &str, server: &dyn ToolServer, tools: &[ToolScope]) -> Result<(), String> {
    let missing = tools
        .iter()
        .filter(|t| t.server == name)
        .find(|t| server.listing(&t.name).is_none());
    match missing {
        None => Ok(()),
        Some(tool) => Err(format!(
            "`--live server:{}`: it does not list `{}`, which the Program calls. It lists: {}",
            wb_host::line(name),
            tool.name,
            list(server.names())
        )),
    }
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
