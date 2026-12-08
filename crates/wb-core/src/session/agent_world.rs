//! The workbench the agent's verbs act on: the session's open Program and packages, read and run through the same `wb`
//! commands the command line has, and written through the editor core's history.

use super::agent_kind::file_kind;
use crate::diagnostics::Diagnostics;
use crate::headless::{Page, batch_text};
use crate::run::OpenDoc;
use crate::sources::sources_of;
use crate::texts::{AgentWrite, Refused, Texts};
use bench_check::{MemorySources, check};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_agent::{CliAnswer, Document, FileKind, Ledger, Requests, World};
use wb_base::{OffsetMap, Severity};
use wb_commands::{Exit, run_cli};

/// What the agent's writes of one request hold between calls: the text its newest step was made on.
#[derive(Default)]
pub struct Writes {
    pub base: Option<String>,
    /// The file and text the agent last read (the prompt, or `source()`) or wrote: `apply` is refused once they differ from
    /// what is in force, because the person typed in between and a whole text would overwrite it.
    pub read: Option<(String, String)>,
}

/// One tool call's view of the session.
pub struct SessionWorld<'a> {
    pub texts: &'a mut Texts,
    pub requests: &'a mut Requests,
    pub writes: &'a mut Writes,
    pub diag: &'a Diagnostics,
    pub compiler: Option<&'a RefCell<Compiler>>,
    /// The request the call belongs to.
    pub id: u32,
    pub now: f64,
    /// The history steps this call added.
    pub added: u32,
}

impl SessionWorld<'_> {
    fn entry(&self) -> (String, String) {
        self.texts.entry().map_or_else(
            || (String::new(), String::new()),
            |e| (e.path.clone(), e.model.text.clone()),
        )
    }

    fn sources(&self) -> MemorySources {
        sources_of(&self.texts.run_files())
    }

    fn cli_run(&self, args: &[String], text: &str) -> CliAnswer {
        let (name, _) = self.entry();
        let sources = self.sources();
        let out = run_cli(
            args,
            &OpenDoc {
                name: &name,
                text,
                sources: &sources,
                compiler: self.compiler,
            },
        );
        let stderr = out.stderr.trim_end();
        CliAnswer {
            text: if stderr.is_empty() {
                out.stdout
            } else {
                format!("{}{stderr}\n", out.stdout)
            },
            exit: out.exit as u32,
        }
    }
}

impl World for SessionWorld<'_> {
    fn source(&mut self) -> String {
        let (name, text) = self.entry();
        self.writes.read = Some((name, text.clone()));
        text
    }

    fn kind(&mut self) -> FileKind {
        let (name, text) = self.entry();
        file_kind(&name, &text, &self.sources())
    }

    fn document(&mut self) -> Option<Document> {
        let (name, text) = self.entry();
        Some(Document {
            name,
            text,
            sources: self.sources(),
        })
    }

    fn moved(&mut self) -> bool {
        self.writes.read.as_ref().is_some_and(|r| *r != self.entry())
    }

    fn report(&mut self) -> String {
        let (name, text) = self.entry();
        let sources = self.sources();
        let checked = check(&name, &text, &sources);
        let map = OffsetMap::new(&text);
        let mut rows: Vec<String> = checked
            .diagnostics
            .iter()
            .filter(|d| d.file.0 == 0)
            .map(|d| {
                let at = map
                    .position(d.diagnostic.range.start)
                    .map_or(String::new(), |p| format!("{}:{}", p.line, p.column + 1));
                let level = if d.diagnostic.severity == Severity::Error {
                    "error"
                } else {
                    "warning"
                };
                format!("{at} {level} {} {}", d.diagnostic.code, d.diagnostic.message)
            })
            .collect();
        // what the run and the tests list is the person's page's, not the checker's
        rows.extend(
            self.diag
                .list()
                .into_iter()
                .filter(|e| !matches!(e.source.as_str(), "parser" | "checker" | "editor"))
                .map(|e| format!("{} {} {}: {}", e.source, e.code, e.file.unwrap_or_default(), e.message)),
        );
        let status = if checked.ok() { "builds" } else { "does not build" };
        let list = if rows.is_empty() {
            "nothing listed".to_owned()
        } else {
            rows.join("\n")
        };
        format!("file {name}\nstatus {status}\n{list}\n")
    }

    fn cli(&mut self, verb: &[&str], rest: &[String]) -> CliAnswer {
        let (name, text) = self.entry();
        let args: Vec<String> = verb
            .iter()
            .map(|s| (*s).to_owned())
            .chain(std::iter::once(name))
            .chain(rest.iter().cloned())
            .collect();
        self.cli_run(&args, &text)
    }

    fn run(&mut self, lines: &[String]) -> String {
        if self.texts.entry().is_none() {
            return "no workbench is open to run.".to_owned();
        }
        // a copy: the lines press, drag and type on it, never on the person's page
        let mut page = Page::open(self.texts.open_doc());
        batch_text(&page.run_script_on(&lines.join("\n"), wb_verbs::Surface::Agent))
    }

    fn try_text(&mut self, text: &str) -> Result<String, String> {
        let (name, _) = self.entry();
        let a = self.cli_run(&["bench".into(), "build".into(), name], text);
        if a.exit == Exit::Ok as u32 {
            Ok(a.text)
        } else {
            Err(a.text)
        }
    }

    fn write(&mut self, text: &str) -> Result<String, String> {
        if !self.requests.accepts_calls(self.id) {
            return Err("the request is over, so nothing more is written".into());
        }
        let fold = self
            .requests
            .ledger(self.id)
            .and_then(|l| l.last())
            .zip(self.writes.base.as_deref().map(str::to_owned));
        let fold = fold.as_ref().map(|(id, base)| (*id, base.as_str()));
        let wrote = self.texts.agent_write(text, fold, self.now);
        if wrote.is_ok() {
            self.writes.read = Some(self.entry());
        }
        match wrote {
            Ok(AgentWrite::Same) => Ok("ok: the text was already that; nothing changed.".into()),
            Ok(AgentWrite::Step(id, base)) => {
                self.writes.base = Some(base);
                if let Some(l) = self.requests.ledger(self.id) {
                    l.note(id);
                }
                self.added += 1;
                Ok("ok: applied. Use `check()` to see whether the workbench composes.".into())
            }
            Ok(AgentWrite::Folded(id)) => {
                if let Some(l) = self.requests.ledger(self.id) {
                    let old = l.last();
                    match (old, id) {
                        (Some(old), 0) => l.remove(old),
                        (Some(old), new) => l.amend(old, new),
                        _ => {}
                    }
                }
                Ok("ok: applied. Use `check()` to see whether the workbench composes.".into())
            }
            Err(Refused::ReadOnly(why)) => Err(format!("the file is read only ({why:?})")),
            Err(other) => Err(format!("the text cannot be taken ({other:?})")),
        }
    }
}

/// The ids of the history steps in force, newest first, and a ledger's plan against them.
pub fn plan(ledger: &Ledger, texts: &Texts) -> Result<usize, String> {
    ledger.plan_undo(&texts.history().ids_top_down())
}
