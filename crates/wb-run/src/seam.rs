//! Seams: whether two packages' port types connect, and why not. Records on a port are matched by
//! shape (`[port.shape]`, `[settle.port-shape]`): the same fields with the same types, whatever
//! each package calls its record, in any field order, through nested records, unions (by case
//! name), enums (by member names) and exact ranges. A name kind matches only itself. A pair that
//! does not connect is refused with a coded [`Mismatch`] per difference; nothing is converted
//! lossily. Conversion and the shape hash are in [`convert`] and [`shape_hash`].
//!
//! Where the retired JS seam module's JavaScript does not map to Bench types, and what is decided here (for the
//! README, `tests/it/seams.rs` holds each):
//!
//! - **Exact, both ways.** The retired JS seam module drops a producer's extra field, fills a consumer's defaulted
//!   one, lets `'coin'` into `str` and a list into a larger `max`. Bench's rule is "the same
//!   fields with the same types", so each of those is refused (S202, S203, S204): converting would
//!   lose or invent data, and a pair connects both ways or neither. A wire that wants one of
//!   them says so in the workbench file (rename, set: S205 to S208, not built here).
//! - **No frames.** The retired JS seam module's frame tags (`point2@cell`), edges and the frame graph have no
//!   Bench type: a Bench `vec2` carries no frame. "Frame conversion" here is the record
//!   conversion across a seam. Frame math is not ported; it waits for a Bench way to tag a
//!   field with a frame (stage 4's workbench files).
//! - **Lists** and **maps** match only the same `max`, or both none. **Ranges** match only the same bounds
//!   (compared as numbers, so `-0` and `0` are one bound). **Optionals** match only optionals.
//!   Fields keep their optional or plain type: `T?` against `T` is S202.
//! - **Unions** match by case name in any order, each case's fields as a record's. A case one side
//!   lacks is S203. **Enums** match by member names in any order; a value converts by its member's
//!   name.
//! - **Names** (`name <Name>`, `<Name><T>`, `<Name>.Value`, a per-entry `<T>`) match only the same
//!   kind of the same checked program (S210): another package's `Tag` is another kind.
//! - **A function or type parameter** has no seam form (S211); the checker already refuses one
//!   inside a record, so only a bare function type reaches it.
//! - **Nesting** deeper than 256 levels is refused (S211) when a value converts or hashes: the
//!   binary decoder's limit, and a stack that cannot overflow. Types compare to 257 nested
//!   containers (deeper is S211, so a chain of thousands of records cannot overflow the stack); a
//!   record pair is visited once, so a recursive type ends.
//! - **The shape hash** is its own canonical form (`"BSH"`, version 1), not bench-rt's binary form:
//!   that form writes record, enum and union names and declaration order into its schema, so two
//!   packages' equal values would hash apart. Fields are written sorted by name; numbers are as
//!   in bench-rt (one NaN, `-0` kept); map entries stay in insertion order.
//! - **A scalar's form** is not checked when a value converts (bench-rt's values are typed by
//!   their program); a container whose value is of another shape is S212, never a panic.

mod value;

use bench_check::{Checked, DeclInfo, DeclRef, FieldSig, TyId, TyKind};
use std::collections::HashSet;
use wb_base::{Code, Severity};

pub use value::{convert, shape_hash};

/// The two types are of different kinds (a scalar against another, a record against a list...).
pub const S201: &str = "S201";
/// A record's fields differ: one side lacks a field the other has, or a field's type differs.
pub const S202: &str = "S202";
/// Enums or unions differ: the members or cases are not the same names.
pub const S203: &str = "S203";
/// Lists or maps differ in their `max`, or one has none.
pub const S204: &str = "S204";
/// Ranges differ: other bounds, or a ranged number against a plain one.
pub const S209: &str = "S209";
/// A name kind against anything but itself.
pub const S210: &str = "S210";
/// A type or value a seam cannot carry: a function, a type parameter, or nesting too deep.
pub const S211: &str = "S211";
/// A value that is not a value of the type it was given with.
pub const S212: &str = "S212";

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

/// Every code this module gives. S201 to S204 keep the retired JS workbench module's numbers and meanings; S205 to
/// S208 are the retired JS workbench module's wire codes (rename, set), not built here.
pub const SEAM_CODES: &[Code] = &[
    error(S201, "Two port types of different kinds do not connect"),
    error(
        S202,
        "Two records do not connect: a field one has and the other lacks, or a field of another type",
    ),
    error(
        S203,
        "Two enums or unions do not connect: their member or case names differ, or only one side is an enum",
    ),
    error(
        S204,
        "Two lists or maps do not connect: their `max` differs, or one has none",
    ),
    error(
        S209,
        "Two ranged numbers do not connect: other bounds, or a range against a plain number",
    ),
    error(
        S210,
        "A name kind connects only to itself (the same kind of the same program)",
    ),
    error(
        S211,
        "A type or value a seam cannot carry: a function, a type parameter, or nesting deeper than 256 levels",
    ),
    error(S212, "A value that is not of the type it was given with"),
];

/// A port type and the program that checked it.
#[derive(Clone, Copy)]
pub struct Side<'a> {
    pub ck: &'a Checked,
    pub ty: TyId,
}

impl<'a> Side<'a> {
    pub fn new(ck: &'a Checked, ty: TyId) -> Side<'a> {
        Side { ck, ty }
    }
}

/// One reason a pair does not connect: its code, the field path it is at (`p.r`, `act.move.dx`,
/// `[]` for a list's items; empty at the port itself) and a sentence naming the field and both
/// types. The producer is the first side, the consumer the second.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    pub code: &'static str,
    pub path: String,
    pub message: String,
}

/// Every reason `from` does not connect to `to`; empty when it does. The compare is symmetric in
/// what it accepts: a pair connects both ways or neither.
pub fn compare(from: Side, to: Side) -> Vec<Mismatch> {
    let mut c = Cmp {
        from: from.ck,
        to: to.ck,
        same: std::ptr::eq(from.ck, to.ck),
        seen: HashSet::new(),
        depth: 0,
        out: Vec::new(),
    };
    c.ty(from.ty, to.ty, "");
    c.out
}

struct Cmp<'a> {
    from: &'a Checked,
    to: &'a Checked,
    /// Both sides are one program: a name kind may match.
    same: bool,
    /// Record and union pairs met already, so a recursive type ends.
    seen: HashSet<(DeclRef, DeclRef)>,
    /// How many `ty` calls are open: a type is compared to a bounded depth.
    depth: usize,
    out: Vec<Mismatch>,
}

/// How many containers two types nest when they compare: a value nests 256 levels at most
/// (`value::MAX_DEPTH`), so a type deeper than this has no value a seam carries. An optional or a
/// range wraps a type without nesting it.
const MAX_TYPE_DEPTH: usize = 257;

pub(crate) fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

fn where_(path: &str) -> String {
    if path.is_empty() {
        "the port".to_string()
    } else {
        format!("`{path}`")
    }
}

fn fields_of(ck: &Checked, d: DeclRef) -> &[FieldSig] {
    match ck.decl(d) {
        Some(DeclInfo::Record { fields }) => fields,
        _ => &[],
    }
}

fn members_of(ck: &Checked, d: DeclRef) -> &[String] {
    match ck.decl(d) {
        Some(DeclInfo::Enum { members }) => members,
        _ => &[],
    }
}

fn cases_of(ck: &Checked, d: DeclRef) -> &[bench_check::CaseSig] {
    match ck.decl(d) {
        Some(DeclInfo::Union { cases }) => cases,
        _ => &[],
    }
}

fn is_name(k: &TyKind) -> bool {
    matches!(
        k,
        TyKind::NameKind(_) | TyKind::TypedName(..) | TyKind::NameValue(_) | TyKind::Entry(_)
    )
}

/// A kind a seam cannot carry.
fn is_unseamable(k: &TyKind) -> bool {
    matches!(
        k,
        TyKind::Func { .. } | TyKind::Param(_) | TyKind::Error | TyKind::Never
    )
}

impl Cmp<'_> {
    fn push(&mut self, code: &'static str, path: &str, message: String) {
        self.out.push(Mismatch {
            code,
            path: path.to_string(),
            message,
        });
    }

    fn show(&self, a: TyId, b: TyId) -> String {
        format!(
            "{} in the producer, {} in the consumer",
            self.from.types.show(a),
            self.to.types.show(b)
        )
    }

    fn ty(&mut self, a: TyId, b: TyId, path: &str) {
        let wraps = matches!(self.from.types.kind(a), TyKind::Optional(_) | TyKind::Range { .. });
        if !wraps && self.depth >= MAX_TYPE_DEPTH {
            let msg = format!(
                "{}: {}: the type nests deeper than {MAX_TYPE_DEPTH} levels, which a seam does not carry",
                where_(path),
                self.show(a, b)
            );
            return self.push(S211, path, msg);
        }
        let open = usize::from(!wraps);
        self.depth += open;
        self.ty_at(a, b, path);
        self.depth -= open;
    }

    fn ty_at(&mut self, a: TyId, b: TyId, path: &str) {
        let (ka, kb) = (self.from.types.kind(a), self.to.types.kind(b));
        let at = where_(path);
        if is_unseamable(ka) || is_unseamable(kb) {
            let msg = format!(
                "{at}: {}: a function or a type parameter is not a seam type",
                self.show(a, b)
            );
            return self.push(S211, path, msg);
        }
        if is_name(ka) || is_name(kb) {
            let same_kind = self.same && ka == kb;
            if !same_kind {
                let msg = format!(
                    "{at}: {}: a name kind connects only to itself, in the same program",
                    self.show(a, b)
                );
                self.push(S210, path, msg);
            }
            return;
        }
        match (ka, kb) {
            (TyKind::Optional(x), TyKind::Optional(y)) => self.ty(*x, *y, path),
            (
                TyKind::Range { base: x, lo, hi },
                TyKind::Range {
                    base: y,
                    lo: lo2,
                    hi: hi2,
                },
            ) => {
                self.ty(*x, *y, path);
                if f64::from_bits(*lo) != f64::from_bits(*lo2) || f64::from_bits(*hi) != f64::from_bits(*hi2) {
                    let msg = format!("{at}: {}: a range matches only the same bounds", self.show(a, b));
                    self.push(S209, path, msg);
                }
            }
            (TyKind::Range { .. }, _) | (_, TyKind::Range { .. }) => {
                let msg = format!("{at}: {}: a range matches only the same range", self.show(a, b));
                self.push(S209, path, msg);
            }
            (TyKind::List { elem: x, max: m }, TyKind::List { elem: y, max: n }) => {
                if m != n {
                    let side = |m: &Option<u64>| m.map_or("no max".to_string(), |m| format!("max {m}"));
                    let msg = format!(
                        "{at}: {}: a list has {} in the producer and {} in the consumer, and lists match only the same max",
                        self.show(a, b),
                        side(m),
                        side(n)
                    );
                    self.push(S204, path, msg);
                }
                self.ty(*x, *y, &join(path, "[]"));
            }
            (TyKind::Set(x), TyKind::Set(y)) => self.ty(*x, *y, &join(path, "[]")),
            (TyKind::Map(k, v, m), TyKind::Map(k2, v2, n)) => {
                if m != n {
                    let side = |m: &Option<u64>| m.map_or("no max".to_string(), |m| format!("max {m}"));
                    let msg = format!(
                        "{at}: {}: a map has {} in the producer and {} in the consumer, and maps match only the same max",
                        self.show(a, b),
                        side(m),
                        side(n)
                    );
                    self.push(S204, path, msg);
                }
                self.ty(*k, *k2, &join(path, "[key]"));
                self.ty(*v, *v2, &join(path, "[value]"));
            }
            (TyKind::Tuple(xs), TyKind::Tuple(ys)) => {
                if xs.len() != ys.len() {
                    let msg = format!("{at}: {}: tuples of another length", self.show(a, b));
                    return self.push(S201, path, msg);
                }
                for (i, (x, y)) in xs.iter().zip(ys).enumerate() {
                    self.ty(*x, *y, &join(path, &format!("[{i}]")));
                }
            }
            (TyKind::Record(x), TyKind::Record(y)) => self.record(*x, *y, path),
            (TyKind::Union(x), TyKind::Union(y)) => self.union(*x, *y, path),
            (TyKind::Enum(x), TyKind::Enum(y)) => self.enums(*x, *y, a, b, path),
            (TyKind::Enum(_), _) | (_, TyKind::Enum(_)) => {
                let msg = format!(
                    "{at}: {}: an enum matches only an enum with the same members",
                    self.show(a, b)
                );
                self.push(S203, path, msg);
            }
            (x, y) if x == y && !matches!(x, TyKind::Optional(_)) => {}
            _ => {
                let msg = format!("{at}: {}: different kinds of type", self.show(a, b));
                self.push(S201, path, msg);
            }
        }
    }

    fn enums(&mut self, x: DeclRef, y: DeclRef, a: TyId, b: TyId, path: &str) {
        let (ma, mb) = (members_of(self.from, x), members_of(self.to, y));
        let only_a: Vec<&str> = ma.iter().filter(|m| !mb.contains(m)).map(String::as_str).collect();
        let only_b: Vec<&str> = mb.iter().filter(|m| !ma.contains(m)).map(String::as_str).collect();
        if only_a.is_empty() && only_b.is_empty() {
            return;
        }
        let list = |v: &[&str]| v.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(", ");
        let mut parts = Vec::new();
        if !only_a.is_empty() {
            parts.push(format!("only the producer has {}", list(&only_a)));
        }
        if !only_b.is_empty() {
            parts.push(format!("only the consumer has {}", list(&only_b)));
        }
        let msg = format!(
            "{}: {}: enum members differ: {}",
            where_(path),
            self.show(a, b),
            parts.join("; ")
        );
        self.push(S203, path, msg);
    }

    /// Fields of two records or cases: those the consumer takes, then those only the producer has.
    fn fields(&mut self, fa: &[FieldSig], fb: &[FieldSig], path: &str) {
        for f in fb {
            let at = join(path, &f.name);
            match fa.iter().find(|g| g.name == f.name) {
                None => {
                    let msg = format!(
                        "field `{at}`: the consumer takes {}, which the producer's record lacks",
                        self.to.types.show(f.ty)
                    );
                    self.push(S202, &at, msg);
                }
                Some(g) => {
                    let before = self.out.len();
                    self.ty(g.ty, f.ty, &at);
                    // A kind difference at the field itself is the field's type differing.
                    for m in &mut self.out[before..] {
                        if m.code == S201 && m.path == at {
                            m.code = S202;
                        }
                    }
                }
            }
        }
        for g in fa.iter().filter(|g| !fb.iter().any(|f| f.name == g.name)) {
            let at = join(path, &g.name);
            let msg = format!(
                "field `{at}`: the producer sends {}, which the consumer's record does not take",
                self.from.types.show(g.ty)
            );
            self.push(S202, &at, msg);
        }
    }

    fn record(&mut self, x: DeclRef, y: DeclRef, path: &str) {
        if !self.seen.insert((x, y)) {
            return;
        }
        let (fa, fb) = (fields_of(self.from, x), fields_of(self.to, y));
        self.fields(fa, fb, path);
    }

    fn union(&mut self, x: DeclRef, y: DeclRef, path: &str) {
        if !self.seen.insert((x, y)) {
            return;
        }
        let (ca, cb) = (cases_of(self.from, x), cases_of(self.to, y));
        for c in cb {
            let at = join(path, &c.name);
            match ca.iter().find(|d| d.name == c.name) {
                None => {
                    let msg = format!("case `{at}`: the consumer's union has it, and the producer's does not");
                    self.push(S203, &at, msg);
                }
                Some(d) => self.fields(&d.fields, &c.fields, &at),
            }
        }
        for d in ca.iter().filter(|d| !cb.iter().any(|c| c.name == d.name)) {
            let at = join(path, &d.name);
            let msg = format!("case `{at}`: the producer's union has it, and the consumer's does not");
            self.push(S203, &at, msg);
        }
    }
}
