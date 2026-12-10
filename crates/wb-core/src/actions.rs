//! What an action gives, read from the values the `view` package's `Gives` and `Step` unions make (VIEWS.md "Actions"). Names,
//! not positions: the case and field names come from the checked program, as `wb_ui::read` does for nodes.

use bench_check::{Checked, DeclInfo, FieldSig};
use bench_rt::{Budget, Rec, Val};

/// The budget of one slice of a `Step` action (VIEWS.md `[action.slices]`): the run worker plays nothing while it runs, so a
/// slice is a small piece of work, a tenth of what a run's hook is given.
pub const SLICE_BUDGET: Budget = Budget {
    steps: 1_000_000,
    depth: 372,
    cells: 1_000_000,
};

/// The budget of a one-call `Gives` action: the whole file or edit list in one call, and no Cancel short of the page's
/// watchdog, so it is held to less than a run's hook (10 million steps) and more than one slice.
pub const GIVES_BUDGET: Budget = Budget {
    steps: 4_000_000,
    depth: 372,
    cells: 4_000_000,
};

/// One edit an action asks for: the address of a place in the Program and the value as it prints.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub target: String,
    pub value: String,
}

/// What one call gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Gives {
    /// A text file, saved as UTF-8.
    Text {
        name: String,
        kind: String,
        text: String,
    },
    Bytes {
        name: String,
        kind: String,
        bytes: Vec<u8>,
    },
    Edits(Vec<Edit>),
    /// No file and no edit, and why.
    Nothing(String),
}

/// What one slice gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// More to do, this far along (0 to 1).
    More(f64),
    Finished(Gives),
}

fn case<'c>(ck: &'c Checked, rec: &Rec) -> Option<(&'c str, &'c [FieldSig])> {
    match ck.decl(rec.decl)? {
        DeclInfo::Union { cases } => {
            let c = cases.get(rec.index as usize)?;
            Some((c.name.as_str(), c.fields.as_slice()))
        }
        _ => None,
    }
}

fn field<'v>(values: &'v [Val], sigs: &[FieldSig], name: &str) -> Option<&'v Val> {
    values.get(sigs.iter().position(|f| f.name == name)?)
}

fn string(v: Option<&Val>) -> Option<String> {
    match v? {
        Val::Str(s) => Some((**s).clone()),
        _ => None,
    }
}

/// A `Gives` value.
pub fn read_gives(ck: &Checked, v: &Val) -> Result<Gives, String> {
    let bad = || format!("an action gave {}, which is no `Gives`", v.show());
    let Val::Case(rec) = v else { return Err(bad()) };
    let (name, sigs) = case(ck, rec).ok_or_else(bad)?;
    let get = |f: &str| field(&rec.fields, sigs, f);
    match name {
        "text" => Ok(Gives::Text {
            name: string(get("name")).ok_or_else(bad)?,
            kind: string(get("type")).ok_or_else(bad)?,
            text: string(get("text")).ok_or_else(bad)?,
        }),
        "bytes" => {
            let bytes = match get("bytes") {
                Some(Val::Bytes(b)) => b.to_vec(),
                Some(Val::List(items)) => items
                    .iter()
                    .map(|b| match b {
                        Val::Int(i) => u8::try_from(*i).map_err(|_| bad()),
                        _ => Err(bad()),
                    })
                    .collect::<Result<Vec<u8>, String>>()?,
                _ => return Err(bad()),
            };
            Ok(Gives::Bytes {
                name: string(get("name")).ok_or_else(bad)?,
                kind: string(get("type")).ok_or_else(bad)?,
                bytes,
            })
        }
        "edits" => {
            let Some(Val::List(items)) = get("changes") else {
                return Err(bad());
            };
            let mut out = Vec::new();
            for e in items.iter() {
                let Val::Record(r) = e else { return Err(bad()) };
                // an `Edit` is a record of two strings, target first
                // the value is a string the Program printed; an interpolation of a lone number may arrive as the number
                match r.fields.as_slice() {
                    [Val::Str(t), Val::Str(x)] => out.push(Edit {
                        target: (**t).clone(),
                        value: (**x).clone(),
                    }),
                    [Val::Str(t), n @ (Val::F64(_) | Val::Int(_))] => out.push(Edit {
                        target: (**t).clone(),
                        value: n.show(),
                    }),
                    _ => return Err(bad()),
                }
            }
            Ok(Gives::Edits(out))
        }
        "nothing" => Ok(Gives::Nothing(string(get("why")).ok_or_else(bad)?)),
        _ => Err(bad()),
    }
}

/// A `Step` value.
pub fn read_step(ck: &Checked, v: &Val) -> Result<Step, String> {
    let bad = || format!("an action gave {}, which is no `Step`", v.show());
    let Val::Case(rec) = v else { return Err(bad()) };
    let (name, sigs) = case(ck, rec).ok_or_else(bad)?;
    match (
        name,
        field(&rec.fields, sigs, if name == "more" { "progress" } else { "gives" }),
    ) {
        ("more", Some(Val::F64(p))) => Ok(Step::More(p.clamp(0.0, 1.0))),
        ("finished", Some(g)) => read_gives(ck, g).map(Step::Finished),
        _ => Err(bad()),
    }
}
