//! The tag and attribute table is held twice, as Rust data here and as a table in VIEWS.md
//! (`[node.tags]`, `[attr.table]`), and a third time as `Tag` and `Attrs` in `packages/view`. These
//! tests compare all three, so a change to one that the others do not follow fails here.

use std::collections::BTreeSet;
use wb_ui::table::{ATTRS, AttrTy, Dom, TAGS, TagSel, attr, tag};

fn read(rel: &str) -> String {
    let path = format!("{}/../../bench/{rel}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The words between backticks in `cell`, in order.
fn ticked(cell: &str) -> Vec<String> {
    cell.split('`').skip(1).step_by(2).map(str::to_owned).collect()
}

/// The cells of each row of the first markdown table after the line that starts with `marker`.
fn table_after(text: &str, marker: &str) -> Vec<Vec<String>> {
    let mut lines = text.lines().skip_while(|l| !l.trim_start().starts_with(marker));
    lines.next().unwrap_or_else(|| panic!("no {marker}"));
    let rows: Vec<Vec<String>> = lines
        .skip_while(|l| !l.trim_start().starts_with('|'))
        .take_while(|l| l.trim_start().starts_with('|'))
        .skip(1)
        .map(|l| {
            let inner = l.trim().trim_start_matches('|').trim_end_matches('|');
            // a `|` inside backticks is no cell edge (`.select`'s union cases are not in these tables)
            inner.split(" | ").map(|c| c.trim().to_owned()).collect()
        })
        .collect();
    assert!(!rows.is_empty(), "no table after {marker}");
    rows
}

#[test]
fn the_tags_are_the_docs_table_and_the_packages_enum() {
    let views = read("VIEWS.md");
    let rows = table_after(&views, "| Kind | `Tag` members");
    let mut doc: Vec<(String, String)> = Vec::new();
    for r in &rows {
        for t in ticked(&r[1]) {
            doc.push((r[0].clone(), t));
        }
    }
    let ours: Vec<(String, String)> = TAGS
        .iter()
        .map(|t| (t.group.doc().to_owned(), t.name.to_owned()))
        .collect();
    for (group, name) in &doc {
        let found = ours.iter().find(|(_, n)| n == name);
        let (g, _) = found.unwrap_or_else(|| panic!("VIEWS.md names tag {name}, the table has none"));
        assert!(
            group.starts_with(g.as_str()),
            "{name}: the docs say {group}, the table {g}"
        );
    }
    assert_eq!(
        doc.iter().map(|d| d.1.as_str()).collect::<BTreeSet<_>>(),
        TAGS.iter().map(|t| t.name).collect::<BTreeSet<_>>(),
        "the same tags"
    );
    // the package's enum
    let bench = read("packages/view/view.bench");
    let at = bench.find("export enum Tag {").expect("enum Tag");
    let body = &bench[at..];
    let body = &body[body.find('{').expect("{") + 1..body.find('}').expect("}")];
    let members: BTreeSet<String> = body
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .flat_map(|l| l.split(','))
        .map(|m| m.trim().to_owned())
        .filter(|m| !m.is_empty())
        .collect();
    assert_eq!(
        members.iter().map(String::as_str).collect::<BTreeSet<_>>(),
        TAGS.iter().map(|t| t.name).collect::<BTreeSet<_>>(),
        "packages/view's Tag"
    );
}

/// One row of VIEWS.md's attribute table.
struct DocRow {
    names: Vec<String>,
    ty: String,
    dom: String,
    tags: String,
}

fn doc_rows() -> Vec<DocRow> {
    let views = read("VIEWS.md");
    table_after(&views, "| Attribute | Type | DOM name | Tags | Unit |")
        .into_iter()
        .map(|c| DocRow {
            names: ticked(&c[0]),
            ty: c[1].clone(),
            dom: c[2].clone(),
            tags: c[3].clone(),
        })
        .collect()
}

#[test]
fn the_attribute_names_and_their_rows_are_the_docs() {
    let rows = doc_rows();
    let doc: Vec<(usize, &str)> = rows
        .iter()
        .enumerate()
        .flat_map(|(i, r)| r.names.iter().map(move |n| (i, n.as_str())))
        .collect();
    let ours: Vec<(usize, &str)> = ATTRS.iter().map(|a| (a.row, a.name)).collect();
    assert_eq!(ours, doc, "every attribute, in the docs' order, in the docs' row");
}

#[test]
fn each_attributes_type_is_the_docs() {
    for (i, row) in doc_rows().iter().enumerate() {
        let tys = ticked(&row.ty);
        for (k, name) in row.names.iter().enumerate() {
            // `String`, `int` over four names: the last type goes on
            let want = tys.get(k).or(tys.last()).expect("a type");
            let a = attr(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(a.ty.doc(), want, "row {i}: {name}");
        }
    }
}

#[test]
fn each_attributes_dom_name_is_the_docs() {
    for row in doc_rows() {
        let words = ticked(&row.dom);
        for (k, name) in row.names.iter().enumerate() {
            let a = attr(name).expect("attr");
            let want = if row.dom.starts_with("same") {
                Dom::Same
            } else if row.dom.starts_with("present or absent") {
                Dom::Presence
            } else if row.dom.starts_with("none") {
                Dom::Kit
            } else if row.dom.starts_with("CSS") {
                Dom::Css(leak(&words[k]))
            } else if words[k] == *name {
                // the docs spell a name out where it is the attribute's own (`points`, `d`)
                Dom::Same
            } else {
                Dom::Name(leak(&words[k]))
            };
            assert_eq!(a.dom, want, "{name}");
        }
    }
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

/// The tags a docs phrase names, for the rows that do not list them.
fn phrase(p: &str) -> BTreeSet<&'static str> {
    let svg_shapes = ["rect", "circle", "ellipse", "line", "polyline", "polygon", "path"];
    let all = || TAGS.iter().map(|t| t.name);
    let set: Vec<&'static str> = match p.trim() {
        "any" | "any element of a framed view" => all().collect(),
        "any but a native control" => all()
            .filter(|n| !["input", "select", "option", "textarea", "button"].contains(n))
            .collect(),
        "HTML elements" => TAGS
            .iter()
            .filter(|t| t.ns == wb_ui::table::Ns::Html)
            .map(|t| t.name)
            .collect(),
        "SVG elements" => TAGS
            .iter()
            .filter(|t| t.ns == wb_ui::table::Ns::Svg)
            .map(|t| t.name)
            .collect(),
        "SVG shapes and text" => svg_shapes.iter().copied().chain(["text", "tspan"]).collect(),
        other => panic!("a phrase the test does not know: {other}"),
    };
    set.into_iter().collect()
}

/// The tags one cell clause names: its backticked words, or else its phrase (`SVG shapes, `text`, `g``).
fn clause(c: &str) -> BTreeSet<&'static str> {
    let mut out = BTreeSet::new();
    let words = ticked(c);
    for w in words {
        out.insert(TAGS.iter().find(|t| t.name == w).unwrap_or_else(|| panic!("{w}")).name);
    }
    let rest: String = c
        .split('`')
        .step_by(2)
        .collect::<Vec<_>>()
        .join("")
        .replace([',', ' '], "");
    if rest.starts_with("SVGshapes") && !rest.starts_with("SVGshapesandtext") {
        out.extend(["rect", "circle", "ellipse", "line", "polyline", "polygon", "path"]);
    } else if !rest.is_empty() && !rest.starts_with("also") {
        out.extend(phrase(c.split('`').next().unwrap_or("")));
    }
    out
}

#[test]
fn each_attributes_tags_are_the_docs() {
    for row in doc_rows() {
        let cell = row.tags.as_str();
        let segments: Vec<&str> = cell.split(';').collect();
        for (k, name) in row.names.iter().enumerate() {
            let a = attr(name).expect("attr");
            let want: BTreeSet<&str> = if cell.starts_with("none") {
                // a surface's attribute (`passes`): no element takes it
                BTreeSet::new()
            } else if segments.len() == row.names.len() && segments.len() > 1 && !cell.contains("also") {
                clause(segments[k])
            } else if let Some((base, extra)) = cell.split_once(';') {
                // `rect`, `svg`, `foreignObject`; `x`, `y` also `text`, `tspan`
                let (who, more) = extra.split_once("also").expect("also");
                let mut s = clause(base);
                if ticked(who).iter().any(|w| w == name) {
                    s.extend(clause(more));
                }
                s
            } else {
                clause(cell)
            };
            let got: BTreeSet<&str> = TAGS.iter().filter(|t| a.tags.takes(t)).map(|t| t.name).collect();
            assert_eq!(got, want, "{name}: {cell}");
        }
    }
}

#[test]
fn the_packages_attrs_record_has_the_tables_names_and_types() {
    let bench = read("packages/view/view.bench");
    let at = bench.find("export record Attrs {").expect("record Attrs");
    let body = &bench[at..];
    let body = &body[body.find('{').expect("{") + 1..];
    let body = &body[..body.find("\n}").expect("end")];
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in body.lines() {
        let line = line.split("//").next().unwrap_or("");
        for decl in line.split(", ").flat_map(|d| d.split(',')) {
            let Some((name, ty)) = decl.split_once(':') else {
                continue;
            };
            let ty = ty.split(" = ").next().unwrap_or("").trim().trim_end_matches('?');
            fields.push((name.trim().to_owned(), ty.to_owned()));
        }
    }
    let ours: BTreeSet<(String, String)> = ATTRS
        .iter()
        .map(|a| (a.name.to_owned(), a.ty.doc().to_owned()))
        .collect();
    assert_eq!(fields.into_iter().collect::<BTreeSet<_>>(), ours);
}

#[test]
fn a_few_placements_by_hand() {
    let on = |a: &str, t: &str| attr(a).expect("attr").tags.takes(tag(t).expect("tag").info());
    assert!(on("cx", "circle") && !on("cx", "rect"));
    assert!(on("x", "text") && on("x", "rect") && !on("width", "text"));
    assert!(on("background", "div") && !on("background", "circle"));
    assert!(on("checked", "input") && !on("checked", "select") && on("open", "details"));
    assert!(on("at", "circle") && on("on", "li") && on("on", "button"));
    assert!(!on("drag", "input") && on("drag", "li"));
    assert!(matches!(attr("on").expect("attr").ty, AttrTy::Gesture));
    assert!(matches!(attr("x").expect("attr").tags, TagSel::Only(_)));
}
