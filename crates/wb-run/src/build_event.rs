//! Build events (the retired JS build module's `buildEvent`): what one rebuild did, as data complete enough to write
//! its why text later. A cause is found by comparing the two builds' inputs, so it cannot be
//! forgotten by the host and cannot disagree with the key.

use crate::build_key::{Build, BuildKey, Revision};
use crate::seconds::Seconds;
use bench_rt::Budget;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

/// How one input differs between two builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Added,
    Removed,
    Changed,
}

/// One input that differs between a build and the one before it, in the order the key sees them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The kit's version (the retired JS build module's `kit` trigger).
    Kit { from: String, to: String },
    /// The Program the build is for.
    Program { from: String, to: String },
    /// The budget `Program::build` ran under.
    Budget { from: Budget, to: Budget },
    /// A package's content key (wb-package's), the manifest and licenses included
    /// (the retired JS build module's `package` trigger; `None` is a package that was not there).
    Package {
        name: String,
        from: Option<String>,
        to: Option<String>,
    },
    /// A thing the build read: an entry, file, package file, data file, glob or listing, by label
    /// (`Reads`). A param edited in a file is this, as a file's text changed; a param's live value
    /// is no build input (`set_param` leaves constants as built).
    Read { label: String, change: Change },
    /// A param input whose value the build's constants read: the Program was built again with it
    /// (the key, made of the text, is the same; `BuildEvent::changed` and the revision say so).
    Param { name: String },
}

/// Names that differ between two builds, sorted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    pub changed: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Shared by the events whose builds left the same names unchanged: a drag logs one event per part a frame, and
    /// nearly every name stays (I7QMlM).
    pub unchanged: Rc<Vec<String>>,
}

thread_local! {
    static UNCHANGED: RefCell<HashMap<u64, Weak<Vec<String>>>> = RefCell::new(HashMap::new());
}

/// `names`, as the list another event holds when it is the same.
fn shared(names: Vec<String>) -> Rc<Vec<String>> {
    let mut h = DefaultHasher::new();
    names.hash(&mut h);
    let key = h.finish();
    UNCHANGED.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(held) = t.get(&key).and_then(Weak::upgrade)
            && *held == names
        {
            return held;
        }
        if t.len() >= 1024 {
            t.retain(|_, w| w.strong_count() > 0);
        }
        let held = Rc::new(names);
        t.insert(key, Rc::downgrade(&held));
        held
    })
}

fn diff_maps(a: &std::collections::BTreeMap<String, String>, b: &std::collections::BTreeMap<String, String>) -> Diff {
    let mut d = Diff::default();
    let mut unchanged = Vec::new();
    let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for n in names {
        match (a.get(n), b.get(n)) {
            (Some(x), Some(y)) if x == y => unchanged.push(n.clone()),
            (Some(_), Some(_)) => d.changed.push(n.clone()),
            (None, Some(_)) => d.added.push(n.clone()),
            (Some(_), None) => d.removed.push(n.clone()),
            (None, None) => {}
        }
    }
    d.unchanged = shared(unchanged);
    d
}

/// The instant boundary a rebuild landed on: after the instant `after` (`None` before the first) and
/// before `before`; the two equal is the boundary right after that instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boundary {
    pub after: Option<Seconds>,
    pub before: Seconds,
}

/// What a rebuild that landed did with the Program's state (Ben's ruling of 2026-12-07, option B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateFate {
    /// `init` ran on the new build, at the rebuild's stamp.
    Init,
    /// The state record's type hash is the same, so the old state went into the new build.
    Kept,
}

/// One rebuild of a Program. `after` is `None` when the build failed: the previous revision keeps
/// running, the key is unchanged and `diagnostics` say why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildEvent {
    pub part: String,
    pub boundary: Boundary,
    /// Every input that differs, kit and program first, then budget, packages and reads by label.
    pub causes: Vec<Cause>,
    pub ok: bool,
    /// Whether the key changed; when not, the revision is kept (the answer to "why didn't my edit do anything").
    pub changed: bool,
    pub key: KeyPair,
    pub revision: RevisionPair,
    /// What the build read, compared by label: files, packages, data files and globs. The retired JS build module's `record`.
    pub reads: Diff,
    /// Declarations by `<source>#<name>`, compared by their text. The retired JS build module's `kernels`.
    pub decls: Diff,
    /// Who sees the new revision: the host's list (the ports the Program feeds).
    pub consumers: Vec<String>,
    pub diagnostics: Vec<String>,
    /// The position in the run log's inputs of the input that applied the rebuild, when one did.
    pub input: Option<usize>,
    /// What the rebuild did with the state; `None` when it put no build in force (it failed, or the
    /// key did not change).
    pub state: Option<StateFate>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPair {
    pub before: BuildKey,
    pub after: Option<BuildKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RevisionPair {
    pub before: u32,
    pub after: u32,
}

/// What the host says of a rebuild besides the two builds.
#[derive(Clone, Debug, Default)]
pub struct EventNote {
    pub consumers: Vec<String>,
    pub diagnostics: Vec<String>,
    pub input: Option<usize>,
}

/// The causes of `after` differing from `before`.
pub fn causes(before: &Build, after: &Build) -> Vec<Cause> {
    let mut out = Vec::new();
    if before.kit != after.kit {
        out.push(Cause::Kit {
            from: before.kit.clone(),
            to: after.kit.clone(),
        });
    }
    if before.program != after.program {
        out.push(Cause::Program {
            from: before.program.clone(),
            to: after.program.clone(),
        });
    }
    if before.budget != after.budget {
        out.push(Cause::Budget {
            from: before.budget,
            to: after.budget,
        });
    }
    let names: BTreeSet<&String> = before.packages.keys().chain(after.packages.keys()).collect();
    for n in names {
        let (a, b) = (before.packages.get(n), after.packages.get(n));
        if a != b {
            out.push(Cause::Package {
                name: n.clone(),
                from: a.cloned(),
                to: b.cloned(),
            });
        }
    }
    let d = diff_maps(&before.inputs, &after.inputs);
    let mut reads: Vec<(String, Change)> = Vec::new();
    reads.extend(d.changed.into_iter().map(|l| (l, Change::Changed)));
    reads.extend(d.added.into_iter().map(|l| (l, Change::Added)));
    reads.extend(d.removed.into_iter().map(|l| (l, Change::Removed)));
    reads.sort();
    out.extend(reads.into_iter().map(|(label, change)| Cause::Read { label, change }));
    out
}

impl BuildEvent {
    /// The event of one rebuild. `before` is the revision running and the build it was made from;
    /// `attempt` is the new build's inputs; `ok` is whether it built. A failed rebuild keeps the
    /// revision and the key running, and its causes and diffs say what the attempt changed.
    pub fn new(
        part: &str,
        boundary: Boundary,
        before: (&Revision, &Build),
        attempt: &Build,
        ok: bool,
        note: EventNote,
    ) -> BuildEvent {
        let (rev, was) = before;
        let changed = ok && attempt.key != was.key;
        let differs = attempt.key != was.key;
        BuildEvent {
            part: part.to_string(),
            boundary,
            causes: if differs { causes(was, attempt) } else { Vec::new() },
            ok,
            changed,
            key: KeyPair {
                before: was.key.clone(),
                after: ok.then(|| attempt.key.clone()),
            },
            revision: RevisionPair {
                before: rev.number,
                after: if changed { rev.number + 1 } else { rev.number },
            },
            reads: diff_maps(&was.inputs, &attempt.inputs),
            decls: diff_maps(&was.decls, &attempt.decls),
            consumers: note.consumers,
            diagnostics: note.diagnostics,
            input: note.input,
            state: None,
        }
    }
}
