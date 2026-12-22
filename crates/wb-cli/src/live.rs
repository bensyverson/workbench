//! `wb run --live` (bench/HOST.md `[host.live]`): what the named origins need of this machine, found before anything
//! runs.

use wb_commands::Exit;
use wb_core::headless::{KeptWriter, Live, Page};
use wb_live::{Curl, Limits};

/// What performs `origins`' fetches for `page`'s run: the exit code and why when something it needs is missing.
pub fn live_of(
    page: &Page,
    origins: &[&str],
    settings: Option<&str>,
    keep: KeptWriter,
    most: u32,
) -> Result<Live, (Exit, String)> {
    let scopes = wb_host::scopes(&page.destinations());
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
    let bindings = wb_live::load(settings.map(std::path::Path::new), &env).map_err(|why| (Exit::Target, why))?;
    let needs: Vec<wb_host::Scope> = scopes
        .into_iter()
        .filter(|s| origins.contains(&s.origin.as_str()))
        .collect();
    let secrets = wb_host::secrets::bind(&bindings, &needs, &|name| std::env::var(name).ok())
        .map_err(|why| (Exit::Target, why))?;
    let withheld: Vec<String> = bindings.into_values().map(|b| b.env).collect();
    let curl = Curl::new(std::env::vars_os(), &withheld, Limits::default(), std::env::temp_dir());
    if !curl.present() {
        return Err((
            Exit::Env,
            "`--live` needs `curl` in an absolute folder of the PATH, and none ran".to_string(),
        ));
    }
    Ok(Live {
        origins: origins.iter().map(|o| o.to_string()).collect(),
        secrets,
        transport: Box::new(curl),
        keep,
        most,
    })
}
