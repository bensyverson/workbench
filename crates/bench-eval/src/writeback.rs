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

/// Why a value cannot be written, with the kit's code (`the retired JS page module`'s H011 and H012).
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
    /// A value of another type than the place's: a text into a number, a `vec3` into a `vec2` (H012).
    WrongType,
}

impl WriteRefusal {
    /// `H011` for a target that cannot be written, `H012` for a write that cannot apply.
    pub fn code(self) -> &'static str {
        match self {
            WriteRefusal::NoPlace | WriteRefusal::Computed | WriteRefusal::Several => "H011",
            WriteRefusal::NotFinite
            | WriteRefusal::Changed
            | WriteRefusal::NotWhole
            | WriteRefusal::OutOfRange
            | WriteRefusal::WrongType => "H012",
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
            WriteRefusal::WrongType => "the value is not of the type the place holds",
        }
    }
}

/// The edit that writes a value, and the file it applies to.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub file: FileId,
    pub edit: Edit,
}

/// `edits`, each written alone against one text, made one batch that applies together: the inserts of several omitted
/// fields at one position (`.op()` or `.op(a: 1.0)` left them all out) become one insert, their fields joined by `, `.
/// Written apart, each carries the lead it would have as the only insert, so an empty call's would run together.
pub fn join_inserts(edits: &[Edit]) -> Vec<Edit> {
    let mut out: Vec<Edit> = Vec::new();
    for e in edits {
        let at = (e.range.start == e.range.end)
            .then(|| {
                out.iter()
                    .position(|o| o.range.start == o.range.end && o.range.start == e.range.start)
            })
            .flatten();
        match at {
            Some(i) => {
                let part = e.text.strip_prefix(", ").unwrap_or(&e.text);
                out[i].text = format!("{}, {part}", out[i].text);
            }
            None => out.push(e.clone()),
        }
    }
    out
}

/// One part of an address.
pub(crate) enum Seg {
    Field(String),
    Key(String),
    /// A quoted key: text, never a list position.
    Name(String),
}

/// `<program>.<field>[<key>].<field>` as `(program, segments)`.
pub(crate) fn parse_address(address: &str) -> Option<(&str, Vec<Seg>)> {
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
/// is written (Bench has none). Mirrors the retired JS page module's round.js.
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
    /// The calls that wrote a list field, one per item, when the address is that field itself.
    pub steps: Vec<(FileId, Span)>,
    /// The name of the record field the address ends at, when it ends at one: a step that left it out takes it as an
    /// inserted `<field>: <literal>` ([path.literal]).
    pub field: Option<String>,
    /// The `min` and `max` calls a list field takes, when the address is that field itself.
    pub count: (Option<u64>, Option<u64>),
}

impl<'a> Program<'a> {
    /// The place `address` names (`WriteRefusal::NoPlace` when it names none), several-call
    /// sites included: `Several` is the writer's to refuse.
    pub(crate) fn place(&mut self, address: &str) -> Result<Place, WriteRefusal> {
        let (program, segs) = parse_address(address).ok_or(WriteRefusal::NoPlace)?;
        let root = self.program_value(program).cloned().ok_or(WriteRefusal::NoPlace)?;
        let (projs, map_value, ty, field) = self.projections(&root, &segs).ok_or(WriteRefusal::NoPlace)?;
        let walked = self
            .m
            .site_walk(None, root.clone(), &projs)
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
        let steps = match projs.as_slice() {
            [Proj::Field(f)] => self.m.step_sites(&root, *f),
            _ => Vec::new(),
        };
        let count = match (projs.as_slice(), &root) {
            ([Proj::Field(f)], Val::Record(r)) => self
                .m
                .ck
                .builders
                .get(&r.decl)
                .and_then(|sigs| sigs.get(*f))
                .map_or((None, None), |s| (s.min, s.max)),
            _ => (None, None),
        };
        Ok(Place {
            file,
            span,
            param,
            map_value,
            at,
            ty,
            steps,
            field,
            count,
        })
    }
}

impl<'a> Program<'a> {
    /// The value the Program holds at `address` (a path value's string): what a Control with `to:` shows first, and
    /// after each edit. `None` when the address names no place of a built Program.
    pub fn value_at(&mut self, address: &str) -> Option<Val> {
        let at = self.place(address).ok()?.at;
        match &at {
            Val::Param(_, r) => r.fields.first().cloned(),
            _ => Some(at),
        }
    }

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
            steps: Vec::new(),
            field: None,
            count: (None, None),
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
            steps,
            field,
            count,
        } = place;
        let checked = self.m.ck.file(file);
        if text_of(file).as_deref() != Some(checked.text.as_str()) {
            return Err(WriteRefusal::Changed);
        }
        let is = |t: &SourceToken, s: &str| t.kind == TokenKind::Punct && &checked.text[t.start..t.end] == s;
        // `[control.auto]`: an optional place takes `none`, and while it holds `none` a value is written as the literal
        // of its inner type, which the place's type gives (there is no value to read it from).
        let optional = ty.is_some_and(|t| self.m.ck.types.optional_inner(t).is_some());
        if matches!(value, Literal::None) && !optional {
            return Err(WriteRefusal::WrongType);
        }
        let held_none = matches!(at, Val::None);
        let at = match at {
            Val::None if !matches!(value, Literal::None) => self.inner_shape(ty).ok_or(WriteRefusal::WrongType)?,
            at => at,
        };
        // A record field the step left out takes its default: the write inserts `<field>: <literal>` after the step's
        // last argument ([path.literal]).
        if let Some(field) = field.filter(|_| !param && !map_value)
            && let Some((at_pos, lead)) = omitted_slot(&checked.parsed.tokens, &checked.text, span, &field, &is)
        {
            let literal = match value {
                Literal::None => "none".to_string(),
                _ => self.fresh_literal(&at, ty, &value)?,
            };
            return Ok(Written {
                file,
                edit: Edit {
                    range: Span::new(at_pos, at_pos),
                    text: format!("{lead}{field}: {literal}"),
                },
            });
        }
        // `none` replaces the whole argument, a literal of the place's type; a value replaces the literal `none`.
        if matches!(value, Literal::None) || held_none {
            let arg = argument(&checked.parsed.tokens, &checked.text, span, param, map_value)
                .ok_or(WriteRefusal::Computed)?;
            let word = |t: &SourceToken| &checked.text[t.start..t.end];
            let text = match value {
                Literal::None if is_literal(&checked.text, &arg, &is) => "none".to_string(),
                Literal::None => return Err(WriteRefusal::Computed),
                _ => match arg.as_slice() {
                    [t] if word(t) == "none" => self.fresh_literal(&at, ty, &value)?,
                    _ => return Err(WriteRefusal::Computed),
                },
            };
            let (Some(first), Some(last)) = (arg.first(), arg.last()) else {
                return Err(WriteRefusal::Computed);
            };
            return Ok(Written {
                file,
                edit: Edit {
                    range: Span::new(first.start, last.end),
                    text,
                },
            });
        }
        if let Literal::Points(ps) = &value
            && steps.is_empty()
            && !param
            && let Some(max) = self.points_list_max(ty)
        {
            // a record's list field: one list literal, the argument the site spans
            if max.is_some_and(|m| ps.len() as u64 > m) {
                return Err(WriteRefusal::OutOfRange);
            }
            let arg = argument_of_label(&checked.parsed.tokens, span, &is);
            let (range, text) = points_list_literal(&checked.text, &arg, ps, &is)?;
            return Ok(Written {
                file,
                edit: Edit { range, text },
            });
        }
        if let Literal::Points(ps) = &value {
            // a list the builder holds to a count would no longer check (A064) with more or fewer calls
            let n = ps.len() as u64;
            if count.0.is_some_and(|m| n < m) || count.1.is_some_and(|m| n > m) {
                return Err(WriteRefusal::OutOfRange);
            }
            let (range, text) = self.points_literal(&checked.text, file, &steps, &at, ty, ps, &is)?;
            return Ok(Written {
                file,
                edit: Edit { range, text },
            });
        }
        if !matches!(value, Literal::F64(_) | Literal::Int(_)) {
            let arg = argument(&checked.parsed.tokens, &checked.text, span, param, map_value)
                .ok_or(WriteRefusal::Computed)?;
            let (range, text) = self.other_literal(&checked.text, &arg, &at, ty, &value, &is)?;
            return Ok(Written {
                file,
                edit: Edit { range, text },
            });
        }
        if matches!(
            &at,
            Val::Bool(_) | Val::Str(_) | Val::Enum(..) | Val::Vec(..) | Val::VecF(..) | Val::List(_)
        ) {
            return Err(WriteRefusal::WrongType);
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
        let digits = self.number_literal(&value, float_place, ty, param_range)?;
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

    /// A number's literal for a place: a float's digits (`2.0`) or a whole number's, held to the place's range and its
    /// integer type's width.
    fn number_literal(
        &self,
        value: &Literal,
        float_place: bool,
        ty: Option<TyId>,
        param_range: Option<(f64, f64)>,
    ) -> Result<String, WriteRefusal> {
        if float_place && matches!(value, Literal::Int(i) if i.unsigned_abs() > 1 << 53) {
            return Err(WriteRefusal::OutOfRange);
        }
        let digits = match (value.clone(), float_place) {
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
            _ => unreachable!("the number path holds a number"),
        };
        let number = match value {
            Literal::F64(v) => *v,
            Literal::Int(i) => *i as f64,
            _ => unreachable!("the number path holds a number"),
        };
        let (lo, hi) = self.holds(ty, param_range);
        if number < lo || number > hi {
            return Err(WriteRefusal::OutOfRange);
        }
        Ok(digits)
    }

    /// The literal of `value` for a place the text does not write yet (a field its step left out), held to the place
    /// as a written one is: the place's own type (the default the Program holds there) and its range.
    fn fresh_literal(&self, at: &Val, ty: Option<TyId>, value: &Literal) -> Result<String, WriteRefusal> {
        let types = &self.m.ck.types;
        match value {
            Literal::F64(_) | Literal::Int(_) => {
                let float_place = match at {
                    Val::F64(_) => true,
                    Val::Int(_) => false,
                    _ => return Err(WriteRefusal::WrongType),
                };
                self.number_literal(value, float_place, ty, None)
            }
            Literal::Bool(b) if matches!(at, Val::Bool(_)) => Ok(b.to_string()),
            Literal::Str(s) if matches!(at, Val::Str(_)) => {
                // an optional name's inner type is the name's: `Op?` written over `none` is a bare name
                let named = ty.is_some_and(|t| {
                    let t = types.optional_inner(t).unwrap_or(t);
                    matches!(types.kind(types.decay(t)), TyKind::NameKind(_) | TyKind::TypedName(..))
                });
                if !named {
                    return quoted(s);
                }
                let ident = !s.is_empty()
                    && !s.starts_with(|c: char| c.is_ascii_digit())
                    && s.chars().all(|c| c.is_alphanumeric() || c == '_');
                if ident {
                    Ok(s.clone())
                } else {
                    Err(WriteRefusal::OutOfRange)
                }
            }
            Literal::Member(m) => {
                let Val::Enum(d, _) = at else {
                    return Err(WriteRefusal::WrongType);
                };
                match self.m.ck.decl(*d) {
                    Some(DeclInfo::Enum { members }) if members.contains(m) => Ok(format!(".{m}")),
                    Some(DeclInfo::Enum { .. }) => Err(WriteRefusal::OutOfRange),
                    _ => Err(WriteRefusal::WrongType),
                }
            }
            Literal::Vec(c) => {
                if c.iter().any(|x| !x.is_finite()) {
                    return Err(WriteRefusal::NotFinite);
                }
                let ctor = match at {
                    Val::Vec(n, _) if *n as usize == c.len() => format!("vec{n}"),
                    Val::VecF(n, _) if *n as usize == c.len() => format!("vec{n}f"),
                    _ => return Err(WriteRefusal::WrongType),
                };
                let parts: Vec<String> = c.iter().map(|x| number_text(*x)).collect();
                Ok(format!("{ctor}({})", parts.join(", ")))
            }
            // a list of points is written as one call per point, never inserted as an argument
            Literal::Points(_) => Err(WriteRefusal::Computed),
            Literal::None => Ok("none".to_string()),
            Literal::Bool(_) | Literal::Str(_) => Err(WriteRefusal::WrongType),
        }
    }

    /// The `max` of a place typed `[vec2 max n]` (`Some(None)` for one with no `max`): a record's list field, whose
    /// literal is one list inside the step's call; `None` when the place is no list of `vec2`.
    fn points_list_max(&self, ty: Option<TyId>) -> Option<Option<u64>> {
        let types = &self.m.ck.types;
        match types.kind(types.decay(ty?)) {
            TyKind::List { elem, max } if matches!(types.kind(types.decay(*elem)), TyKind::Vec(2)) => Some(*max),
            _ => None,
        }
    }

    /// The edit for a whole list of points: the field's calls (`.<field>(vec2(…))`, one per point, written together)
    /// replaced by one call per new point. Refused as `Computed` when a call is no `vec2` literal or the calls are not
    /// side by side, because the text between them is not ours to move.
    #[allow(clippy::too_many_arguments)]
    fn points_literal(
        &self,
        text: &str,
        file: FileId,
        steps: &[(FileId, Span)],
        at: &Val,
        ty: Option<TyId>,
        ps: &[[f64; 2]],
        is: &dyn Fn(&SourceToken, &str) -> bool,
    ) -> Result<(Span, String), WriteRefusal> {
        if ps.iter().flatten().any(|x| !x.is_finite()) {
            return Err(WriteRefusal::NotFinite);
        }
        let types = &self.m.ck.types;
        let vec2_items = ty.is_some_and(|t| matches!(types.kind(types.decay(t)), TyKind::Vec(2)));
        if !(vec2_items && matches!(at, Val::List(_))) {
            return Err(WriteRefusal::WrongType);
        }
        let tokens = &self.m.ck.file(file).parsed.tokens;
        let mut spans: Vec<Span> = Vec::new();
        for (f, sp) in steps {
            if *f != file {
                return Err(WriteRefusal::Computed);
            }
            spans.push(*sp);
        }
        let (Some(first), Some(last)) = (spans.first().copied(), spans.last().copied()) else {
            return Err(WriteRefusal::Computed);
        };
        // `.<field>(<vec2 literal>)` each, and nothing but whitespace between one and the next
        let mut call = "";
        for (i, sp) in spans.iter().enumerate() {
            let arg = argument(tokens, text, *sp, false, false).ok_or(WriteRefusal::Computed)?;
            vec_text(text, &arg, 2, &[0.0, 0.0], is)?;
            let step = &text[sp.start..sp.end];
            let name = &step[..step.find('(').ok_or(WriteRefusal::Computed)?];
            if i == 0 {
                call = name;
            } else if name != call || !text[spans[i - 1].end..sp.start].trim().is_empty() {
                return Err(WriteRefusal::Computed);
            }
        }
        let calls: Vec<String> = ps
            .iter()
            .map(|p| format!("{call}(vec2({}, {}))", number_text(p[0]), number_text(p[1])))
            .collect();
        Ok((Span::new(first.start, last.end), calls.concat()))
    }

    /// The edit for a value that is no number: the whole argument the place's step holds, replaced by the literal of the
    /// value's own type, when the argument is a literal of that type (`true`, `"text"`, `.member`, `vec2(1.0, 2.0)`, a
    /// list of them) and the value is one the place holds.
    fn other_literal(
        &self,
        text: &str,
        arg: &[&SourceToken],
        at: &Val,
        ty: Option<TyId>,
        value: &Literal,
        is: &dyn Fn(&SourceToken, &str) -> bool,
    ) -> Result<(Span, String), WriteRefusal> {
        let (Some(first), Some(last)) = (arg.first(), arg.last()) else {
            return Err(WriteRefusal::Computed);
        };
        let range = Span::new(first.start, last.end);
        let word = |t: &SourceToken| &text[t.start..t.end];
        let types = &self.m.ck.types;
        let place = ty.map(|t| {
            let mut t = types.decay(t);
            while let TyKind::Optional(i) = types.kind(t) {
                t = types.decay(*i);
            }
            t
        });
        let out = match value {
            Literal::Bool(b) => {
                if !matches!(at, Val::Bool(_)) {
                    return Err(WriteRefusal::WrongType);
                }
                match arg {
                    [t] if matches!(word(t), "true" | "false") => b.to_string(),
                    _ => return Err(WriteRefusal::Computed),
                }
            }
            Literal::Str(s) => {
                let named = place.is_some_and(|t| matches!(types.kind(t), TyKind::NameKind(_) | TyKind::TypedName(..)));
                if !matches!(at, Val::Str(_)) {
                    return Err(WriteRefusal::WrongType);
                }
                match arg {
                    [t] if t.kind == TokenKind::Str && !named => {
                        if interpolates(word(t)) {
                            return Err(WriteRefusal::Computed);
                        }
                        quoted(s)?
                    }
                    [t] if t.kind == TokenKind::Ident && named => {
                        let ident = !s.is_empty()
                            && !s.starts_with(|c: char| c.is_ascii_digit())
                            && s.chars().all(|c| c.is_alphanumeric() || c == '_');
                        if !ident {
                            return Err(WriteRefusal::OutOfRange);
                        }
                        s.clone()
                    }
                    _ => return Err(WriteRefusal::Computed),
                }
            }
            Literal::Member(m) => {
                let Val::Enum(d, _) = at else {
                    return Err(WriteRefusal::WrongType);
                };
                let Some(DeclInfo::Enum { members }) = self.m.ck.decl(*d) else {
                    return Err(WriteRefusal::WrongType);
                };
                if !members.contains(m) {
                    return Err(WriteRefusal::OutOfRange);
                }
                match arg {
                    [dot, name] if is(dot, ".") && name.kind == TokenKind::Ident => format!(".{m}"),
                    _ => return Err(WriteRefusal::Computed),
                }
            }
            Literal::Vec(c) => {
                if c.iter().any(|x| !x.is_finite()) {
                    return Err(WriteRefusal::NotFinite);
                }
                if !matches!(at, Val::Vec(n, _) | Val::VecF(n, _) if *n as usize == c.len()) {
                    return Err(WriteRefusal::WrongType);
                }
                vec_text(text, arg, c.len(), c, is)?
            }
            Literal::Points(_) => unreachable!("a list of points takes its own path"),
            Literal::None => unreachable!("`none` takes its own path"),
            Literal::F64(_) | Literal::Int(_) => unreachable!("a number takes the number path"),
        };
        Ok((range, out))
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
                lo = lo.max(i.min() as f64);
                hi = hi.min(i.max() as f64);
            }
        }
        if let Some((l, h)) = param_range {
            lo = lo.max(l);
            hi = hi.min(h);
        }
        (lo, hi)
    }

    /// A value of an optional place's inner type, for an place that holds `none`: the literal a write puts there is
    /// judged by its type, as a held value's would be (`[control.auto]`). `None` for a type no Control writes.
    fn inner_shape(&self, ty: Option<TyId>) -> Option<Val> {
        let types = &self.m.ck.types;
        let mut t = ty?;
        while let TyKind::Optional(inner) = types.kind(t) {
            t = *inner;
        }
        Some(match types.kind(types.decay(t)) {
            TyKind::Float(_) => Val::F64(0.0),
            TyKind::Int(_) => Val::Int(0),
            TyKind::Bool => Val::Bool(false),
            TyKind::String | TyKind::NameKind(_) | TyKind::TypedName(..) => Val::Str(Rc::new(String::new())),
            TyKind::Enum(d) => Val::Enum(*d, 0),
            TyKind::Vec(n) => Val::Vec(*n, Rc::new([0.0; 4])),
            TyKind::VecF(n) => Val::VecF(*n, Rc::new([0.0; 4])),
            _ => return None,
        })
    }

    /// An address's segments as the site walk's projections: a field by its position in its
    /// builder or record, an index as the key it names (a whole number is a list position, any
    /// other text a map's name), and whether the last is a key of a map step, whose call is
    /// `.<field>(<name>, <value>)`. `None` when a field is not one the type has.
    pub(crate) fn projections(&self, root: &Val, segs: &[Seg]) -> Option<Projected> {
        let ck = self.m.ck;
        let Val::Record(r) = root else { return None };
        let mut decl: Option<DeclRef> = Some(r.decl);
        let mut out = Vec::new();
        let mut in_map = false;
        let mut ty = None;
        let mut field = None;
        let mut item_next = false;
        for seg in segs {
            match seg {
                Seg::Field(name) => {
                    let d = decl?;
                    in_map = false;
                    if let Some(steps) = ck.builders.get(&d) {
                        let i = steps.iter().position(|s| &s.name == name)?;
                        in_map = steps[i].form == StepForm::Map;
                        field = None;
                        item_next = true;
                        out.push(Proj::Field(i));
                        ty = steps[i].item;
                        // a once-step's item is its field's type without the `?`: the field's read type keeps it
                        // (`[control.auto]`)
                        if steps[i].form == StepForm::Once
                            && let Some(DeclInfo::Record { fields }) = ck.decl(d)
                            && let Some(f) = fields.iter().find(|f| &f.name == name)
                            && ck.types.optional_inner(f.ty).is_some()
                        {
                            ty = Some(f.ty);
                        }
                        decl = steps[i].item.and_then(|t| record_of(ck, t));
                    } else if let Some(DeclInfo::Record { fields }) = ck.decl(d) {
                        let i = fields.iter().position(|f| &f.name == name)?;
                        // only a field of the step's own item is an argument of its call: one of a record nested in
                        // it is not, whatever the call's labels
                        field = item_next.then(|| name.clone());
                        item_next = false;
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
        if !matches!(segs.last(), Some(Seg::Field(_))) {
            field = None;
        }
        Some((out, in_map && keyed, ty, field))
    }
}

/// An address as the site walk's projections, whether its last is a map step's key, the type of the place, and the
/// record field it ends at, if it ends at one.
type Projected = (Vec<Proj>, bool, Option<TyId>, Option<String>);

/// Where `<field>: <literal>` goes in a step the site spans when the step left `field` out: after its last argument
/// (`, ` leads it) or, in an empty call, after its `(`. `None` when the site is no step call of labeled arguments that
/// lacks the field: the argument is there, or the step's argument is no list of labels.
fn omitted_slot(
    tokens: &[SourceToken],
    text: &str,
    site: Span,
    field: &str,
    is: &dyn Fn(&SourceToken, &str) -> bool,
) -> Option<(usize, &'static str)> {
    let from = tokens.partition_point(|t| t.start < site.start);
    let ts: Vec<&SourceToken> = tokens[from..]
        .iter()
        .take_while(|t| t.end <= site.end)
        .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .collect();
    let [dot, name, open, inner @ .., close] = ts.as_slice() else {
        return None;
    };
    if !(is(dot, ".") && name.kind == TokenKind::Ident && is(open, "(") && is(close, ")")) {
        return None;
    }
    let args = split_args(inner, is);
    let labeled = |a: &Vec<&SourceToken>| a.len() >= 2 && a[0].kind == TokenKind::Ident && is(a[1], ":");
    // a map step's first argument is the entry's key, the rest are labeled (`.op(a, ratio: 1.0)`)
    let labels = match args.split_first() {
        Some((key, rest)) if !labeled(key) && !key.is_empty() => rest,
        _ => &args[..],
    };
    if !labels.iter().all(labeled) || labels.iter().any(|a| &text[a[0].start..a[0].end] == field) {
        return None;
    }
    match args.last().and_then(|a| a.last()) {
        Some(last) => Some((last.end, ", ")),
        None => Some((open.end, "")),
    }
}

/// The record or builder a type is, or holds as its items.
fn record_of(ck: &bench_check::Checked, t: TyId) -> Option<DeclRef> {
    match ck.types.kind(t) {
        TyKind::Record(d) => Some(*d),
        TyKind::List { elem, .. } | TyKind::Optional(elem) => record_of(ck, *elem),
        TyKind::Map(_, v, _) => record_of(ck, *v),
        _ => None,
    }
}

/// `<ctor>(<number>, …)` with `n` number literals as the whole of `arg`, rewritten with `c`'s components.
fn vec_text(
    text: &str,
    arg: &[&SourceToken],
    n: usize,
    c: &[f64],
    is: &dyn Fn(&SourceToken, &str) -> bool,
) -> Result<String, WriteRefusal> {
    let [ctor, open, inner @ .., close] = arg else {
        return Err(WriteRefusal::Computed);
    };
    let name = &text[ctor.start..ctor.end];
    let ctor_ok = ctor.kind == TokenKind::Ident && matches!(name, "vec2" | "vec3" | "vec2f" | "vec3f");
    if !(ctor_ok && is(open, "(") && is(close, ")")) {
        return Err(WriteRefusal::Computed);
    }
    let held = split_args(inner, is);
    if held.len() != n || held.iter().any(|a| number_of(a, is).is_none()) {
        return Err(WriteRefusal::Computed);
    }
    let parts: Vec<String> = c.iter().map(|x| number_text(*x)).collect();
    Ok(format!("{name}({})", parts.join(", ")))
}

/// Whether a text literal's source has an interpolation (a `{` not escaped).
fn interpolates(token: &str) -> bool {
    let mut chars = token.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '{' => return true,
            _ => {}
        }
    }
    false
}

/// Whether `arg` is a literal a write may replace with `none` (`[control.auto]`): a number (a minus before it too), a
/// text with no interpolation, `true`, `false`, `none`, a `.member` or a `vec2(…)`/`vec3(…)` of numbers.
fn is_literal(text: &str, arg: &[&SourceToken], is: &dyn Fn(&SourceToken, &str) -> bool) -> bool {
    let word = |t: &SourceToken| &text[t.start..t.end];
    match arg {
        [t] => match t.kind {
            TokenKind::Int | TokenKind::Float => true,
            TokenKind::Str => !interpolates(word(t)),
            TokenKind::Keyword => matches!(word(t), "true" | "false" | "none"),
            _ => false,
        },
        [dot, name] if is(dot, ".") && name.kind == TokenKind::Ident => true,
        _ => number_of(arg, is).is_some() || [2, 3].iter().any(|n| vec_text(text, arg, *n, &[0.0; 3], is).is_ok()),
    }
}

/// A text literal for `s`, escaped as the lexer reads it back; a control character it has no escape for is refused.
fn quoted(s: &str) -> Result<String, WriteRefusal> {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            c if (c as u32) < 0x20 => return Err(WriteRefusal::OutOfRange),
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

/// Where the number literal is, in the text a site spans: a whole step (`.<field>(<value>)`,
/// `.<field>(<name>, <value>)` for a map) or one argument (`<label>: <value>`). A param's literal
/// is the first argument of its `param(...)`. `None` when the argument is no literal. Also where the
/// number itself starts, after a minus.
fn literal_span(tokens: &[SourceToken], text: &str, site: Span, param: bool, map_value: bool) -> Option<(Span, usize)> {
    let is = |t: &SourceToken, s: &str| t.kind == TokenKind::Punct && &text[t.start..t.end] == s;
    number_of(&argument(tokens, text, site, param, map_value)?, &is)
}

/// The tokens of the argument a site holds: what [`literal_span`] reads a number from, and what another type's
/// literal replaces.
fn argument<'t>(
    tokens: &'t [SourceToken],
    text: &str,
    site: Span,
    param: bool,
    map_value: bool,
) -> Option<Vec<&'t SourceToken>> {
    let from = tokens.partition_point(|t| t.start < site.start);
    let ts: Vec<&'t SourceToken> = tokens[from..]
        .iter()
        .take_while(|t| t.end <= site.end)
        .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .collect();
    let is = |t: &SourceToken, s: &str| t.kind == TokenKind::Punct && &text[t.start..t.end] == s;
    // The arguments of the call a step's text is, each as its tokens.
    let mut arg: Vec<&'t SourceToken> =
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
    Some(arg)
}

/// The tokens of a labeled argument's value (`<label>: <value>`), without the label.
fn argument_of_label<'t>(
    tokens: &'t [SourceToken],
    site: Span,
    is: &dyn Fn(&SourceToken, &str) -> bool,
) -> Vec<&'t SourceToken> {
    let from = tokens.partition_point(|t| t.start < site.start);
    let mut ts: Vec<&'t SourceToken> = tokens[from..]
        .iter()
        .take_while(|t| t.end <= site.end)
        .filter(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
        .collect();
    if ts.len() >= 2 && ts[0].kind == TokenKind::Ident && is(ts[1], ":") {
        ts.drain(..2);
    }
    ts
}

/// The edit for a record's list of points: the list literal `[vec2(…), …]` replaced by one of the new points. Refused as
/// `Computed` when the argument is no list literal or an item is no `vec2` of number literals.
fn points_list_literal(
    text: &str,
    arg: &[&SourceToken],
    ps: &[[f64; 2]],
    is: &dyn Fn(&SourceToken, &str) -> bool,
) -> Result<(Span, String), WriteRefusal> {
    if ps.iter().flatten().any(|x| !x.is_finite()) {
        return Err(WriteRefusal::NotFinite);
    }
    let [open, inner @ .., close] = arg else {
        return Err(WriteRefusal::Computed);
    };
    if !(is(open, "[") && is(close, "]")) {
        return Err(WriteRefusal::Computed);
    }
    let mut items = split_args(inner, is);
    // a trailing comma leaves an empty last item
    if items.last().is_some_and(Vec::is_empty) {
        items.pop();
    }
    for item in &items {
        vec_text(text, item, 2, &[0.0, 0.0], is)?;
    }
    let parts: Vec<String> = ps
        .iter()
        .map(|p| format!("vec2({}, {})", number_text(p[0]), number_text(p[1])))
        .collect();
    Ok((Span::new(open.start, close.end), format!("[{}]", parts.join(", "))))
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
