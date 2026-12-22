//! The capability enum and its table: one `Def` row per capability, which each capability leaf fills (its finder, its
//! place-matrix row, its artifact need, what a place without it does).

use bench_check::{Checked, LanguageInfo};
use std::collections::BTreeSet;

/// What the host does for a Program, by name (`host.<name>`, bench/HOST.md `[host.by-use]`). Declaration order is the
/// order a set is printed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    /// A `.file` Control: a file a person picked or dropped.
    FilePick,
    /// A `WallTime` parameter of `step`.
    Date,
    /// A `persist` field of the state.
    Store,
    /// An event output of `Save`.
    FileSave,
    /// An event output of `Decode` or `Encode`: the place's picture codecs.
    Image,
    /// An event output of `Fetch`: calling the origins of the Program's endpoints.
    NetCall,
    /// An event output of `Ask`: asking the Program's models.
    Model,
    /// An event output of `Invoke`: calling the Program's tools.
    Tool,
}

/// The four kinds of what the host does (`[host.kinds]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Enters the run's log at its instant.
    Input,
    /// A request the Program pushes; its outcome comes back as an input.
    Effect,
    /// Something the host holds that the Program names by a handle.
    Resource,
    /// A host function that answers at once, mid-step: a place without it refuses the run.
    Call,
}

/// A place a workbench runs in (HOST.md, "The places").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// The page in a browser, from a file or a server.
    Page,
    /// The page published as a Claude artifact.
    Artifact,
    /// `wb run`, `wb play` and an agent's checks.
    Headless,
}

impl Place {
    pub const ALL: [Place; 3] = [Place::Page, Place::Artifact, Place::Headless];

    /// How a message names the place.
    pub fn describe(self) -> &'static str {
        match self {
            Place::Page => "the page in a browser",
            Place::Artifact => "the page in a Claude artifact",
            Place::Headless => "headless `wb run`",
        }
    }

    /// The word the page's host reports its place as, and `wb` prints.
    pub fn word(self) -> &'static str {
        match self {
            Place::Page => "page",
            Place::Artifact => "artifact",
            Place::Headless => "headless",
        }
    }

    pub fn parse(word: &str) -> Option<Place> {
        Place::ALL.into_iter().find(|p| p.word() == word)
    }
}

/// Which places offer a capability: one row of the place matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offered {
    pub page: bool,
    pub artifact: bool,
    pub headless: bool,
}

impl Offered {
    pub const EVERYWHERE: Offered = Offered {
        page: true,
        artifact: true,
        headless: true,
    };

    pub fn at(self, place: Place) -> bool {
        match place {
            Place::Page => self.page,
            Place::Artifact => self.artifact,
            Place::Headless => self.headless,
        }
    }
}

/// What a Claude artifact host must be told a page uses, so the capability works there (`wb-bundle` maps each to its
/// `declare_capabilities` entry).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArtifactNeed {
    /// `downloads`: giving a file to the person.
    Downloads,
    /// `db`: values kept outside the page.
    Db,
    /// `user`: the person's id, for a per-person path in `db`.
    User,
}

/// Whether a Program's language uses a capability, read from the checked tree.
pub type Finder = fn(&Checked, &LanguageInfo) -> bool;

/// One capability's row: everything a leaf fills.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub cap: Capability,
    pub kind: Kind,
    /// Which places offer it (HOST.md, the place matrix).
    pub offered: Offered,
    /// Whether `wb run --live` performs it, where it reaches outside.
    pub live: bool,
    /// What an artifact host must be told when a page uses it.
    pub artifact: &'static [ArtifactNeed],
    /// What the Program sees when a place does not offer an input or effect and the person runs anyway.
    pub without: &'static str,
    /// The headless default (HOST.md `[host.headless]`), as the table words it.
    pub headless_default: &'static str,
    pub find: Finder,
}

/// The table. A capability leaf replaces its row's `find` (and adds the places it is not offered in).
pub const DEFS: [Def; 8] = [
    Def {
        cap: Capability::FilePick,
        kind: Kind::Input,
        offered: Offered::EVERYWHERE,
        live: true,
        artifact: &[],
        without: "the file Control is disabled",
        headless_default: "no file is given until `pick` or `drop` gives one",
        find: crate::find::file_pick,
    },
    Def {
        cap: Capability::Date,
        kind: Kind::Input,
        offered: Offered::EVERYWHERE,
        live: true,
        artifact: &[],
        without: "the wall clock is a fixed date",
        headless_default: "2026-01-01T12:00:00Z, offset 0, advancing with T",
        find: crate::find::date,
    },
    Def {
        cap: Capability::Store,
        kind: Kind::Input,
        offered: Offered::EVERYWHERE,
        live: true,
        artifact: &[ArtifactNeed::Db, ArtifactNeed::User],
        without: "nothing is kept between visits",
        headless_default: "nothing kept",
        find: crate::find::store,
    },
    Def {
        cap: Capability::FileSave,
        kind: Kind::Effect,
        offered: Offered::EVERYWHERE,
        live: true,
        artifact: &[ArtifactNeed::Downloads],
        without: "a save is refused `.notOffered`",
        headless_default: "`.done`, the file written into `--out <dir>` when given",
        find: crate::find::file_save,
    },
    Def {
        cap: Capability::Image,
        kind: Kind::Effect,
        offered: Offered::EVERYWHERE,
        live: true,
        artifact: &[],
        without: "a decode or an encode is refused `.notOffered`",
        headless_default: "PNG and JPEG, decoded and encoded by `wb`",
        find: crate::find::image,
    },
    Def {
        cap: Capability::NetCall,
        kind: Kind::Effect,
        // a plain page's browser performs it (`page_fetch`); an artifact calls nothing
        offered: Offered {
            page: true,
            artifact: false,
            headless: true,
        },
        live: true,
        artifact: &[],
        without: "a fetch is refused `.notOffered`",
        headless_default: "refused `.notOffered` unless `respond` or `--responses` answers",
        find: crate::find::net_call,
    },
    Def {
        cap: Capability::Model,
        kind: Kind::Effect,
        // an artifact's `sample`; a plain page has no model to ask
        offered: Offered {
            page: false,
            artifact: true,
            headless: true,
        },
        live: true,
        artifact: &[],
        without: "an ask is refused `.notOffered`",
        headless_default: "refused `.notOffered` unless `respond` or `--responses` answers",
        find: crate::find::model,
    },
    Def {
        cap: Capability::Tool,
        kind: Kind::Effect,
        // an artifact's `mcp`; a plain page has nothing to call with
        offered: Offered {
            page: false,
            artifact: true,
            headless: true,
        },
        live: true,
        artifact: &[],
        without: "a tool call is refused `.notOffered`",
        headless_default: "refused `.notOffered` unless `respond` or `--responses` answers",
        find: crate::find::tool,
    },
];

impl Capability {
    pub const ALL: [Capability; 8] = [
        Capability::FilePick,
        Capability::Date,
        Capability::Store,
        Capability::FileSave,
        Capability::Image,
        Capability::NetCall,
        Capability::Model,
        Capability::Tool,
    ];

    /// The name a Program's set is printed with and `--deny` takes.
    pub fn id(self) -> &'static str {
        match self {
            Capability::FilePick => "host.file.pick",
            Capability::Date => "host.date",
            Capability::Store => "host.store",
            Capability::FileSave => "host.file.save",
            Capability::Image => "host.image",
            Capability::NetCall => "host.net.call",
            Capability::Model => "host.model",
            Capability::Tool => "host.tool",
        }
    }

    pub fn parse(id: &str) -> Option<Capability> {
        Capability::ALL.into_iter().find(|c| c.id() == id)
    }

    /// This capability's row of [`DEFS`].
    pub fn def(self) -> &'static Def {
        DEFS.iter().find(|d| d.cap == self).expect("every capability has a row")
    }
}

/// The capabilities a Program or workbench uses; a workbench's is the union of its parts' (`[host.by-use]`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CapabilitySet(BTreeSet<Capability>);

impl CapabilitySet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, cap: Capability) {
        self.0.insert(cap);
    }

    pub fn contains(&self, cap: Capability) -> bool {
        self.0.contains(&cap)
    }

    pub fn extend(&mut self, other: &CapabilitySet) {
        self.0.extend(other.0.iter().copied());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = Capability> + '_ {
        self.0.iter().copied()
    }

    /// `uses: host.date, host.file.save`, or `uses: none`.
    pub fn uses_line(&self) -> String {
        self.uses_line_with(&[])
    }

    /// The line `wb check` prints for a Program that calls out: `host.net.call` once for each of `origins`, sorted.
    pub fn uses_line_with(&self, origins: &[String]) -> String {
        let scopes: Vec<(Capability, String)> = origins.iter().map(|o| (Capability::NetCall, o.clone())).collect();
        self.uses_line_scoped(&scopes)
    }

    /// The line `wb check` prints: a capability once for each of its `scopes` ([`scope_texts`]), sorted, and by its
    /// name alone where it has none.
    pub fn uses_line_scoped(&self, scopes: &[(Capability, String)]) -> String {
        if self.0.is_empty() {
            return "uses: none".to_string();
        }
        let mut ids = Vec::new();
        for cap in self.iter() {
            let mut own: Vec<&String> = scopes.iter().filter(|(c, _)| *c == cap).map(|(_, s)| s).collect();
            own.sort();
            own.dedup();
            if own.is_empty() {
                ids.push(cap.id().to_string());
            } else {
                ids.extend(own.iter().map(|s| format!("{} {s}", cap.id())));
            }
        }
        format!("uses: {}", ids.join(", "))
    }

    /// What an artifact host must be told, given the table `defs`, sorted and once each.
    pub fn artifact_needs(&self, defs: &[Def]) -> Vec<ArtifactNeed> {
        let mut needs: Vec<ArtifactNeed> = defs
            .iter()
            .filter(|d| self.contains(d.cap))
            .flat_map(|d| d.artifact.iter().copied())
            .collect();
        needs.sort();
        needs.dedup();
        needs
    }
}

/// Each destination among `destinations` as its capability and the words a card names it by.
pub fn scope_texts(destinations: &[wb_base::Value]) -> Vec<(Capability, String)> {
    let origins = crate::net::scopes(destinations).into_iter();
    let models = crate::ask::model_scopes(destinations).into_iter();
    let tools = crate::tool::tool_scopes(destinations).into_iter();
    origins
        .map(|s| (Capability::NetCall, s.to_string()))
        .chain(models.map(|s| (Capability::Model, s.to_string())))
        .chain(tools.map(|s| (Capability::Tool, s.to_string())))
        .collect()
}

impl FromIterator<Capability> for CapabilitySet {
    fn from_iter<T: IntoIterator<Item = Capability>>(iter: T) -> Self {
        CapabilitySet(iter.into_iter().collect())
    }
}
