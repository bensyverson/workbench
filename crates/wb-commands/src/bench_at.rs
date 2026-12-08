//! `wb bench at <file> <place>`: what is at a place (bench-query's answer), as rows or one JSON line, with the findings
//! there and their edits.

use crate::bench::{diagnostics_json, parse_args, plural, shown_path, unreadable};
use crate::{Exit, Host, Output, help};
use bench_check::{Checked, FileId};
use bench_query::{Answer, DeclKind, Miss, NodeKind, Origin, Place, Site, Slot, file_by_path, offset_of, query};
use wb_base::{OffsetMap, Span, Value, canonical};

/// A place as the person wrote it, read.
enum Written<'a> {
    At { file: FileId, line: u32, column: u32 },
    Name { file: Option<FileId>, name: &'a str },
}

fn number(s: &str) -> Option<u32> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// The file a written path names: the entry by the path given, or any file by the path a finding prints for it or the
/// checker's own.
fn file_named(c: &Checked, host: &dyn Host, entry: &str, path: &str) -> Option<FileId> {
    if path == entry {
        return Some(FileId(0));
    }
    // a kit package's place as this verb prints it
    if let Some(pkg) = path.strip_prefix("kit:").and_then(|p| p.strip_suffix(".bench")) {
        return (0..c.files.len())
            .map(|i| FileId(i as u32))
            .find(|&f| matches!(bench_query::origin(c, f), Origin::Kit(p) if p == pkg));
    }
    (0..c.files.len())
        .map(|i| FileId(i as u32))
        .filter(|&f| f != c.core_file)
        .find(|&f| shown_path(c, host, f) == path)
        .or_else(|| file_by_path(c, path))
}

fn read_place<'a>(c: &Checked, host: &dyn Host, entry: &str, place: &'a str) -> Result<Written<'a>, Output> {
    let parts: Vec<&str> = place.rsplitn(3, ':').collect();
    let file = |path: &str| {
        file_named(c, host, entry, path).ok_or_else(|| {
            let files: Vec<String> = (0..c.files.len() as u32)
                .map(FileId)
                .filter(|&f| f != c.core_file)
                .map(|f| shown_path(c, host, f))
                .collect();
            Output::usage(format!(
                "`{path}` is no file of {entry}. Its files: {}.\n",
                files.join(", ")
            ))
        })
    };
    match parts.as_slice() {
        [col, line] if number(line).is_some() && number(col).is_some() => Ok(Written::At {
            file: FileId(0),
            line: number(line).unwrap_or(0),
            column: number(col).unwrap_or(0),
        }),
        [col, line, path] if number(line).is_some() && number(col).is_some() => Ok(Written::At {
            file: file(path)?,
            line: number(line).unwrap_or(0),
            column: number(col).unwrap_or(0),
        }),
        [name] => Ok(Written::Name { file: None, name }),
        _ => match place.rsplit_once(':') {
            Some((path, name)) if !name.is_empty() => Ok(Written::Name {
                file: Some(file(path)?),
                name,
            }),
            _ => Err(Output::usage(format!(
                "`{place}` is no place: write <line>:<col>, <path>:<line>:<col>, <name> or <name>.<member>. See `wb bench at --help`.\n"
            ))),
        },
    }
}

pub(crate) fn at_verb(args: &[&str], host: &dyn Host) -> Output {
    let p = match parse_args(args, "at") {
        Ok(p) => p,
        Err(o) => return o,
    };
    if p.help {
        return Output::ok(help::AT_HELP);
    }
    let [entry, place] = p.words.as_slice() else {
        return Output::usage("usage: wb bench at <file> <place> [--json]. See `wb bench at --help`.\n");
    };
    let text = match host.read_entry(entry) {
        Ok(t) => t,
        Err(e) => return unreadable(entry, &e, "at"),
    };
    let mut c = bench_check::check(entry, &text, host);
    // The findings here are the ones `wb bench check` lists, the `gpu` slot check's included.
    let gpu = crate::gpu_check::gpu_findings(&c);
    if !gpu.is_empty() {
        c.diagnostics.extend(gpu);
        c.diagnostics.sort_by_key(|d| (d.file.0, d.diagnostic.range.start));
    }
    let written = match read_place(&c, host, entry, place) {
        Ok(w) => w,
        Err(o) => return o,
    };
    let asked = match written {
        Written::At { file, line, column } => match offset_of(&c, file, line, column) {
            Some(byte) => Place::Offset { file, byte },
            None => {
                let text = &c.file(file).text;
                let size = match text.lines().nth(line.saturating_sub(1) as usize) {
                    // a column that is on the line but cuts a two-unit character (columns are UTF-16 units) is not
                    // past its end
                    Some(l) if line > 0 && (1..=l.encode_utf16().count()).contains(&(column as usize)) => {
                        return Output::usage(format!(
                            "`{place}` is in the middle of a character that takes two columns (columns count UTF-16 units): use the column before or after it.\n"
                        ));
                    }
                    Some(l) if line > 0 => format!("line {line} has {}", plural(l.encode_utf16().count(), "column")),
                    _ => plural(text.lines().count(), "line"),
                };
                return Output::usage(format!(
                    "`{place}` is past the end of {} ({size}). Lines and columns count from 1.\n",
                    shown_path(&c, host, file),
                ));
            }
        },
        Written::Name { file, name } => Place::Name { file, name },
    };
    match query(&c, asked) {
        Ok(a) => {
            let stdout = if p.json {
                canonical(&answer_json(&c, host, &text, &a)) + "\n"
            } else {
                answer_rows(&c, host, &a)
            };
            Output::ok(stdout)
        }
        Err(Miss::Nothing) => Output::fail(
            Exit::No,
            format!("nothing at {place}: blank space or a comment. Put the column on a name, a value or a call.\n"),
        ),
        Err(Miss::NotFound { near }) => {
            let hint = match near.as_slice() {
                [] => String::new(),
                names => format!(
                    " Did you mean {}?",
                    names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(" or ")
                ),
            };
            Output::fail(
                Exit::No,
                format!("no declaration of {entry} or its packages is named `{place}`.{hint}\n"),
            )
        }
        Err(Miss::Ambiguous(sites)) => {
            let list: Vec<String> = sites.iter().map(|s| format!("  {}", site_text(&c, host, s))).collect();
            let one_file = sites
                .iter()
                .all(|s| s.at.map(|(f, _)| f) == sites[0].at.map(|(f, _)| f));
            let how = if one_file {
                // a path cannot tell these apart: say where they are, the checker refuses the second
                "is declared more than once in one file (the checker refuses that; `wb bench check` says so)".to_owned()
            } else {
                format!("is declared in several files; name one as <path>:{place}")
            };
            Output::usage(format!("`{place}` {how}:\n{}\n", list.join("\n")))
        }
    }
}

fn kind_word(k: NodeKind) -> &'static str {
    match k {
        NodeKind::Literal => "literal",
        NodeKind::Name => "name",
        NodeKind::Call => "call",
        NodeKind::Step => "step",
        NodeKind::Chain => "chain",
        NodeKind::Member => "member",
        NodeKind::Case => "case",
        NodeKind::Expression => "expression",
        NodeKind::Local => "local",
        NodeKind::Field => "field",
        NodeKind::Param => "param",
        NodeKind::EnumMember => "enum member",
        NodeKind::Declaration(d) => match d {
            DeclKind::Fn => "fn",
            DeclKind::Record => "record",
            DeclKind::Enum => "enum",
            DeclKind::Union => "union",
            DeclKind::Alias => "type",
            DeclKind::Let => "let",
            DeclKind::Name => "name kind",
            DeclKind::Builder => "builder",
            DeclKind::File => "file",
            DeclKind::Language => "language",
            DeclKind::Ui => "ui",
            DeclKind::Frame => "frame",
        },
    }
}

/// `<path>:<line>:<col>` of a byte, columns from 1. A kit package is built into `wb`, with no file a reader has:
/// `kit:<package>.bench`.
fn place_of(c: &Checked, host: &dyn Host, file: FileId, byte: usize) -> String {
    let path = match bench_query::origin(c, file) {
        Origin::Kit(p) => format!("kit:{p}.bench"),
        _ => shown_path(c, host, file),
    };
    match OffsetMap::new(&c.file(file).text).position(byte) {
        Some(p) => format!("{path}:{}:{}", p.line, p.column + 1),
        None => format!("{path}:@{byte}"),
    }
}

fn site_text(c: &Checked, host: &dyn Host, s: &Site) -> String {
    match (&s.at, &s.origin) {
        (_, Origin::Core) | (None, _) => format!("core  {}", s.name),
        (Some((f, span)), _) => format!("{}  {}", place_of(c, host, *f, span.start), s.name),
    }
}

fn slot_text(s: &Slot) -> String {
    match &s.default {
        Some(d) => format!("{}.{}: {} = {d}", s.owner, s.name, s.ty),
        None => format!("{}.{}: {}", s.owner, s.name, s.ty),
    }
}

fn number_text(v: f64) -> String {
    wb_base::json::number_text(v)
}

/// The node's source, on one line and cut to 60 characters.
fn source_cut(c: &Checked, file: FileId, span: Span) -> String {
    let text = c.file(file).text.get(span.start..span.end).unwrap_or("");
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 60 {
        format!("{}...", one.chars().take(57).collect::<String>())
    } else {
        one
    }
}

fn fits_word(k: bench_query::FitsKind) -> &'static str {
    match k {
        bench_query::FitsKind::Members => "members",
        bench_query::FitsKind::Cases => "cases",
        bench_query::FitsKind::Names => "names",
        bench_query::FitsKind::Fields => "fields",
        bench_query::FitsKind::Steps => "steps",
    }
}

fn answer_rows(c: &Checked, host: &dyn Host, a: &Answer) -> String {
    let mut s = format!(
        "at {}  {}  {}\n",
        place_of(c, host, a.file, a.span.start),
        kind_word(a.kind),
        source_cut(c, a.file, a.span)
    );
    if let Some(why) = &a.degraded {
        s.push_str(&format!("degraded {why}\n"));
    }
    if let Some(t) = &a.ty {
        s.push_str(&format!("type {t}\n"));
    }
    if let Some(slot) = &a.slot {
        s.push_str(&format!("slot {}\n", slot_text(slot)));
    }
    if let Some((lo, hi)) = a.range {
        s.push_str(&format!("range {}...{}\n", number_text(lo), number_text(hi)));
    }
    if let Some(u) = &a.unit {
        s.push_str(&format!("unit {u}\n"));
    }
    if let Some(d) = &a.doc {
        let of = d.of.as_ref().map_or(String::new(), |o| format!("({o}) "));
        let mut lines = d.text.lines();
        s.push_str(&format!("doc {of}{}\n", lines.next().unwrap_or("")));
        for l in lines {
            s.push_str(&format!("    {l}\n"));
        }
    }
    if let Some(site) = &a.declared {
        s.push_str(&format!("declared {}\n", site_text(c, host, site)));
    }
    if let Some(step) = &a.step {
        let at = step
            .site
            .at
            .map_or("core".to_owned(), |(f, span)| place_of(c, host, f, span.start));
        s.push_str(&format!("step {at}  {}.{}: {}\n", step.owner, step.name, step.ty));
    }
    for r in &a.rules {
        s.push_str(&format!("rule {r}\n"));
    }
    for f in &a.fits {
        s.push_str(&format!("fits {} of {}\n", fits_word(f.kind), f.of));
        for i in &f.items {
            if i.detail.is_empty() {
                s.push_str(&format!("  {}\n", i.name));
            } else {
                s.push_str(&format!("  {}  {}\n", i.name, i.detail));
            }
        }
    }
    let map = OffsetMap::new(&c.file(a.file).text);
    let pos = |b: usize| {
        map.position(b)
            .map_or(format!("@{b}"), |p| format!("{}:{}", p.line, p.column + 1))
    };
    for &i in &a.findings {
        let d = &c.diagnostics[i].diagnostic;
        s.push_str(&format!("finding {} {} {}\n", d.code, d.severity.as_str(), d.message));
        if !d.tip.is_empty() {
            s.push_str(&format!("  tip: {}\n", d.tip));
        }
        for e in &d.edits {
            s.push_str(&format!(
                "  edit {}-{} {}  {}\n",
                pos(e.range.start),
                pos(e.range.end),
                canonical(&Value::string(e.text.as_str())),
                d.applicability.as_str()
            ));
        }
    }
    s
}

fn site_json(c: &Checked, host: &dyn Host, s: &Site) -> Value {
    let origin = match &s.origin {
        Origin::Program => "program",
        Origin::Package(_) => "package",
        Origin::Kit(_) => "kit",
        Origin::Core => "core",
    };
    let mut fields = vec![
        ("name", Value::string(s.name.as_str())),
        ("origin", Value::string(origin)),
    ];
    if let Some((f, span)) = s.at {
        fields.push(("place", Value::string(place_of(c, host, f, span.start))));
    }
    Value::object(fields)
}

fn slot_json(c: &Checked, host: &dyn Host, s: &Slot) -> Value {
    Value::object([
        ("owner", Value::string(s.owner.as_str())),
        ("name", Value::string(s.name.as_str())),
        ("type", Value::string(s.ty.as_str())),
        ("default", s.default.as_deref().map_or(Value::Null, Value::string)),
        ("declared", site_json(c, host, &s.site)),
    ])
}

fn opt(v: Option<&str>) -> Value {
    v.map_or(Value::Null, Value::string)
}

fn answer_json(c: &Checked, host: &dyn Host, entry_text: &str, a: &Answer) -> Value {
    let findings: Vec<bench_check::FileDiagnostic> = a.findings.iter().map(|&i| c.diagnostics[i].clone()).collect();
    Value::object([
        ("place", Value::string(place_of(c, host, a.file, a.span.start))),
        ("kind", Value::string(kind_word(a.kind))),
        ("text", Value::string(source_cut(c, a.file, a.span))),
        ("type", opt(a.ty.as_deref())),
        ("degraded", opt(a.degraded.as_deref())),
        ("slot", a.slot.as_ref().map_or(Value::Null, |s| slot_json(c, host, s))),
        (
            "range",
            a.range.map_or(Value::Null, |(lo, hi)| {
                Value::Array(vec![Value::Number(lo), Value::Number(hi)])
            }),
        ),
        ("unit", opt(a.unit.as_deref())),
        (
            "doc",
            a.doc.as_ref().map_or(Value::Null, |d| {
                Value::object([("text", Value::string(d.text.as_str())), ("of", opt(d.of.as_deref()))])
            }),
        ),
        (
            "declared",
            a.declared.as_ref().map_or(Value::Null, |s| site_json(c, host, s)),
        ),
        ("step", a.step.as_ref().map_or(Value::Null, |s| slot_json(c, host, s))),
        (
            "rules",
            Value::Array(a.rules.iter().map(|r| Value::string(r.as_str())).collect()),
        ),
        (
            "fits",
            Value::Array(
                a.fits
                    .iter()
                    .map(|f| {
                        Value::object([
                            ("kind", Value::string(fits_word(f.kind))),
                            ("of", Value::string(f.of.as_str())),
                            (
                                "items",
                                Value::Array(
                                    f.items
                                        .iter()
                                        .map(|i| {
                                            Value::object([
                                                ("name", Value::string(i.name.as_str())),
                                                ("detail", Value::string(i.detail.as_str())),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("findings", diagnostics_json(c, host, entry_text, &findings)),
    ])
}
