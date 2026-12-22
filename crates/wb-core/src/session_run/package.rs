//! The package half of the run worker's session (leaf GUsoRN): each package's tests, run a case a slice, the Run pane's
//! Presets and Tests, and what goes to the editor core (the tests slot, an Open).

use super::action_run::ActionRun;
use crate::chrome::package_pane::{Ask, PackagePane, PackageView, Preset, TestLine};
use crate::package_tests::{Kind, PackageTests};
use wb_abi::{Event, Patch, Request, RunDiag, RunFile};

#[derive(Default)]
pub(super) struct Packages {
    pane: PackagePane,
    /// Each package's files as the last job gave them, and its tests.
    seen: Vec<((String, u32), Vec<RunFile>)>,
    /// Every package's files as the last job gave them: an example may use any of them.
    all: Vec<RunFile>,
    tests: Vec<PackageTests>,
    /// The failures the editor core was last sent.
    sent: Vec<RunDiag>,
    asks: Vec<Request>,
    /// The actions of the Program, and the one that runs.
    pub(super) act: ActionRun,
}

fn label_of(file: &RunFile) -> Option<&str> {
    file.path.split_once('/').map(|(l, _)| l)
}

impl Packages {
    /// Takes the package files of a job: a package whose files are what they were keeps its results, any other is planned
    /// again (a change of version drops the old results), and one that is gone is forgotten.
    pub(super) fn plan(&mut self, files: &[RunFile]) {
        // a package is its label and its number: two packages may share a label
        let mut labels: Vec<(&str, u32)> = Vec::new();
        for f in files {
            if let Some(l) = label_of(f)
                && !labels.contains(&(l, f.pkg))
            {
                labels.push((l, f.pkg));
            }
        }
        let mut seen = Vec::new();
        let mut tests = Vec::new();
        for (label, pkg) in labels {
            let mine: Vec<RunFile> = files
                .iter()
                .filter(|f| label_of(f) == Some(label) && f.pkg == pkg)
                .cloned()
                .collect();
            let kept = self
                .seen
                .iter()
                .position(|((l, k), old)| l == label && *k == pkg && *old == mine)
                .filter(|_| self.all == files);
            match kept.and_then(|_| self.tests.iter().find(|t| t.label() == label && t.pkg() == pkg)) {
                Some(t) => tests.push(t.clone()),
                None => {
                    let texts: Vec<(String, String)> = mine
                        .iter()
                        .map(|f| {
                            (
                                f.path[label.len() + 1..].to_owned(),
                                f.text().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect();
                    tests.extend(PackageTests::plan(label, &texts).map(|t| t.for_pkg(pkg).beside(files)));
                }
            }
            seen.push(((label.to_owned(), pkg), mine));
        }
        self.seen = seen;
        self.all = files.to_vec();
        self.tests = tests;
    }

    /// Whether a case has not run.
    pub(super) fn pending(&self) -> bool {
        self.act.is_running() || self.tests.iter().any(PackageTests::pending)
    }

    /// Runs one case of the first package that has one waiting.
    pub(super) fn step(&mut self) {
        if let Some(t) = self.tests.iter_mut().find(|t| t.pending()) {
            t.step();
        }
    }

    fn view(&self) -> PackageView {
        let mut v = PackageView {
            actions: self.act.lines(),
            ..PackageView::default()
        };
        for t in &self.tests {
            v.presets.extend(t.presets().into_iter().map(|p| Preset {
                label: t.label().to_owned(),
                pkg: t.pkg(),
                path: p,
            }));
            v.tests.extend(t.rows().iter().map(|r| TestLine {
                label: t.label().to_owned(),
                path: r.path.clone(),
                refusal: r.kind == Kind::Refusal,
                pass: r.pass,
                detail: r.detail.clone(),
            }));
        }
        v
    }

    pub(super) fn draw(&mut self) -> Vec<Patch> {
        let v = self.view();
        self.pane.draw(v)
    }

    pub(super) fn action_node(&self, i: usize, cancel: bool) -> Option<u32> {
        self.pane.action_node(i, cancel)
    }

    pub(super) fn markup(&self) -> String {
        self.pane.markup()
    }

    pub(super) fn preset_node(&self, label: &str, pkg: u32, path: &str) -> Option<u32> {
        self.pane.preset_node(label, pkg, path)
    }

    /// An event on a node the pane made: a press on a Preset asks the editor core to open the example.
    pub(super) fn event(&mut self, ev: &Event) -> bool {
        if !self.pane.owns(ev.node) {
            return false;
        }
        match self.pane.ask(ev) {
            Some(Ask::Open { label, pkg, path }) => self.asks.push(Request::Open { label, pkg, path }),
            Some(Ask::Run(i)) => self.act.press(i),
            Some(Ask::Cancel(i)) => self.act.cancel(i),
            None => {}
        }
        true
    }

    pub(super) fn take_asks(&mut self) -> Vec<Request> {
        let mut out = std::mem::take(&mut self.asks);
        out.append(&mut self.act.asks);
        out
    }

    /// The failed cases, when they are not what the editor core was last sent.
    pub(super) fn take_failures(&mut self) -> Option<Vec<RunDiag>> {
        let now: Vec<RunDiag> = self.tests.iter().flat_map(PackageTests::failures).collect();
        (now != self.sent).then(|| {
            self.sent = now.clone();
            now
        })
    }

    /// The failures as the editor core last had them (what a SLOTS message must repeat).
    pub(super) fn failures(&self) -> &[RunDiag] {
        &self.sent
    }
}
