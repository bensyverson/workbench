//! The host table's Rust half ([the design](../../../project/2026-12-12-c-export-design.md), decisions 3 and
//! 11; `c/session.c` holds the C that runs it): what a Program asks of the world, and how the generated unit
//! answers through the run's `wb_host` and never through a global.
//!
//! - **Platform calls.** bench-c's unit reads a blob through two link-time functions (`bench_blob_size`,
//!   `bench_blob_copy`). [`route_platform`] rewrites their prototypes and calls to the run's own, which find
//!   the table through the `Cx` they are given.
//! - **Kept values.** [`kept`] writes what `[host.persist]` needs of a Program with `persist` fields: the
//!   state's descriptor table, each field's node and the bytes it occupies, and a walker of the blocks it
//!   holds; [`json_unit`] is the JSON codec's text, renamed per Program, which the unit then carries.
//! - **The tail.** [`tail`] is what follows the ports in the `bs_prog` table: the Program's name, the kept
//!   fields, the state's table and the requests.

use crate::desc::{Desc, Kind};
use crate::session::{SessionError, walk_c};
use bench_check::Checked;
use bench_lir::lir::Program as LirProgram;
use bench_lir::{Shape, layout::layout};
use std::fmt::Write;
use wb_run::Language;

type Res<T> = Result<T, SessionError>;

/// The most `persist` fields the C run holds (`BS_MAX_KEPT` in `c/session.c`).
pub const MAX_KEPT: usize = 32;

/// bench-c's two platform functions, as its unit declares and calls them, and what each becomes.
const REROUTES: [(&str, &str); 4] = [
    (
        "i32 bench_blob_size(const uint8_t *hash, u32 len);",
        "BFN i32 bs_blob_size(Cx *x, const uint8_t *hash, u32 len);",
    ),
    (
        "void bench_blob_copy(const uint8_t *hash, u32 len, u32 from, uint8_t *dst, u32 n);",
        "BFN void bs_blob_copy(Cx *x, const uint8_t *hash, u32 len, u32 from, uint8_t *dst, u32 n);",
    ),
    (
        "i32 n = bench_blob_size(x->mem + hash, len);",
        "i32 n = bs_blob_size(x, x->mem + hash, len);",
    ),
    (
        "bench_blob_copy(x->mem + hash, len, from, x->mem + dst, n);",
        "bs_blob_copy(x, x->mem + hash, len, from, x->mem + dst, n);",
    ),
];

/// bench-c's unit with its platform functions made the run's: no call of a function the caller links
/// (so no global holds a blob store or a host). A unit that calls none is returned as it is; one whose
/// platform text is not the text this knows is refused, since a rewrite that missed a call would link
/// to a global.
pub fn route_platform(c: &str, platform: &[String]) -> Res<String> {
    if platform.is_empty() {
        return Ok(c.to_string());
    }
    let mut out = c.to_string();
    for (from, to) in REROUTES {
        if !out.contains(from) {
            return Err(SessionError::new(format!(
                "bench-c's platform text changed (`{from}` is gone): the export routes it through the run, so it must be taught the new text"
            )));
        }
        out = out.replace(from, to);
    }
    if out.contains("bench_blob_") {
        return Err(SessionError::new(
            "a platform call of the unit is still the link-time `bench_blob_*` after the rewrite",
        ));
    }
    Ok(out)
}

/// The JSON codec and the state hash as one piece of the unit: the descriptor's types, the codec's and the
/// hash's text, with each public name given the Program's prefix so two exports link into one program.
pub fn json_unit(prefix: &str) -> String {
    let strip = |text: &str, include: &str| {
        text.lines()
            .filter(|l| l.trim() != include)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut s = String::new();
    for name in [
        "bj_write",
        "bj_read",
        "bj_f64_text",
        "bj_parse",
        "bj_doc_parse",
        "bj_doc_empty",
        "bj_doc_has",
        "bj_doc_read",
        "bj_doc_write",
        "bj_doc_unknown",
        "bh_sha_init",
        "bh_sha_update",
        "bh_sha_final",
        "bh_state_hash",
    ] {
        let _ = writeln!(s, "#define {name} bs_{prefix}_{name}");
    }
    s.push_str(crate::HASH_H);
    s.push('\n');
    s.push_str(&strip(crate::HASH_C, "#include \"hash.h\""));
    s.push('\n');
    s.push_str(&strip(crate::json::JSON_H, "#include \"hash.h\""));
    s.push('\n');
    s.push_str(&strip(crate::json::JSON_C, "#include \"json.h\""));
    s.push('\n');
    s
}

/// The bytes a shape's own scalars and pointers occupy, from the lowest to the end of the highest.
pub fn span(shape: &Shape) -> Option<(u32, u32)> {
    let join = |a: Option<(u32, u32)>, b: Option<(u32, u32)>| match (a, b) {
        (Some((l, h)), Some((l2, h2))) => Some((l.min(l2), h.max(h2))),
        (a, b) => a.or(b),
    };
    match shape {
        Shape::Scalar { offset, mem, .. } => Some((*offset, offset + mem.bytes())),
        Shape::Pointer { offset, .. } => Some((*offset, offset + 4)),
        Shape::Fields(parts) => parts.iter().fold(None, |acc, p| join(acc, span(p))),
        Shape::Opt { offset, inner, .. } => join(Some((*offset, offset + 1)), span(inner)),
        Shape::Union { offset, mem, cases, .. } => {
            let tag = Some((*offset, offset + mem.bytes()));
            cases.iter().flatten().fold(tag, |acc, p| join(acc, span(p)))
        }
    }
}

/// The C name of the state's table (`bs_<prefix>_sd`): the run writes it into the unit always, since the kept
/// values and the record both read the state by it.
pub fn state_desc_name(prefix: &str) -> String {
    format!("bs_{prefix}_sd")
}

/// What a Program with `persist` fields adds to the unit.
pub struct Kept {
    /// The fields' walkers and the `bs_kept` table, ahead of the `bs_prog` table (the state's table is `state_desc_name`'s).
    pub code: String,
    /// The table's C name.
    pub table: String,
    pub n: usize,
}

/// The state's kept fields as C: each one's node in the state's descriptor, the bytes it occupies and a walker
/// of the blocks it holds. `None` for a Program that keeps nothing.
pub fn kept(
    ck: &Checked,
    lang: &Language,
    desc: &Desc,
    state_ty: bench_ir::TypeId,
    types: &bench_ir::TypeTable,
    lir: &LirProgram,
    prefix: &str,
) -> Res<Option<Kept>> {
    if lang.kept.is_empty() {
        return Ok(None);
    }
    if lang.kept.len() > MAX_KEPT {
        return Err(SessionError::new(format!(
            "the state keeps {} fields; the C run holds at most {MAX_KEPT}",
            lang.kept.len()
        )));
    }
    let root = desc.nodes[desc.root as usize];
    let l = layout(types, state_ty).map_err(|e| SessionError::new(format!("{e:?}")))?;
    let Shape::Fields(parts) = &l.shape else {
        return Err(SessionError::new("the state is not a record in memory"));
    };
    if root.kind != Kind::Record || usize::from(root.n) != parts.len() {
        return Err(SessionError::new(
            "the state's table and its layout do not list the same fields, so its kept fields cannot be placed",
        ));
    }
    let table = format!("bs_{prefix}_kept");
    let mut code = String::new();
    let mut rows = Vec::new();
    for (i, f) in lang.kept.iter().enumerate() {
        let at = f.index as u32;
        let named = desc.names.get((root.off + at) as usize).map(String::as_str);
        if named != Some(f.name.as_str()) || f.index >= parts.len() {
            return Err(SessionError::new(format!(
                "the kept field `{}` is not where the state's table has it",
                f.name
            )));
        }
        let node = desc.kids[(root.a + at) as usize];
        let (lo, hi) = span(&parts[f.index]).unwrap_or((0, 0));
        let _ = writeln!(code, "static void bs_{prefix}_kw{i}(Cx *x, u32 at, bs_visit f) {{");
        walk_c(&mut code, &parts[f.index], &lir.heaps, 0)?;
        code.push_str("  (void)x;\n  (void)at;\n  (void)f;\n}\n\n");
        rows.push(format!(
            "{{ {}, {node}u, {lo}u, {hi}u, bs_{prefix}_kw{i} }}",
            c_text(&f.name)
        ));
    }
    let _ = writeln!(
        code,
        "static const bs_kept {table}[] = {{\n  {}\n}};\n",
        rows.join(",\n  ")
    );
    let _ = ck;
    Ok(Some(Kept {
        code,
        table,
        n: lang.kept.len(),
    }))
}

/// A string as a C literal.
pub fn c_text(s: &str) -> String {
    let mut o = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => o.push_str("\\\""),
            b'\\' => o.push_str("\\\\"),
            0x20..=0x7e => o.push(b as char),
            b => {
                let _ = write!(o, "\\{b:03o}");
            }
        }
    }
    o.push('"');
    o
}

/// The `bs_prog` fields after the ports: the Program's name (the store's key), the kept fields, the state's
/// table and the requests (`reqs` is the name of their table, empty for none).
pub fn tail(program: &str, kept: Option<&Kept>, reqs: Option<(&str, usize)>, prefix: &str) -> String {
    let (k, kn) = match kept {
        Some(k) => (k.table.as_str(), k.n),
        None => ("NULL", 0),
    };
    let (r, rn) = reqs.unwrap_or(("NULL", 0));
    format!(
        ", {}, {k}, {kn}u, &{}_desc, {r}, {rn}u",
        c_text(program),
        state_desc_name(prefix)
    )
}
