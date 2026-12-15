//! `wb check`'s target profiles: what a workbench's parts ask of their target (the `needs:` line) and the profile check over
//! what each part's Program runs, for the profiles `--target` names and for those a package's manifest promises
//! (`targets`). The check is `bench_ir::check_hooks`; this finds the Programs, their hooks and their packages' promises.
//!
//! What a Program runs is the hooks the engines lower: `clock`, `init`, `step` and `text`, and everything they call. Its
//! views are UI, and its `check` and `describe` run at build time on the host that builds it, so none of them count.
//! A promise covers the Programs of the workbench that use the promising package's language: a generic function cannot
//! be lowered without a caller, so a library function no Program reaches is not checked.

use crate::Host;
use bench_check::{Checked, FileDiagnostic};
use bench_ir::profile::LimitKind;
use bench_ir::{Need, Profile, ProfileFinding, Severity, SrcSpan};
use std::collections::BTreeSet;
use wb_base::{Applicability, Diagnostic, Value};

/// The hooks a run calls, in the order the run calls them.
const RUN_HOOKS: [&str; 4] = ["clock", "init", "step", "text"];

/// What the parts of one workbench ask of their target, and what the profiles say of it.
pub(crate) struct Targets {
    /// The union of the parts' needs; `None` when a part's hooks did not lower, with the reason.
    pub(crate) needs: Result<Vec<Need>, String>,
    pub(crate) diagnostics: Vec<FileDiagnostic>,
    /// One per part and profile that states limits, in the order checked.
    pub(crate) figures: Vec<Figures>,
}

/// A part's quantities on one profile with limits: the memory its run needs at least against the
/// profile's memory limit, and the stack it takes at the depth budget.
pub(crate) struct Figures {
    profile: &'static Profile,
    part: String,
    /// The bytes of linear memory the run needs at least (`bench_lir::footprint`), or why it is unknown.
    memory: Result<u64, String>,
    depth: u32,
}

impl Figures {
    /// `target esp32-c3, part logger: memory at least 9184 of 155648 bytes, stack about 6240 of 32768 bytes at depth 372`.
    pub(crate) fn line(&self) -> String {
        let limits = &self.profile.limits;
        let mut s = format!("target {}, part {}: ", self.profile.name, self.part);
        match &self.memory {
            Ok(n) => s.push_str(&format!("memory at least {n}")),
            Err(why) => s.push_str(&format!("memory unknown ({why})")),
        }
        if let Some(m) = limits.memory {
            let hard = if m.kind == LimitKind::Hard { "" } else { ", a report" };
            s.push_str(&format!(" of {} bytes{hard}", m.bytes));
        } else if self.memory.is_ok() {
            s.push_str(" bytes");
        }
        if let Some(st) = limits.stack {
            s.push_str(&format!(
                ", stack about {} of {} bytes at depth {}",
                st.bytes_at(self.depth),
                st.limit.bytes,
                self.depth
            ));
        }
        s
    }

    /// The same as JSON: `{target, part, memory, memoryLimit, stack, stackLimit, depth}`, a figure
    /// the profile does not state left out, and `memory` null when unknown.
    pub(crate) fn json(&self) -> Value {
        let limits = &self.profile.limits;
        let mut fields = vec![
            ("target", Value::string(self.profile.name)),
            ("part", Value::string(self.part.clone())),
            (
                "memory",
                self.memory.as_ref().map_or(Value::Null, |n| Value::Number(*n as f64)),
            ),
            ("depth", Value::Number(f64::from(self.depth))),
        ];
        if let Some(m) = limits.memory {
            fields.push(("memoryLimit", Value::Number(f64::from(m.bytes))));
        }
        if let Some(st) = limits.stack {
            fields.push(("stack", Value::Number(f64::from(st.bytes_at(self.depth)))));
            fields.push(("stackLimit", Value::Number(f64::from(st.limit.bytes))));
        }
        Value::object(fields)
    }
}

impl Targets {
    /// `needs: f32, f64, text`, or `needs: none`: the line `wb check` prints beside `uses:`.
    pub(crate) fn needs_line(&self) -> String {
        match &self.needs {
            Ok(n) if n.is_empty() => "needs: none".to_string(),
            Ok(n) => format!("needs: {}", n.iter().map(|n| n.name()).collect::<Vec<_>>().join(", ")),
            Err(why) => format!("needs: unknown ({why})"),
        }
    }
}

/// The `--target <profile>` check over one Program (a top-level `let`) of a checked source: the findings as `wb check`
/// prints them, and whether any is an error. For an export to a platform named by its profile, which is refused
/// what the check refuses; `wb bench check <file> --target <profile>` runs the same check (`check_parts`) over a
/// Program file's one Program. `None` for a profile the kit does not have. `entry` is the checked file's text.
pub fn profile_report(
    c: &Checked,
    host: &dyn Host,
    entry: &str,
    program: &str,
    profile: &str,
) -> Option<(String, bool)> {
    let profile = bench_ir::profile::profile(profile)?;
    let t = check_parts(c, host, &[program], &[profile]);
    let errors = t
        .diagnostics
        .iter()
        .any(|d| d.diagnostic.severity == wb_base::Severity::Error);
    Some((crate::bench::diagnostic_rows(c, host, entry, &t.diagnostics), errors))
}

/// The parts `parts` (the `let`s of one workbench), held to `flagged` and to the profiles their packages promise.
pub(crate) fn check_parts(c: &Checked, host: &dyn Host, parts: &[&str], flagged: &[&'static Profile]) -> Targets {
    let mut needs: Result<BTreeSet<Need>, String> = Ok(BTreeSet::new());
    let mut diagnostics: Vec<FileDiagnostic> = Vec::new();
    let mut figures: Vec<Figures> = Vec::new();
    let mut promised_checked: Vec<String> = Vec::new();
    for name in parts {
        let Some(decl) = wb_host::let_named(c, name) else {
            continue;
        };
        let Some(lang) = wb_host::language_of(c, decl) else {
            continue;
        };
        let hooks: Vec<&str> = RUN_HOOKS
            .into_iter()
            .filter(|h| lang.hooks.iter().any(|x| x.name == *h))
            .collect();
        let package = c.files.get(lang.decl.file.0 as usize).and_then(|f| f.pkg.clone());
        let mut profiles: Vec<(&'static Profile, Option<String>)> = flagged.iter().map(|p| (*p, None)).collect();
        if let Some(pkg) = &package {
            let (promised, bad) = promises(c, host, pkg, lang.decl.file);
            if !promised_checked.contains(pkg) {
                promised_checked.push(pkg.clone());
                diagnostics.extend(bad);
            }
            for p in promised {
                if !profiles.iter().any(|(q, _)| q.name == p.name) {
                    profiles.push((p, Some(pkg.clone())));
                }
            }
        }
        let site = SrcSpan::new(lang.decl.file.0, 0, 0);
        let program = match bench_ir::lower_program(c, name, &hooks) {
            Ok(p) => p,
            Err(e) => {
                needs = Err(format!("the hooks of `{name}` did not lower: {}", e.message));
                if !profiles.is_empty() {
                    diagnostics.push(not_checked(name, &e.message, site));
                }
                continue;
            }
        };
        if let Ok(set) = &mut needs {
            for (_, func) in &program.entries {
                set.extend(bench_ir::needs_of(&program, *func).into_iter().map(|n| n.need));
            }
        }
        // The run's least memory: the same for every profile, so found once, and only when one has limits.
        let mut memory: Option<Result<u64, String>> = None;
        for (profile, promise) in profiles {
            let found = bench_ir::check_hooks(c, &program, profile);
            diagnostics.extend(found.iter().map(|f| diagnostic(f, profile, promise.as_deref())));
            if profile.limits.is_none() {
                continue;
            }
            let least = memory.get_or_insert_with(|| least_memory(&program, &hooks)).clone();
            if let Ok(bytes) = least
                && let Some(f) = bench_ir::profile::check_memory(profile, bytes, site)
            {
                diagnostics.push(diagnostic(&f, profile, promise.as_deref()));
            }
            figures.push(Figures {
                profile,
                part: (*name).to_string(),
                memory: least,
                depth: bench_rt::Budget::default().depth,
            });
        }
    }
    Targets {
        needs: needs.map(|s| s.into_iter().collect()),
        diagnostics,
        figures,
    }
}

/// The bytes of linear memory a run of `program`'s `hooks` needs at least, or why it is unknown.
fn least_memory(program: &bench_ir::Program, hooks: &[&str]) -> Result<u64, String> {
    let lir =
        bench_lir::lower::lower(program, hooks).map_err(|e| format!("the hooks do not lower to memory form: {e}"))?;
    bench_lir::footprint::footprint(program, &lir, hooks)
        .map(|f| f.total())
        .map_err(|e| e.to_string())
}

/// The profiles a package's manifest promises, and a K026 finding for each name the kit has no profile of.
fn promises(
    c: &Checked,
    host: &dyn Host,
    package: &str,
    file: bench_check::FileId,
) -> (Vec<&'static Profile>, Vec<FileDiagnostic>) {
    let Some(dir) = host.package_dir(package) else {
        return (Vec::new(), Vec::new());
    };
    let Ok(text) = host.read_entry(&format!("{dir}/{}", wb_package::MANIFEST_PATH)) else {
        return (Vec::new(), Vec::new());
    };
    // the author's reading, as `use` has it: a manifest that loads with a warning still promises
    let Ok((manifest, _)) = wb_package::manifest_from(&text, wb_package::PackageSource::Authored) else {
        return (Vec::new(), Vec::new());
    };
    let known: Vec<&str> = bench_ir::profiles().iter().map(|p| p.name).collect();
    let (mut found, mut bad) = (Vec::new(), Vec::new());
    // the package's first module is where a finding about its manifest is shown
    let at = c
        .files
        .iter()
        .position(|f| f.package && f.pkg.as_deref() == Some(package))
        .map_or(file, |i| bench_check::FileId(i as u32));
    for name in &manifest.targets {
        match bench_ir::profile(name) {
            Some(p) => found.push(p),
            None => {
                let d = wb_package::unknown_target(package, name, &known);
                bad.push(FileDiagnostic {
                    file: at,
                    diagnostic: Diagnostic {
                        code: d.code.to_string(),
                        severity: Severity::Error,
                        message: d.message,
                        tip: d.fix,
                        range: SrcSpan::new(at.0, 0, 0).range,
                        edits: Vec::new(),
                        applicability: Applicability::Safe,
                    },
                });
            }
        }
    }
    (found, bad)
}

/// A finding as a diagnostic row; a promise's names its package, since the author of the Program may not own it.
fn diagnostic(f: &ProfileFinding, profile: &Profile, promise: Option<&str>) -> FileDiagnostic {
    let mut d = finding_diagnostic(f);
    if let Some(pkg) = promise {
        d.diagnostic.message = format!(
            "Package `{pkg}` promises the `{}` target. {}",
            profile.name, d.diagnostic.message
        );
    }
    d
}

fn not_checked(part: &str, why: &str, site: SrcSpan) -> FileDiagnostic {
    finding_diagnostic(&ProfileFinding {
        code: bench_ir::profile::R_UNCHECKABLE,
        severity: Severity::Error,
        need: None,
        span: site,
        site,
        via: Vec::new(),
        message: format!("The hooks of `{part}` could not be lowered to check them against a target: {why}."),
        tip: "Fix what the message names; `wb bench ir <file>` shows the lowering.".to_string(),
    })
}

/// A profile finding as the diagnostic `wb check` and `wb bench check` print.
pub(crate) fn finding_diagnostic(f: &ProfileFinding) -> FileDiagnostic {
    FileDiagnostic {
        file: f.span.file,
        diagnostic: Diagnostic {
            code: f.code.to_string(),
            severity: f.severity,
            message: f.message.clone(),
            tip: f.tip.clone(),
            range: f.span.range,
            edits: Vec::new(),
            applicability: Applicability::Safe,
        },
    }
}
