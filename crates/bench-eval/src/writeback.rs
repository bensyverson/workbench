//! Write-back (VIEWS.md `[path.literal]`, `[path.param]`): the text edit that writes a value as the
//! literal a key path's argument is, or why it cannot. The address is a path value's string
//! (`src/path.rs`); the place is found by the site walk `site(<path>)` uses (`src/site.rs`), whose
//! spans are what the checker held when it read the text, never a run-time stack.

use crate::Program;
use crate::site::Proj;
use bench_check::{DeclInfo, DeclRef, FileId, StepForm, TyId, TyKind};
use bench_rt::value::Val;
use bench_syntax::ast::Decl;
use bench_syntax::lexer::{SourceToken, TokenKind};
use std::rc::Rc;
use wb_base::{Edit, Span};

pub use wb_base::Literal;

/// Why a value cannot be written, with the kit's code (`kit/page`'s H011 and H012).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteRefusal {
    /// The address names no place of a built Program (H011).
    NoPlace,
    /// The argument is no literal: a name, a constant, arithmetic, or a field left to its default
    /// (H011).
    Computed,
    /// The call is reached more than once, by a loop or a helper, so one literal is several
    /// places' (H011).
    Several,
    /// The value is not finite (H012).
    NotFinite,
    /// The text is no longer the one the Program was built from (H012).
    Changed,
    /// A float with a fraction (or past `i64`) written into an `int` place (H012).
    NotWhole,
    /// A value the place cannot hold: past its integer type's width, outside its declared range (a
    /// field's `in`, a param's `in:`), or an `int` past 2^53 into a float place, which would change
    /// (H012). Nothing is written or clamped: the caller applies the bounds first.
    OutOfRange,
}

impl WriteRefusal {
    /// `H011` for a target that cannot be written, `H012` for a write that cannot apply.
    pub fn code(self) -> &'static str {
        match self {
            WriteRefusal::NoPlace | WriteRefusal::Computed | WriteRefusal::Several => "H011",
            WriteRefusal::NotFinite | WriteRefusal::Changed | WriteRefusal::NotWhole | WriteRefusal::OutOfRange => {
                "H012"
            }
        }
    }
}

impl WriteRefusal {
    /// What the refusal means to a person who gave a value to a param, and what to write.
    pub fn meaning(self) -> &'static str {
        match self {
            WriteRefusal::NoPlace => {
                "the name matches no param of this Program; write the param's field name (`angle`), or `<program>.<field>.value`"
            }
            WriteRefusal::Computed => {
                "the param's first argument in the file is not a literal (arithmetic, a name, or a value passed down through a `let` or a builder field), and a write needs one; write `param(<number>, in: <lo>...<hi>)` where the Program is built"
            }
            WriteRefusal::Several => {
                "the call that makes it is reached more than once (a loop or a helper), so one literal would be several places"
            }
            WriteRefusal::NotFinite => "the value is not a finite number",
            WriteRefusal::Changed => "the text is no longer the one the Program was built from",
            WriteRefusal::NotWhole => "the param is whole and the value has a fraction",
            WriteRefusal::OutOfRange => "the value is outside its `in:` range, or its type's width",
        }
    }
}

/// The edit that writes a value, and the file it applies to.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub file: FileId,
    pub edit: Edit,
}

/// One part of an address.
enum Seg {
    Field(String),
    Key(String),
    /// A quoted key: text, never a list position.
    Name(String),
}

/// `<program>.<field>[<key>].<field>` as `(program, segments)`.
fn parse_address(address: &str) -> Option<(&str, Vec<Seg>)> {
    let end = address.find(['.', '[']).unwrap_or(address.len());
    let (program, mut rest) = (&address[..end], &address[end..]);
    let mut segs = Vec::new();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('.') {
            let e = r.find(['.', '[']).unwrap_or(r.len());
            segs.push(Seg::Field(r[..e].to_string()));
            rest = &r[e..];
        } else {
            let r = rest.strip_prefix('[')?;
            let (seg, after) = parse_key(r)?;
            segs.push(seg);
            rest = after;
        }
    }
    (!program.is_empty()).then_some((program, segs))
}

/// One bracketed key, after its `[`, and what follows its `]`: a quoted key (`"…"`, with `\\` and
/// `"` escaped) is always text, a bare one is a list position when it is a whole number.
fn parse_key(r: &str) -> Option<(Seg, &str)> {
    if let Some(q) = r.strip_prefix('"') {
        let mut key = String::new();
        let mut chars = q.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => key.push(chars.next()?.1),
                '"' => {
                    let after = q[i + 1..].strip_prefix(']')?;
                    return Some((Seg::Name(key), after));
                }
                c => key.push(c),
            }
        }
        return None;
    }
    let e = r.find(']')?;
    Some((Seg::Key(r[..e].to_string()), &r[e + 1..]))
}

/// The number as a person would type it: float noise (a few ulps) is rounded away at 15
/// significant digits, a whole number keeps its `.0` so the place stays a float, and no exponent
/// is written (Bench has none). Mirrors kit/page/round.js.
fn number_text(v: f64) -> String {
    let r = if v == 0.0 {
        0.0
    } else if v.fract() == 0.0 {
        v
    } else {
        let cut: f64 = format!("{v:.14e}").parse().unwrap_or(v);
        if cut.is_finite() && (cut - v).abs() <= 8.0 * f64::EPSILON * v.abs() {
            cut
        } else {
            v
        }
    };
    let s = format!("{r}");
    if s.contains('.') { s } else { format!("{s}.0") }
}

/// Where an address lands in the text: the site's file and span, whether the place is a param's
/// `.value`, whether it is a map's value, and the value the Program holds there.
pub(crate) struct Place {
    pub file: FileId,
    pub span: Span,
    pub param: bool,
    pub map_value: bool,
    pub at: Val,
    /// The checker's type of the place, when the address's fields reach one.
    pub ty: Option<TyId>,
}

impl<'a> Program<'a> {
    /// The place `address` names (`WriteRefusal::NoPlace` when it names none), several-call
    /// sites included: `Several` is the writer's to refuse.
    pub(crate) fn place(&mut self, address: &str) -> Result<Place, WriteRefusal> {
        let (program, segs) = parse_address(address).ok_or(WriteRefusal::NoPlace)?;
        let root = self.program_value(program).cloned().ok_or(WriteRefusal::NoPlace)?;
        let (projs, map_value, ty) = self.projections(&root, &segs).ok_or(WriteRefusal::NoPlace)?;
        let walked = self
            .m
            .site_walk(None, root, &projs)
            .map_err(|_| WriteRefusal::NoPlace)?;
        let (site, used, at) = walked.ok_or(WriteRefusal::NoPlace)?;
        // A param is reached through its `.value`, which the walk does not go into.
        let param = used + 1 == projs.len()
            && match &at {
                Val::Record(r) => r.decl.file == self.m.ck.core_file,
                Val::Param(..) => true,
                _ => false,
            };
        if used != projs.len() && !param {
            return Err(WriteRefusal::NoPlace);
        }
        let Val::Int(id) = site else {
            return Err(WriteRefusal::NoPlace);
        };
        let (file, span) = usize::try_from(id)
            .ok()
            .and_then(|i| self.m.sites.get(i))
            .copied()
            .ok_or(WriteRefusal::NoPlace)?;
        Ok(Place {
            file,
            span,
            param,
            map_value,
            at,
            ty,
        })
    }
}

impl<'a> Program<'a> {
    /// The text edit that writes `value` into the Program's text at the place `address` names
    /// (a path value's string, `<program>.<field>[<i>].<field>`, or `….<param>.value`).
    /// `text_of` gives a file's current text: a write applies only to the text the Program was
    /// built from.
    pub fn write_back(
        &mut self,
        address: &str,
        value: Literal,
        text_of: &dyn Fn(FileId) -> Option<String>,
    ) -> Result<Written, WriteRefusal> {
        if let Literal::F64(v) = value
            && !v.is_finite()
        {
            return Err(WriteRefusal::NotFinite);
        }
        let place = self.place(address)?;
        if self.m.sites.iter().filter(|s| **s == (place.file, place.span)).count() > 1 {
            return Err(WriteRefusal::Several);
        }
        let range = if place.param {
            self.param_range(address).ok().flatten()
        } else {
            None
        };
        self.write_place(place, range, value, text_of)
    }

    /// The text edit that writes `value` as the first argument of the `param(...)` the entry file's top-level
    /// `let <name> = param(...)` makes: the slider a workbench file names by its `let`, wherever its parts read it.
    /// Refused as `write_back` is (`Computed` when that argument is no literal).
    pub fn write_param_let(
        &mut self,
        name: &str,
        value: Literal,
        text_of: &dyn Fn(FileId) -> Option<String>,
    ) -> Result<Written, WriteRefusal> {
        if let Literal::F64(v) = value
            && !v.is_finite()
        {
            return Err(WriteRefusal::NotFinite);
        }
        let file = FileId(0);
        let ck = self.m.ck;
        let (index, call) = ck
            .file(file)
            .parsed
            .file
            .decls
            .iter()
            .enumerate()
            .find_map(|(i, d)| match d {
                Decl::Const { head, value, .. } if head.name == name => Some((i, *value)),
                _ => None,
            })
            .ok_or(WriteRefusal::NoPlace)?;
        let at = self
            .m
            .param_refs
            .get(&DeclRef {
                file,
                index: index as u32,
            })
            .cloned()
            .filter(|v| matches!(v, Val::Param(..)))
            .ok_or(WriteRefusal::NoPlace)?;
        let span = ck.file(file).parsed.ast[call].span;
        let range = self.param_call_bounds(file, call);
        let place = Place {
            file,
            span,
            param: true,
            map_value: false,
            at,
            ty: None,
        };
        self.write_place(place, range, value, text_of)
    }

    /// The edit for `value` at a place found: the literal's token, the place's own type rules and its range.
    fn write_place(
        &mut self,
        place: Place,
        param_range: Option<(f64, f64)>,
        value: Literal,
        text_of: &dyn Fn(FileId) -> Option<String>,
    ) -> Result<Written, WriteRefusal> {
        let Place {
            file,
            span,
            param,
            map_value,
            at,
            ty,
        } = place;
        let checked = self.m.ck.file(file);
        if text_of(file).as_deref() != Some(checked.text.as_str()) {
            return Err(WriteRefusal::Changed);
        }
        let (range, num_at) = literal_span(&checked.parsed.tokens, &checked.text, span, param, map_value)
            .ok_or(WriteRefusal::Computed)?;
        // The place's own type rules (`[num.literal-place]`: `40` in an `f64` place is a float, so the
        // token's form says nothing): the value the Program holds there is the checker's type for it.
        let held = match &at {
            Val::Record(r) | Val::Param(_, r) if param => r.fields.first().unwrap_or(&at),
            v => v,
        };
        let float_place = match held {
            Val::F64(_) => true,
            Val::Int(_) => false,
            _ => checked
                .parsed
                .tokens
                .iter()
                .find(|t| t.start == num_at)
                .is_some_and(|t| t.kind == TokenKind::Float),
        };
        if float_place && matches!(value, Literal::Int(i) if i.unsigned_abs() > 1 << 53) {
            return Err(WriteRefusal::OutOfRange);
        }
        let digits = match (value, float_place) {
            (Literal::F64(v), true) => number_text(v),
            (Literal::Int(i), true) => number_text(i as f64),
            (Literal::Int(i), false) => i.to_string(),
            (Literal::F64(v), false) => {
                // 2^63 is the first float past i64::MAX.
                if v.fract() != 0.0 || !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&v) {
                    return Err(WriteRefusal::NotWhole);
                }
                (v as i64).to_string()
            }
        };
        let number = match value {
            Literal::F64(v) => v,
            Literal::Int(i) => i as f64,
        };
        let (lo, hi) = self.holds(ty, param_range);
        if number < lo || number > hi {
            return Err(WriteRefusal::OutOfRange);
        }
        // A minus and its number may have a comment between them: the comment stays.
        let gap = &checked.text[range.start..num_at];
        let gap = gap.strip_prefix('-').filter(|g| !g.trim().is_empty()).unwrap_or("");
        let text = match digits.strip_prefix('-') {
            Some(abs) => format!("-{gap}{abs}"),
            None => format!("{gap}{digits}"),
        };
        Ok(Written {
            file,
            edit: Edit { range, text },
        })
    }

    /// What a place of type `ty` holds: its integer type's width and its declared `in` range, and a
    /// param's `in:` range, intersected. Infinite ends for a float with none, or a type not known.
    fn holds(&self, ty: Option<TyId>, param_range: Option<(f64, f64)>) -> (f64, f64) {
        let types = &self.m.ck.types;
        let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
        if let Some(mut t) = ty {
            while let TyKind::Optional(inner) = types.kind(t) {
                t = *inner;
            }
            if let Some((_, l, h)) = types.range_of(t) {
                (lo, hi) = (l, h);
            }
            if let Some(i) = types.int_ty(types.decay(t)) {
                lo = lo.max(i.min());
                hi = hi.min(i.max());
            }
        }
        if let Some((l, h)) = param_range {
            lo = lo.max(l);
            hi = hi.min(h);
        }
        (lo, hi)
    }

    /// An address's segments as the site walk's projections: a field by its position in its
    /// builder or record, an index as the key it names (a whole number is a list position, any
    /// other text a map's name), and whether the last is a key of a map step, whose call is
    /// `.<field>(<name>, <value>)`. `None` when a field is not one the type has.
    fn projections(&self, root: &Val, segs: &[Seg]) -> Option<(Vec<Proj>, bool, Option<TyId>)> {
        let ck = self.m.ck;
        let Val::Record(r) = root else { return None };
        let mut decl: Option<DeclRef> = Some(r.decl);
        let mut out = Vec::new();
        let mut in_map = false;
        let mut ty = None;
        for seg in segs {
            match seg {
                Seg::Field(name) => {
                    let d = decl?;
                    in_map = false;
                    if let Some(steps) = ck.builders.get(&d) {
                        let i = steps.iter().position(|s| &s.name == name)?;
                        in_map = steps[i].form == StepForm::Map;
                        out.push(Proj::Field(i));
                        ty = steps[i].item;
                        decl = steps[i].item.and_then(|t| record_of(ck, t));
                    } else if let Some(DeclInfo::Record { fields }) = ck.decl(d) {
                        let i = fields.iter().position(|f| &f.name == name)?;
                        out.push(Proj::Field(i));
                        ty = Some(fields[i].ty);
                        decl = record_of(ck, fields[i].ty);
                    } else {
                        return None;
                    }
                }
                Seg::Name(k) => out.push(Proj::Key(Val::Str(Rc::new(k.clone())))),
                Seg::Key(k) => out.push(Proj::Key(match k.parse::<i64>() {
                    Ok(i) => Val::Int(i),
                    Err(_) => Val::Str(Rc::new(k.clone())),
                })),
            }
        }
        let keyed = matches!(segs.last(), Some(Seg::Key(_) | Seg::Name(_)));
        Some((out, in_map && keyed, ty))
    }
}

/// The record or builder a type is, or holds as its items.
fn record_of(ck: &bench_check::Checked, t: TyId) -> Option<DeclRef> {
    match ck.types.kind(t) {
        TyKind::Record(d) => Some(*d),
        TyKind::List { elem, .. } | TyKind::Optional(elem) => record_of(ck, *elem),
        TyKind::Map(_, v) => record_of(ck, *v),
        _ => None,
    }
}

/// Where the number literal is, in the text a site spans: a whole step (`.<field>(<value>)`,
/// `.<field>(<name>, <value>)` for a map) or one argument (`<label>: <value>`). A param's literal
/// is the first argument of its `param(...)`. `None` when the argument is no literal. Also where the
/// number itself starts, after a minus.
fn literal_span(tokens: &[SourceToken], text: &str, site: Span, param: bool, map_value: bool) -> Option<(Span, usize)> {
    let from = tokens.partition_point(|t| t.start < site.start);
    let ts: Vec<&SourceToken> = tokens[from..]
        .iter()
        .take_while(|t| t.end <= site.end)
        .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .collect();
    let is = |t: &SourceToken, s: &str| t.kind == TokenKind::Punct && &text[t.start..t.end] == s;
    // The arguments of the call a step's text is, each as its tokens.
    let mut arg: Vec<&SourceToken> =
        if ts.len() >= 3 && is(ts[0], ".") && ts[1].kind == TokenKind::Ident && is(ts[2], "(") {
            let inner = &ts[3..ts.len().checked_sub(1)?];
            let args = split_args(inner, &is);
            let pick = if map_value { 1 } else { 0 };
            let a = args.get(pick)?.clone();
            // A labeled argument of a step is a record item's field the Program left to its default.
            if a.len() >= 2 && a[0].kind == TokenKind::Ident && is(a[1], ":") {
                return None;
            }
            a
        } else {
            ts
        };
    // `<label>: <value>`
    if arg.len() >= 2 && arg[0].kind == TokenKind::Ident && is(arg[1], ":") {
        arg.drain(..2);
    }
    if param {
        // `param(<value>, in: ...)`
        if !(arg.len() >= 3
            && arg[0].kind == TokenKind::Ident
            && &text[arg[0].start..arg[0].end] == "param"
            && is(arg[1], "("))
        {
            return None;
        }
        let inner = &arg[2..];
        arg = split_args(inner, &is).into_iter().next()?;
    }
    number_of(&arg, &is)
}

/// The tokens of each top-level, comma-separated argument.
fn split_args<'t>(ts: &[&'t SourceToken], is: &dyn Fn(&SourceToken, &str) -> bool) -> Vec<Vec<&'t SourceToken>> {
    let (mut out, mut cur, mut depth) = (Vec::new(), Vec::new(), 0i32);
    for t in ts {
        if is(t, "(") || is(t, "[") || is(t, "{") {
            depth += 1;
        } else if is(t, ")") || is(t, "]") || is(t, "}") {
            depth -= 1;
        }
        if depth == 0 && is(t, ",") {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(*t);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A number literal, with an optional minus, as the whole of `ts`.
fn number_of(ts: &[&SourceToken], is: &dyn Fn(&SourceToken, &str) -> bool) -> Option<(Span, usize)> {
    let is_num = |t: &SourceToken| matches!(t.kind, TokenKind::Int | TokenKind::Float);
    match ts {
        [n] if is_num(n) => Some((Span::new(n.start, n.end), n.start)),
        [m, n] if is(m, "-") && is_num(n) => Some((Span::new(m.start, n.end), n.start)),
        _ => None,
    }
}
