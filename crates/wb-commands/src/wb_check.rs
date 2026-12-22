//! `wb check`: a workbench file's composition check. The file is checked, built (every part), and
//! each workbench composed by `wb-workbench`; this prints its findings as `wb bench check` does.

use crate::bench::diagnostic_rows;
use crate::bench::{diagnostics_json, plural};
use crate::bench_build::problem_json;
use crate::help;
use crate::wb_args::{Verb, parse};
use crate::wb_file::{Pick, compose_file, file_warnings, finding_rows, load};
use crate::wb_views::render_findings;
use crate::{Exit, Host, Output};
use wb_base::{Severity, Value, canonical};
use wb_run::Composed;

/// One line saying what a composed workbench holds.
fn summary(r: &Composed) -> String {
    format!(
        "{}, {}, {}, {}",
        plural(r.parts.len(), "part"),
        plural(r.wires.len(), "wire"),
        plural(r.params.len(), "param"),
        plural(r.edges.len(), "edge"),
    )
}

pub(crate) fn check_verb(args: &[&str], host: &dyn Host) -> Output {
    let a = match parse(Verb::Check, args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    if a.help {
        return Output::ok(help::wb_check_help());
    }
    let file = a.file.unwrap_or_default();
    let loaded = match load(Verb::Check, file, a.json, host) {
        Ok(l) => l,
        Err(o) => return o,
    };
    let composed = match compose_file(Verb::Check, file, &loaded, Pick::NamedOrAll(a.workbench), a.json, host) {
        Ok(c) => c,
        Err(o) => return o,
    };
    let c = &loaded.checked;
    let (mut rows, mut errors, mut warnings) = (String::new(), 0, 0);
    // What a fetch may reach, and the constant no place would call (`[host.endpoint]`): both are the file's, so
    // judged once. A refused value is not repeated: it may hold a credential.
    if let Some(why) = &composed.refused {
        rows.push_str(&format!("{file} error {why}\n"));
        errors += 1;
    }
    let reach = wb_host::scopes(&composed.destinations);
    let models = wb_host::ask::model_scopes(&composed.destinations);
    let tools = wb_host::tool::tool_scopes(&composed.destinations);
    let reached = wb_host::scope_texts(&composed.destinations);
    let mut scopes: Vec<(String, Value)> = Vec::new();
    // What each workbench uses that some place cannot perform.
    let mut places: Vec<(String, Value)> = Vec::new();
    let mut diagnostics: Vec<Value> = Vec::new();
    let mut lines = String::new();
    // What each workbench uses of its place (`[host.by-use]`): the union of its parts', found from the checked file.
    let mut uses: Vec<(String, Value)> = Vec::new();
    // What each workbench asks of its target (`needs:`), the profile check's findings, each shown once.
    let mut needs: Vec<(String, Value)> = Vec::new();
    // Each part's figures on each `--target` profile with limits (memory, stack), by workbench.
    let mut limits: Vec<(String, Value)> = Vec::new();
    let mut shown: Vec<(String, u32, wb_base::Span)> = Vec::new();
    // The checker's own warnings belong to the file: shown once, with the first workbench's rows.
    let own = file_warnings(c);
    if let Value::Array(ds) = diagnostics_json(c, host, &loaded.text, &own) {
        diagnostics.extend(ds);
    }
    // The `gpu` slot check is the file's, not a part's: its findings are listed once, with the file's own.
    let gpu = crate::gpu_check::gpu_findings(c);
    if !gpu.is_empty() {
        rows.push_str(&diagnostic_rows(c, host, &loaded.text, &gpu));
        errors += gpu.len();
        if let Value::Array(ds) = diagnostics_json(c, host, &loaded.text, &gpu) {
            diagnostics.extend(ds);
        }
    }
    for (i, (name, composition)) in composed.workbenches.iter().enumerate() {
        // The build's warnings belong to the file: shown once, before the first workbench's rows.
        let (build, own): (&[_], &[_]) = if i == 0 { (&composed.warnings, &own) } else { (&[], &[]) };
        let (r, e, w) = finding_rows(c, host, &loaded.text, composition, build, own);
        rows.push_str(&r);
        errors += e;
        warnings += w;
        if let Value::Array(ds) = diagnostics_json(c, host, &loaded.text, &composition.diagnostics) {
            diagnostics.extend(ds.into_iter().map(|mut d| {
                if let Value::Object(o) = &mut d {
                    o.insert("workbench".to_string(), Value::string(name.clone()));
                }
                d
            }));
        }
        if let Some(r) = &composition.record {
            // What the checker could not know of each part's views (`[render.check]`), under the view's own file.
            let views = render_findings(c, r);
            rows.push_str(&diagnostic_rows(c, host, &loaded.text, &views));
            let warns = views
                .iter()
                .filter(|d| d.diagnostic.severity == Severity::Warning)
                .count();
            errors += views.len() - warns;
            warnings += warns;
            if let Value::Array(ds) = diagnostics_json(c, host, &loaded.text, &views) {
                diagnostics.extend(ds.into_iter().map(|mut d| {
                    if let Value::Object(o) = &mut d {
                        o.insert("workbench".to_string(), Value::string(name.clone()));
                    }
                    d
                }));
            }
            lines.push_str(&format!("checked {file}: workbench {name}: {}\n", summary(r)));
            let set = wb_host::uses_of_parts(c, r.parts.iter().map(|p| p.name.as_str()));
            lines.push_str(&set.uses_line_scoped(&reached));
            lines.push('\n');
            let refused = wb_host::places(&set, &composed.destinations);
            for line in refused.lines() {
                lines.push_str(&line);
                lines.push('\n');
            }
            if refused != wb_host::Places::default() {
                places.push((name.clone(), places_json(&refused)));
            }
            // The profile check over what the parts run: findings once each, then the `needs:` line.
            let part_names: Vec<&str> = r.parts.iter().map(|p| p.name.as_str()).collect();
            let t = crate::target_check::check_parts(c, host, &part_names, &a.targets);
            let fresh: Vec<_> = t
                .diagnostics
                .iter()
                .filter(|d| {
                    let key = (
                        d.diagnostic.code.clone() + &d.diagnostic.message,
                        d.file.0,
                        d.diagnostic.range,
                    );
                    let new = !shown.contains(&key);
                    if new {
                        shown.push(key);
                    }
                    new
                })
                .cloned()
                .collect();
            rows.push_str(&diagnostic_rows(c, host, &loaded.text, &fresh));
            let warns = fresh
                .iter()
                .filter(|d| d.diagnostic.severity == Severity::Warning)
                .count();
            errors += fresh.len() - warns;
            warnings += warns;
            if let Value::Array(ds) = diagnostics_json(c, host, &loaded.text, &fresh) {
                diagnostics.extend(ds.into_iter().map(|mut d| {
                    if let Value::Object(o) = &mut d {
                        o.insert("workbench".to_string(), Value::string(name.clone()));
                    }
                    d
                }));
            }
            lines.push_str(&t.needs_line());
            lines.push('\n');
            for f in &t.figures {
                lines.push_str(&f.line());
                lines.push('\n');
            }
            if !t.figures.is_empty() {
                limits.push((name.clone(), Value::Array(t.figures.iter().map(|f| f.json()).collect())));
            }
            // Unknown needs (a part's hooks did not lower) are `null`, not an empty list: []
            // would say the workbench needs nothing.
            let needs_value = match &t.needs {
                Ok(ns) => Value::Array(ns.iter().map(|n| Value::string(n.name())).collect()),
                Err(_) => Value::Null,
            };
            needs.push((name.clone(), needs_value));
            let mut own = Vec::new();
            if set.contains(wb_host::Capability::NetCall) {
                let list = reach.iter().map(scope_json).collect();
                own.push((wb_host::Capability::NetCall.id(), Value::Array(list)));
            }
            if set.contains(wb_host::Capability::Model) {
                let list = models.iter().map(model_json).collect();
                own.push((wb_host::Capability::Model.id(), Value::Array(list)));
            }
            if set.contains(wb_host::Capability::Tool) {
                let list = tools.iter().map(tool_json).collect();
                own.push((wb_host::Capability::Tool.id(), Value::Array(list)));
            }
            if !own.is_empty() {
                scopes.push((name.clone(), Value::object(own)));
            }
            uses.push((
                name.clone(),
                Value::Array(set.iter().map(|k| Value::string(k.id())).collect()),
            ));
        }
    }
    warnings += composed.warnings.len();
    // The book beside the file, resolved against the checked workbench: its findings count with the composition's.
    let book = crate::book_check::check(file, c, host, true, None);
    if let Some(b) = &book {
        rows.push_str(&b.rows);
        errors += b.errors;
        warnings += b.warnings;
    }
    let ok = errors == 0;
    let exit = if ok { Exit::Ok } else { Exit::No };
    if a.json {
        let problems = composed
            .warnings
            .iter()
            .map(|p| problem_json(c, host, &loaded.text, p))
            .collect();
        let names = composed.workbenches.iter().map(|(n, _)| Value::string(n.clone()));
        let mut doc = Value::object([
            ("ok", Value::Bool(ok)),
            ("workbenches", Value::Array(names.collect())),
            ("diagnostics", Value::Array(diagnostics)),
            ("problems", Value::Array(problems)),
            ("uses", Value::object(uses)),
            ("needs", Value::object(needs)),
            ("limits", Value::object(limits)),
        ]);
        if let (Value::Object(o), false) = (&mut doc, scopes.is_empty()) {
            o.insert("scopes".to_string(), Value::object(scopes));
        }
        if let (Value::Object(o), false) = (&mut doc, places.is_empty()) {
            o.insert("places".to_string(), Value::object(places));
        }
        return Output {
            stdout: crate::book_check::with_book_json(canonical(&doc) + "\n", book.as_ref()),
            stderr: String::new(),
            exit,
        };
    }
    // Each workbench that composed says so, whatever another one did.
    let mut s = rows;
    s.push_str(&lines);
    if ok {
        if warnings > 0 {
            s.push_str(&format!("{} in {file}\n", plural(warnings, "warning")));
        }
    } else {
        s.push_str(&format!("{} in {file}", plural(errors, "finding")));
        if warnings > 0 {
            s.push_str(&format!(", {}", plural(warnings, "warning")));
        }
        s.push('\n');
    }
    let stderr = if ok {
        String::new()
    } else {
        format!(
            "`{file}` does not compose. Fix the findings above (each names its step); `wb check {file}` runs the same check again.\n"
        )
    };
    Output {
        stdout: s,
        stderr,
        exit,
    }
}

/// A workbench's `places` in `--json`: the places that refuse something, and no other.
fn places_json(p: &wb_host::Places) -> Value {
    let lists = [
        ("page", &p.page),
        ("artifact", &p.artifact),
        ("live", &p.live),
        ("artifactModel", &p.artifact_model),
    ];
    Value::object(
        lists
            .into_iter()
            .filter(|(_, names)| !names.is_empty())
            .map(|(key, names)| (key, Value::Array(names.iter().cloned().map(Value::string).collect()))),
    )
}

/// A model in `--json`'s `scopes`.
fn model_json(m: &wb_host::ask::ModelScope) -> Value {
    let mut fields = vec![
        ("tier", Value::string(m.tier.word())),
        ("search", Value::Bool(m.search)),
    ];
    if let Some(name) = &m.prefer {
        fields.push(("prefer", Value::string(name.clone())));
        fields.push(("fallback", Value::string(m.fallback.word())));
    }
    if !m.limit.is_none() {
        fields.push(("limit", m.limit.to_json()));
    }
    Value::object(fields)
}

/// A tool in `--json`'s `scopes`.
fn tool_json(t: &wb_host::tool::ToolScope) -> Value {
    let mut fields = vec![
        ("server", Value::string(t.server.clone())),
        ("tool", Value::string(t.name.clone())),
        ("effect", Value::string(t.effect.word())),
    ];
    if !t.limit.is_none() {
        fields.push(("limit", t.limit.to_json()));
    }
    Value::object(fields)
}

/// A scope in `--json`: the origin alone, or with the secret it is sent and its limit.
fn scope_json(s: &wb_host::Scope) -> Value {
    if s.secret.is_none() && s.limit.is_none() {
        return Value::string(s.origin.clone());
    }
    let mut fields = vec![("origin", Value::string(s.origin.clone()))];
    if let Some(secret) = &s.secret {
        fields.push(("secret", Value::string(secret.clone())));
    }
    if !s.limit.is_none() {
        fields.push(("limit", s.limit.to_json()));
    }
    if let Some(header) = &s.header {
        fields.push(("header", Value::string(header.clone())));
    }
    Value::object(fields)
}
