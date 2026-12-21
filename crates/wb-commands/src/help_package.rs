//! `wb help package <name>`: a kit package's exported signatures from its `///` doc comments. The
//! reader is an agent building a workbench from the shipped tree: it names the package's `export`s
//! as the package writes them, with the `///` docs above each, so the words are the package's own.
//! The package's files are the checker's own (built in, `bench-check`'s kit packages), so the docs
//! are the ones the `wb` that runs checks against.

use crate::bench::plural;
use crate::{Exit, Output, help};
use bench_syntax::Parsed;
use bench_syntax::ast::Decl;

/// The kit's packages, the names `use` writes, from the checker's registry.
pub(crate) fn kit_packages() -> Vec<&'static str> {
    bench_check::builtin_package_names().collect()
}

/// `wb help package <name>`: the package's exported declarations, each with its `///` doc, over the
/// files the checker loads for it.
pub(crate) fn run(name: &str) -> Output {
    if !bench_check::is_builtin_package(name) {
        let kit = kit_packages();
        let hint = help::near(name, &kit).map_or(String::new(), |n| format!(" Did you mean `wb help package {n}`?"));
        return Output::usage(format!(
            "`{name}` is no kit package. The kit's packages, each under `wb help package <name>`: {}.{}\n",
            kit.join(", "),
            hint
        ));
    }
    // The checker loads a built-in package's files before any package a host holds, from text built
    // into the binary, whatever the host says; a bare `use` pulls exactly those files in.
    let entry = format!("bench 1\nuse {name}\n");
    let c = bench_check::check(&format!("kit:{name}"), &entry, &bench_check::MemorySources::new());
    let files: Vec<_> = c.files.iter().filter(|f| f.pkg.as_deref() == Some(name)).collect();
    let mut out = format!("kit package {name} — `use {name}`, and the kit finds it with no folder.\n");
    if files.len() > 1 {
        out.push_str(&format!("Its {}:\n", plural(files.len(), "file")));
        for f in &files {
            out.push_str(&format!("  {}\n", f.path));
        }
    }
    for f in &files {
        if files.len() > 1 {
            out.push_str(&format!("\n# {}\n", f.path));
        }
        render(&mut out, &f.text, &f.parsed);
    }
    let body = out.trim_end().to_owned();
    out = format!("{body}\n");
    if let Some(topic) = guide_topic(name) {
        out.push_str(&format!("\nThe guide's page for these packages: `wb help {topic}`.\n"));
    }
    Output {
        stdout: out,
        stderr: String::new(),
        exit: Exit::Ok,
    }
}

/// The guide page that serves a kit package's topic, when one does.
fn guide_topic(name: &str) -> Option<&'static str> {
    match name {
        "host" => Some("host"),
        "csv" | "json" | "png" | "date" | "wav" => Some("data-files"),
        "text" => Some("text"),
        "regex" => Some("regex"),
        "view" => Some("views-and-controls"),
        _ => None,
    }
}

/// One file's exported declarations: each `///` doc as written, then the declaration's signature.
/// An `fn` gives its signature (up to the body's `{`); the rest give their whole declaration, so a
/// record's fields show. A `language` or `ui` block gives its head only: its hooks are a Program's
/// own, not the package's API.
fn render(out: &mut String, text: &str, parsed: &Parsed) {
    let decls = &parsed.file.decls;
    for (i, d) in decls.iter().enumerate() {
        let head = d.head();
        if !head.export {
            continue;
        }
        if let Some(doc) = &head.doc {
            out.push_str(doc.trim_end());
            out.push('\n');
        }
        let start = head.span.start;
        let end = match d {
            Decl::Fn(f) => parsed.ast.blocks[f.body.index()].span.start,
            Decl::Language { .. } | Decl::Ui { .. } => {
                let word = if matches!(d, Decl::Ui { .. }) { "ui" } else { "language" };
                out.push_str(&format!("{}{word} {}\n", kw(head), head.name));
                continue;
            }
            _ => decls.get(i + 1).map_or(text.len(), |next| next.head().span.start),
        };
        out.push_str(&cut(text.get(start..end).unwrap_or("")));
        out.push('\n');
        out.push('\n');
    }
}

/// `pub` or `export`, as the declaration writes it (an export is also public).
fn kw(head: &bench_syntax::ast::Head) -> &'static str {
    if head.export {
        "export "
    } else if head.public {
        "pub "
    } else {
        ""
    }
}

/// A declaration's source: right-trimmed line by line, with trailing blank and comment lines cut
/// (a comment after the closing `}` belongs to the next declaration's doc, not to this one).
fn cut(src: &str) -> String {
    let mut lines: Vec<&str> = src.lines().map(|l| l.trim_end()).collect();
    while matches!(lines.last(), Some(l) if l.is_empty() || l.starts_with("//")) {
        lines.pop();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help_pages;

    struct NoHost;
    impl bench_check::SourceProvider for NoHost {
        fn file(&self, _: &str) -> Option<String> {
            None
        }
        fn package(&self, _: &str) -> Option<String> {
            None
        }
    }
    impl crate::Host for NoHost {
        fn read_entry(&self, p: &str) -> Result<String, String> {
            Err(p.to_owned())
        }
        fn read_bytes(&self, p: &str) -> Result<Vec<u8>, String> {
            Err(p.to_owned())
        }
        fn write_file(&self, _: &str, _: &[u8]) -> Result<(), String> {
            Err("none".to_owned())
        }
    }

    fn help(args: &[&str]) -> Output {
        help_pages::run(args, &NoHost)
    }

    #[test]
    fn a_kit_package_prints_its_exports_with_their_docs() {
        let o = help(&["package", "csv"]);
        assert_eq!(o.exit, Exit::Ok, "{}", o.stderr);
        assert!(o.stdout.contains("kit package csv"), "{}", o.stdout);
        assert!(
            o.stdout
                .contains("export record Table { header: [String], rows: [[String]] }"),
            "{}",
            o.stdout
        );
        assert!(
            o.stdout
                .contains("A CSV file read as a table: the first row is the header, the rest are the rows."),
            "{}",
            o.stdout
        );
        assert!(
            o.stdout.contains("export fn parse(text: String) -> [[String]] fails"),
            "{}",
            o.stdout
        );
    }

    #[test]
    fn only_the_package_exports_show() {
        let o = help(&["package", "csv"]);
        assert!(
            !o.stdout.contains("endRow"),
            "an internal fn is no export: {}",
            o.stdout
        );
        assert!(
            !o.stdout.contains("Ends the row"),
            "an internal fn's doc is no export's: {}",
            o.stdout
        );
    }

    #[test]
    fn a_package_of_several_files_names_each() {
        let o = help(&["package", "json"]);
        assert_eq!(o.exit, Exit::Ok, "{}", o.stderr);
        for file in ["value.bench", "parse.bench", "print.bench"] {
            assert!(o.stdout.contains(file), "no section for {file}: {}", o.stdout);
        }
    }

    fn kit() -> Vec<&'static str> {
        bench_check::builtin_package_names().collect()
    }

    #[test]
    fn every_kit_package_renders_its_signatures() {
        for name in kit() {
            let o = help(&["package", name]);
            assert_eq!(o.exit, Exit::Ok, "{name}: {}", o.stderr);
            assert!(o.stdout.contains(&format!("kit package {name}")), "{name}");
            assert!(o.stdout.contains("export "), "{name} shows no export");
        }
    }

    #[test]
    fn a_stranger_is_a_usage_error_that_names_the_kit_packages() {
        let o = help(&["package", "tiles"]);
        assert_eq!(o.exit, Exit::Usage);
        assert!(o.stderr.contains("wb help package"), "{}", o.stderr);
        let list = format!("`wb help package <name>`: {}.", kit().join(", "));
        assert!(o.stderr.contains(&list), "not the registry's list: {}", o.stderr);
    }

    #[test]
    fn the_package_verb_page_and_the_topics_name_every_kit_package() {
        let list = format!("({})", kit().join(", "));
        for args in [&["package"][..], &["topics"][..]] {
            let o = help(args);
            let text = match args {
                ["package"] => crate::run_cli(&["package".to_owned()], &NoHost).stdout,
                _ => o.stdout,
            };
            assert!(text.contains(&list), "{args:?} lacks {list}: {text}");
        }
    }

    #[test]
    fn a_near_name_is_suggested() {
        let o = help(&["package", "csvv"]);
        assert_eq!(o.exit, Exit::Usage);
        assert!(o.stderr.contains("Did you mean `wb help package csv`?"), "{}", o.stderr);
    }

    #[test]
    fn render_gives_fns_their_signature_and_language_and_ui_their_head() {
        // No kit package exports a `language` or `ui` block today; this holds the branch's shape.
        let src = "bench 1\n\
export language App { fn init() -> int { return 0 } }\n\
export ui App { control x = .text() }\n\
fn hidden() { }\n\
/// A record.\n\
export record R { a: int }\n\
// a note after the record, for the declaration below\n\
fn after() { }\n";
        let parsed = bench_syntax::parse(src);
        let mut out = String::new();
        render(&mut out, src, &parsed);
        assert!(
            out.contains("export language App\n") && out.contains("export ui App\n"),
            "{}",
            out
        );
        assert!(out.contains("A record.\nexport record R { a: int }\n"), "{}", out);
        assert!(
            !out.contains("hidden") && !out.contains("after") && !out.contains("a note"),
            "{}",
            out
        );
    }

    #[test]
    fn an_undocumented_export_shows_its_signature_alone() {
        let src = "bench 1\nexport fn twice(n: int) -> int { return n * 2 }\n";
        let parsed = bench_syntax::parse(src);
        let mut out = String::new();
        render(&mut out, src, &parsed);
        assert_eq!(out, "export fn twice(n: int) -> int\n\n", "{out}");
    }
}
