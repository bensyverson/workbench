//! The Program's Controls as the macOS app's panel and key table: `controls_<name>.c`, the tables and the give and
//! read functions that `platform_macos_controls.c` (the engine) and `platform_macos_panel.m` (the widgets) play. The
//! Controls are read as the page reads them (`wb_ui::controls_read`, `program_controls`) and the key map is the page's
//! (`wb_ui::keys::declared_key_map`): this file decides only what C they become.

use super::{FilePort, c_string};
use crate::header::Proto;
use crate::session::Session;
use bench_check::Checked;
use bench_eval::Program as EvalProgram;
use std::fmt::Write;
use wb_ui::controls::{Control, Field, FieldDecl, FieldTy, Kind};
use wb_ui::keys::{KeyTarget, declared_key_map};
use wb_ui::render_check::program_controls;

/// The most fields of a Control the platform gives (`WBC_MAX_FIELDS` in `platform_macos_controls.h`): a record, or a
/// buttons Control, with more is left out, for the platform's value arrays hold no more.
const MAX_FIELDS: usize = 16;

/// The most held places (every button and trigger of every Control) the platform tracks (`MAX_HELD` in
/// `platform_macos_controls.c`): a Control that would pass it is left out.
const MAX_PLACES: usize = 1024;

/// A Control the app's panel does not draw, and why.
pub struct Omitted {
    pub name: String,
    pub why: String,
}

/// What the generator made of the Program's Controls.
pub struct Panel {
    /// `controls_<name>.c`.
    pub source: String,
    /// The Controls in the panel, by name (the table's order).
    pub shown: Vec<String>,
    pub omitted: Vec<Omitted>,
    /// The keys the Controls bind, as `<code> <control> <target>`.
    pub keys: Vec<String>,
}

/// A number as C writes it: the infinities (a range with no end) as the largest the panel handles.
fn cnum(x: f64) -> String {
    if x.is_nan() {
        "0.0".into()
    } else if x.is_infinite() {
        if x > 0.0 { "1e308" } else { "-1e308" }.into()
    } else {
        format!("{x:?}")
    }
}

fn cstr(s: &str) -> String {
    format!("\"{}\"", c_string(s))
}

fn zero_in(lo: f64, hi: f64) -> f64 {
    if lo.is_finite() && lo > 0.0 {
        lo
    } else if hi.is_finite() && hi < 0.0 {
        hi
    } else {
        0.0
    }
}

/// What a field shows before any record: its declared default when a literal, else the type's first.
fn first_of(d: &FieldDecl) -> Field {
    if let Some(f) = &d.default {
        return f.clone();
    }
    match &d.ty {
        FieldTy::F64 { lo, hi } => Field::Num(zero_in(*lo, *hi)),
        FieldTy::Int { lo, hi } => Field::Int(zero_in(*lo, *hi) as i64),
        FieldTy::Bool => Field::Bool(false),
        FieldTy::Member(m) => Field::Member(m.first().cloned().unwrap_or_default()),
        _ => Field::Str(String::new()),
    }
}

/// The `wbc_value` initializer of `f` for a field of type `ty`.
fn value_c(ty: &FieldTy, f: &Field) -> String {
    match (ty, f) {
        (FieldTy::F64 { .. }, f) => {
            let n = f.as_f64().unwrap_or(0.0);
            format!("{{.num = {}, .i = {}}}", cnum(n), n as i64)
        }
        (FieldTy::Int { .. }, f) => {
            let n = f.as_f64().unwrap_or(0.0);
            format!("{{.num = {}, .i = {}}}", cnum(n), n as i64)
        }
        (FieldTy::Bool, Field::Bool(b)) => format!("{{.b = {b}}}"),
        (FieldTy::Member(m), Field::Member(name)) => {
            format!("{{.member = {}}}", m.iter().position(|x| x == name).unwrap_or(0))
        }
        (FieldTy::Str, Field::Str(s)) => format!("{{.str = {}}}", cstr(s)),
        _ => "{0}".into(),
    }
}

fn ftype(ty: &FieldTy) -> Option<&'static str> {
    Some(match ty {
        FieldTy::F64 { .. } => "WBC_F_NUM",
        FieldTy::Int { .. } => "WBC_F_INT",
        FieldTy::Bool => "WBC_F_BOOL",
        FieldTy::Member(_) => "WBC_F_MEMBER",
        FieldTy::Str => "WBC_F_STR",
        _ => return None,
    })
}

/// The C type of each argument of a give (`run` first, dropped).
fn arg_types(protos: &[Proto], give: &str) -> Option<Vec<String>> {
    let p = protos.iter().find(|p| p.name == give)?;
    Some(p.params.iter().skip(1).map(|a| a.ty.clone()).collect())
}

/// The C that gives the record from `v`, one value per field: a cast to each parameter's own type.
fn give_body(c: &Control, types: &[String], give: &str) -> String {
    let mut args = String::new();
    for (i, (f, ty)) in c.schema.fields.iter().zip(types).enumerate() {
        let _ = match &f.ty {
            FieldTy::F64 { .. } => write!(args, ", ({ty})v[{i}].num"),
            FieldTy::Int { .. } => write!(args, ", ({ty})v[{i}].i"),
            FieldTy::Bool => write!(args, ", v[{i}].b"),
            FieldTy::Member(_) => write!(args, ", ({ty})v[{i}].member"),
            _ => write!(args, ", v[{i}].str"),
        };
    }
    format!("{give}(run{args})")
}

/// Why Control `c` is not in the panel, or `None` when it is.
fn why_not(c: &Control, protos: &[Proto], give: &str) -> Option<String> {
    if c.to.is_some() || !c.input {
        return Some("it has `to:`: it writes a literal into the Program's source, and an app has no source".into());
    }
    let value =
        |want: fn(&FieldTy) -> bool| c.schema.field("value").is_some_and(|f| want(&f.ty)) && c.schema.fields.len() == 1;
    if c.schema.fields.len() > MAX_FIELDS {
        return Some(format!(
            "its record has {} fields and the panel gives at most {MAX_FIELDS}",
            c.schema.fields.len()
        ));
    }
    let kind_ok = match &c.kind {
        Kind::Number { .. } => {
            c.schema
                .field("value")
                .and_then(|f| f.ty.range())
                .is_some_and(|(lo, hi)| lo.is_finite() && hi.is_finite())
                && value(|t| matches!(t, FieldTy::F64 { .. } | FieldTy::Int { .. }))
        }
        Kind::Toggle { .. } => value(|t| matches!(t, FieldTy::Bool)),
        Kind::Choice { .. } => value(|t| matches!(t, FieldTy::Member(_))),
        Kind::Text { .. } => value(|t| matches!(t, FieldTy::Str)),
        Kind::Record => c.schema.fields.iter().all(|f| ftype(&f.ty).is_some()),
        Kind::Buttons { .. } => c.schema.fields.iter().all(|f| matches!(f.ty, FieldTy::Bool)),
        Kind::Triggers { .. } => {
            // the platform gives (place: whole or f64, on: bool, pressure: f64 or whole) and fills both forms
            let ty = |i: usize| c.schema.fields.get(i).map(|f| &f.ty);
            c.schema.fields.len() == 3
                && matches!(ty(0), Some(FieldTy::Int { .. } | FieldTy::F64 { .. }))
                && matches!(ty(1), Some(FieldTy::Bool))
                && matches!(ty(2), Some(FieldTy::Int { .. } | FieldTy::F64 { .. }))
        }
        Kind::File { .. } => true,
        Kind::Vector | Kind::Color | Kind::Pick | Kind::Points { .. } => {
            return Some(format!("the panel has no `.{}` widget yet", c.kind.name()));
        }
    };
    if !kind_ok {
        return Some("its record has a field the panel does not draw (a number needs a finite range)".into());
    }
    if matches!(c.kind, Kind::File { .. }) {
        return None;
    }
    match arg_types(protos, give) {
        Some(t) if t.len() == c.schema.fields.len() => None,
        _ => Some("its give takes a form the panel does not fill".into()),
    }
}

/// Reads the Program's Controls and writes `controls_<program>.c`.
pub fn panel(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, session: &Session, files: &[FilePort]) -> Panel {
    let protos = &session.header.protos;
    let all = wb_run::language_of(ck, eval, program)
        .and_then(|l| program_controls(ck, eval, l.info.root))
        .unwrap_or_default();
    let mut included: Vec<Control> = Vec::new();
    let mut omitted = Vec::new();
    let mut places = 0usize;
    for c in all {
        let give = format!("{program}_give_{}", c.name);
        let held = match &c.kind {
            Kind::Buttons { .. } => c.schema.fields.len(),
            Kind::Triggers { count, .. } => *count,
            _ => 0,
        };
        let why = why_not(&c, protos, &give).or_else(|| {
            matches!(c.kind, Kind::File { .. })
                .then(|| (!files.iter().any(|f| f.port == c.name)).then(|| "no File input of that name".to_string()))
                .flatten()
        });
        let why = why.or_else(|| {
            (places + held > MAX_PLACES)
                .then(|| format!("it holds {held} places and the panel tracks at most {MAX_PLACES} in all"))
        });
        if why.is_none() {
            places += held;
        }
        match why {
            Some(why) => omitted.push(Omitted {
                name: c.name.clone(),
                why,
            }),
            None => included.push(c),
        }
    }
    let map = declared_key_map(&included);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "/* controls_{program}.c: the Controls of the Program `{program}` as the app's panel and key table (see
 * platform_macos_controls.h). Generated by `wb export c`; do not edit. */
#include \"platform_macos_controls.h\"
"
    );
    let mut rows = String::new();
    for (i, c) in included.iter().enumerate() {
        let give = format!("{program}_give_{}", c.name);
        let is_file = matches!(c.kind, Kind::File { .. });
        let types = arg_types(protos, &give).unwrap_or_default();
        // fields
        let mut field_rows = String::new();
        for (f, fd) in c.schema.fields.iter().enumerate() {
            let Some(t) = ftype(&fd.ty) else { continue };
            let (lo, hi) = fd.ty.range().unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
            let (members, titles, n) = match &fd.ty {
                FieldTy::Member(m) => {
                    let mem = format!("members_{i}_{f}");
                    let tit = format!("titles_{i}_{f}");
                    let list = |v: Vec<String>| v.iter().map(|s| cstr(s)).collect::<Vec<_>>().join(", ");
                    let _ = writeln!(out, "static const char *const {mem}[] = {{{}}};", list(m.clone()));
                    let _ = writeln!(
                        out,
                        "static const char *const {tit}[] = {{{}}};",
                        list(m.iter().map(|x| c.option_text(x)).collect())
                    );
                    (mem, tit, m.len())
                }
                _ => ("NULL".into(), "NULL".into(), 0),
            };
            // the first value of a one-value Control is the Control's own (its `first:`, else the record's default)
            let first = if fd.name == "value" && c.schema.fields.len() == 1 {
                c.first_value().unwrap_or_else(|| first_of(fd))
            } else {
                first_of(fd)
            };
            let first = match (&fd.ty, first) {
                (FieldTy::Int { .. }, Field::Int(n)) => Field::Int(n),
                (_, f) => f,
            };
            let _ = writeln!(
                field_rows,
                "    {{{}, {t}, {}, {}, {members}, {titles}, {n}, {}}},",
                cstr(&fd.name),
                cnum(lo),
                cnum(hi),
                value_c(&fd.ty, &first)
            );
        }
        let has_fields = !is_file && !c.schema.fields.is_empty();
        if has_fields {
            let _ = writeln!(out, "static const wbc_field fields_{i}[] = {{\n{field_rows}}};");
        }
        // the give
        if !is_file {
            let _ = writeln!(
                out,
                "static wb_status give_{i}(wb_app_run *run, const wbc_value *v) {{{}\n  return {};\n}}",
                if has_fields { "" } else { "\n  (void)v;" },
                give_body(c, &types, &give)
            );
        }
        // the read
        let mut read = "NULL".to_string();
        if let (Some(path), true) = (
            &c.shows,
            matches!(
                c.kind,
                Kind::Number { .. } | Kind::Toggle { .. } | Kind::Choice { .. } | Kind::Text { .. }
            ),
        ) {
            let expr = format!("st.{}", path.join("."));
            let body = match c.schema.fields[0].ty {
                FieldTy::F64 { .. } => format!("o->num = (double){expr};\n  o->i = (int64_t)o->num;"),
                FieldTy::Int { .. } => format!("o->i = (int64_t){expr};\n  o->num = (double)o->i;"),
                FieldTy::Bool => format!("o->b = {expr};"),
                FieldTy::Member(_) => format!("o->member = (int){expr};"),
                _ => format!(
                    "{{\n    wb_text t = {program}_String_text(run, {expr});\n    size_t n = t.len < cap ? t.len : cap - 1;\n    while (n > 0 && n < t.len && (((unsigned char)t.utf8[n]) & 0xC0) == 0x80) n--; /* cut at a character */\n    memcpy(text, t.utf8, n);\n    text[n] = 0;\n    o->str = text;\n  }}"
                ),
            };
            let _ = writeln!(
                out,
                "static bool read_{i}(wb_app_run *run, wbc_value *o, char *text, size_t cap) {{\n  {program}_State st = {program}_state(run);\n  (void)text;\n  (void)cap;\n  {body}\n  return true;\n}}"
            );
            read = format!("read_{i}");
        }
        // the row
        let (kind, extra) = match &c.kind {
            Kind::Number { .. } => ("WBC_NUMBER", String::new()),
            Kind::Toggle { .. } => ("WBC_TOGGLE", String::new()),
            Kind::Choice { .. } => ("WBC_CHOICE", String::new()),
            Kind::Text { .. } => ("WBC_TEXT", String::new()),
            Kind::Record => ("WBC_RECORD", String::new()),
            Kind::Buttons { .. } => ("WBC_BUTTONS", String::new()),
            Kind::Triggers { .. } => ("WBC_TRIGGERS", String::new()),
            _ => ("WBC_FILE", String::new()),
        };
        let _ = extra;
        let (first, count) = match &c.kind {
            Kind::Triggers { first, count, .. } => (*first, *count),
            _ => (0, 0),
        };
        let file = files.iter().position(|f| f.port == c.name).unwrap_or(0);
        let whole = matches!(c.schema.field("value").map(|f| &f.ty), Some(FieldTy::Int { .. }));
        let step = c.step().unwrap_or(0.0);
        let log = c.log_range().is_some();
        let _ = writeln!(
            rows,
            "    {{{}, {}, {}, {}, {kind}, {}, {}, {}, {}, {}, {first}, {count}, {file}, {}, {}, {read}}},",
            cstr(&c.name),
            cstr(&c.label),
            c.note.as_deref().map_or("NULL".into(), cstr),
            c.unit.as_deref().map_or("NULL".into(), cstr),
            if has_fields {
                format!("fields_{i}")
            } else {
                "NULL".to_string()
            },
            if has_fields { c.schema.fields.len() } else { 0 },
            cnum(step),
            log,
            whole,
            c.shows.is_some() && read != "NULL",
            if is_file {
                "NULL".to_string()
            } else {
                format!("give_{i}")
            },
        );
    }
    out.push_str("\nconst wbc_control wbc_controls[] = {\n");
    out.push_str(&rows);
    if included.is_empty() {
        out.push_str("    {0},\n");
    }
    let _ = writeln!(out, "}};\nconst int wbc_control_count = {};\n", included.len());
    let mut binds = String::new();
    let mut keys = Vec::new();
    for (code, hit) in &map {
        let (target, index) = match &hit.target {
            KeyTarget::Button(b) => {
                let at = match &included[hit.control].kind {
                    Kind::Buttons { buttons, .. } => buttons.iter().position(|x| x == b).unwrap_or(0),
                    _ => 0,
                };
                ("WBC_T_BUTTON", at)
            }
            KeyTarget::Trigger(i) => ("WBC_T_TRIGGER", *i),
            KeyTarget::Down => ("WBC_T_DOWN", 0),
            KeyTarget::Up => ("WBC_T_UP", 0),
            KeyTarget::Prev => ("WBC_T_PREV", 0),
            KeyTarget::Next => ("WBC_T_NEXT", 0),
            KeyTarget::Toggle => ("WBC_T_TOGGLE", 0),
        };
        let _ = writeln!(binds, "    {{{}, {}, {target}, {index}}},", cstr(code), hit.control);
        let c = &included[hit.control];
        let what = match &hit.target {
            KeyTarget::Button(b) => format!("holds the button `{b}` of `{}`", c.name),
            KeyTarget::Trigger(i) => format!("holds the trigger {} of `{}`", i + 1, c.name),
            KeyTarget::Down => format!("steps `{}` down", c.name),
            KeyTarget::Up => format!("steps `{}` up", c.name),
            KeyTarget::Prev => format!("moves `{}` to the previous option", c.name),
            KeyTarget::Next => format!("moves `{}` to the next option", c.name),
            KeyTarget::Toggle => format!("flips `{}`", c.name),
        };
        keys.push(format!("{code}: {what}"));
    }
    out.push_str("const wbc_bind wbc_binds[] = {\n");
    out.push_str(&binds);
    if map.is_empty() {
        out.push_str("    {0},\n");
    }
    let _ = writeln!(out, "}};\nconst int wbc_bind_count = {};", map.len());
    // string.h for the text read
    let out = out.replacen(
        "#include \"platform_macos_controls.h\"",
        "#include <string.h>\n\n#include \"platform_macos_controls.h\"",
        1,
    );
    Panel {
        source: out,
        shown: included.iter().map(|c| c.name.clone()).collect(),
        omitted,
        keys,
    }
}
