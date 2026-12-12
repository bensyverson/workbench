//! The actions of the run worker's session (leaf XbeuRt): a button per action, run a slice at a time on the state in force,
//! with progress and Cancel; a file goes to the downloads (`crate::downloads`), edits go to the editor core as one commit,
//! refused with their codes when the text moved; a failure shows beside its button, never in the diagnostics list.

use crate::actions::{Edit, Gives, Step};
use crate::chrome::package_pane::ActionLine;
use crate::downloads::Downloads;
use crate::live::{ActionInfo, Commit, Live};
use crate::live_bench::LiveBench;
use bench_eval::Val;
use wb_abi::Request;
use wb_abi::schema::mime;

/// The download class the page can carry for the media type an action names (`wb_abi::schema::mime` is a closed table, so a
/// type outside it, `text/csv` for one, goes as its class: plain text, or bytes). Parameters (`; charset=…`) are ignored.
pub(super) fn media_class(kind: &str) -> u32 {
    let base = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match base.as_str() {
        "text/html" | "application/xhtml+xml" => mime::HTML,
        "application/zip" => mime::ZIP,
        t if t.starts_with("text/") || t.ends_with("+xml") || t.ends_with("+json") => mime::TEXT,
        "application/json" | "application/xml" | "application/javascript" => mime::TEXT,
        _ => mime::BINARY,
    }
}

/// What an action runs on: the single Program's run, or a workbench file's composed run.
pub(super) enum Target<'r> {
    None,
    Live(&'r mut Live),
    Bench(&'r mut LiveBench),
}

impl Target<'_> {
    fn slice(&mut self, a: &ActionInfo, work: Option<Val>) -> Result<(Step, Option<Val>), String> {
        match self {
            Target::None => Err("there is no run to act on".into()),
            Target::Live(l) => l.action_slice(&a.name, work),
            Target::Bench(b) => b.action_slice(&a.part, &a.name, work),
        }
    }

    fn commit(&mut self, edits: &[Edit]) -> Result<Commit, Vec<String>> {
        match self {
            Target::None => Err(vec!["there is no run to act on".into()]),
            Target::Live(l) => l.action_commit(edits),
            Target::Bench(b) => b.action_commit(edits),
        }
    }
}

struct Running {
    index: usize,
    work: Option<Val>,
    percent: u32,
    /// The text moved while it ran (a newer step was taken): edits it makes are refused.
    stale: bool,
}

/// The tags of an action's files start here, apart from every other `Downloads` of the same instance: the page answers
/// them all through the one `saved` export, and with no run worker one instance holds the editor core and the run session
/// (the editor core ran the job itself), whose tags a check in that export could not tell apart (leaf VDY4Qr). The editor
/// core's own downloads number from 1; the run's step `Save`s and pictures number from `FIRST_TAG` and
/// `FIRST_PICTURE_TAG` in `super::effects`.
const ACTION_FIRST_TAG: u32 = 3 << 24;

pub(super) struct ActionRun {
    list: Vec<ActionInfo>,
    lines: Vec<String>,
    running: Option<Running>,
    downloads: Downloads,
    /// The save a file's line waits on: (tag's action, action index) is by tag order, so keep it per tag.
    saves: Vec<(u32, usize)>,
    pub(super) commits: Vec<Commit>,
    pub(super) asks: Vec<Request>,
}

impl Default for ActionRun {
    fn default() -> Self {
        ActionRun {
            list: Vec::new(),
            lines: Vec::new(),
            running: None,
            downloads: Downloads::starting_after(ACTION_FIRST_TAG),
            saves: Vec::new(),
            commits: Vec::new(),
            asks: Vec::new(),
        }
    }
}

impl ActionRun {
    /// The actions the Program now declares; a changed list drops what ran and the lines.
    pub(super) fn set_list(&mut self, list: Vec<ActionInfo>) {
        if self.list != list {
            self.list = list;
            self.lines = vec![String::new(); self.list.len()];
            self.running = None;
        }
    }

    pub(super) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// The text moved: what runs may no longer write.
    pub(super) fn mark_stale(&mut self) {
        if let Some(r) = &mut self.running {
            r.stale = true;
        }
    }

    pub(super) fn lines(&self) -> Vec<ActionLine> {
        self.list
            .iter()
            .enumerate()
            .map(|(i, a)| ActionLine {
                label: a.label.clone(),
                running: self.running.as_ref().filter(|r| r.index == i).map(|r| r.percent),
                line: self.lines.get(i).cloned().unwrap_or_default(),
            })
            .collect()
    }

    pub(super) fn press(&mut self, i: usize) {
        if self.running.is_none() && i < self.list.len() {
            self.lines[i].clear();
            self.running = Some(Running {
                index: i,
                work: None,
                percent: 0,
                stale: false,
            });
        }
    }

    pub(super) fn cancel(&mut self, i: usize) {
        if self.running.as_ref().is_some_and(|r| r.index == i) {
            self.running = None;
            self.lines[i] = "cancelled; nothing was saved or written".into();
        }
    }

    /// One slice of the running action on the live run (a single Program's, or a workbench file's).
    pub(super) fn slice(&mut self, mut target: Target<'_>) {
        let Some(run) = self.running.take() else { return };
        let i = run.index;
        if matches!(target, Target::None) {
            self.lines[i] = "there is no run to act on".into();
            return;
        }
        let info = self.list[i].clone();
        match target.slice(&info, run.work) {
            Err(e) => self.lines[i] = e,
            Ok((Step::More(p), work)) => {
                if run.stale && self.list[i].sliced {
                    // an edits action whose text moved could never land: stopped at its next slice
                    self.lines[i] = "H012 the text moved while the action ran; nothing was written".into();
                    return;
                }
                self.running = Some(Running {
                    index: i,
                    work,
                    percent: (p * 100.0).round() as u32,
                    stale: run.stale,
                });
            }
            Ok((Step::Finished(g), _)) => self.lines[i] = self.finish(&mut target, i, g, run.stale),
        }
    }

    fn finish(&mut self, target: &mut Target<'_>, i: usize, g: Gives, stale: bool) -> String {
        match g {
            Gives::Nothing(why) => why,
            Gives::Text { name, kind, text } => self.offer(i, &name, &kind, text.into_bytes()),
            Gives::Bytes { name, kind, bytes } => self.offer(i, &name, &kind, bytes),
            Gives::Edits(e) if e.is_empty() => "no edit was needed".into(),
            Gives::Edits(_) if stale => "H012 the text moved while the action ran; nothing was written".into(),
            Gives::Edits(e) => match target.commit(&e) {
                Ok(c) => {
                    self.commits.push(c);
                    // the editor core decides whether the text still fits: its H012 is the verdict, not this line
                    format!(
                        "sent {} edit{} to the editor; any refusal is listed there as H012",
                        e.len(),
                        if e.len() == 1 { "" } else { "s" }
                    )
                }
                Err(refused) => format!("nothing written: {}", refused.join("; ")),
            },
        }
    }

    fn offer(&mut self, i: usize, name: &str, kind: &str, bytes: Vec<u8>) -> String {
        if name.is_empty() || name.contains(['/', '\\']) {
            return format!("H013 the file name {name:?} is empty or has a slash");
        }
        let ask = self.downloads.offer(name, media_class(kind), bytes);
        if let Request::Download { tag, .. } = &ask {
            self.saves.push((*tag, i));
        }
        self.asks.push(ask);
        format!("saving {name}")
    }

    /// The page's answer to a save: the line beside the button, and the zip when the extension was refused. False when the
    /// tag is not this session's.
    pub(super) fn saved(&mut self, tag: u32, outcome: u32, code: &str) -> bool {
        let Some(at) = self.saves.iter().position(|(t, _)| *t == tag) else {
            return false;
        };
        let (_, i) = self.saves.remove(at);
        let done = self.downloads.answer(tag, outcome, code);
        if let Some(again) = done.again {
            if let Request::Download { tag, .. } = &again {
                self.saves.push((*tag, i));
            }
            self.asks.push(again);
        }
        if let Some(l) = self.lines.get_mut(i) {
            *l = done.line;
        }
        true
    }
}
