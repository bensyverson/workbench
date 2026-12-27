//! `wb help [<topic>]`: the guide's pages served from the binary, so the words a shell agent reads are the words of the
//! `wb` it runs. Pages are compiled in from `guide/`; nothing is fetched and no version can disagree.

use crate::{Host, Output, help, help_codes, run_cli};

/// One guide page: the topic that serves it, what it is for and its text.
pub(crate) struct Page {
    pub topic: &'static str,
    pub about: &'static str,
    pub text: &'static str,
}

macro_rules! page {
    ($topic:literal, $path:literal, $about:literal) => {
        Page {
            topic: $topic,
            about: $about,
            text: include_str!(concat!("../../../guide/", $path)),
        }
    };
}

/// Every page of `guide/` a reader gets (`guide/README.md` is for the people who edit the pages). The test over the
/// folder fails when a page is added there and not here.
pub(crate) const PAGES: &[Page] = &[
    page!(
        "setup",
        "SETUP.md",
        "what wb is for, and which page to read where you are"
    ),
    page!(
        "start",
        "start.md",
        "the shape of a project, Bench's differences from JavaScript, the loop"
    ),
    page!(
        "shell",
        "places/shell.md",
        "working with files and a shell: what each wb command prints"
    ),
    page!(
        "artifact",
        "places/artifact.md",
        "working in a Claude artifact with create_from_type"
    ),
    page!(
        "chat",
        "places/chat.md",
        "working with neither a shell nor an artifact tool"
    ),
    page!(
        "recipes",
        "topics/recipes.md",
        "a goal, the shortest checked code, the command that shows it"
    ),
    page!("traps", "topics/traps.md", "code that checks and still misbehaves"),
    page!(
        "views-and-controls",
        "topics/views-and-controls.md",
        "any view, slider, click, form or Control"
    ),
    page!(
        "drawing",
        "topics/drawing.md",
        "a drawing in your units, handles, tables, layout"
    ),
    page!(
        "plots",
        "topics/plots.md",
        "a plot: a curve from the Program, a series as it runs"
    ),
    page!(
        "simulation",
        "topics/simulation.md",
        "a button, a drag that sets a run, a fading trail"
    ),
    page!("audio", "topics/audio.md", "sound, or keys and MIDI that play notes"),
    page!("gpu", "topics/gpu.md", "a picture computed per pixel"),
    page!(
        "limits",
        "topics/limits.md",
        "what a workbench cannot do, and how much fits in a frame"
    ),
    page!(
        "host",
        "topics/host.md",
        "a person's own file, today's date, memory between visits, saving; csv, json, png, date, wav"
    ),
    page!(
        "outside",
        "topics/outside.md",
        "call an origin, ask a model, call a tool; a person's yes to a write; canned answers"
    ),
    page!(
        "composing",
        "topics/composing.md",
        "several packages or parts in one page"
    ),
    page!("testing", "topics/testing.md", "proof it works: logs, samples, presets"),
    page!(
        "book",
        "topics/book.md",
        "a Quick Start and a full book: when to offer, how to write and check them"
    ),
    page!(
        "data-files",
        "topics/data-files.md",
        "a catalog, data files, a button that saves a file"
    ),
    page!(
        "text",
        "topics/text.md",
        "case mapping and caseless search: lower, upper, fold, find"
    ),
    page!(
        "regex",
        "topics/regex.md",
        "patterns over text: compile, find, matches, replace; the checked subset"
    ),
    page!(
        "batch",
        "topics/batch.md",
        "headless work, no page: a sweep, a render, a long run; the C engine; a result to a file"
    ),
    page!(
        "native",
        "topics/native.md",
        "a command-line tool or native program: `wb export c`, the header as the API, the cc line, the record"
    ),
];

/// The topics, one row each.
fn topics() -> String {
    let width = PAGES.iter().map(|p| p.topic.len()).max().unwrap_or(0);
    let mut out = String::from("wb help <topic> prints a page of the guide:\n\n");
    for p in PAGES {
        out.push_str(&format!("  {:width$}  {}\n", p.topic, p.about));
    }
    for (topic, about) in GENERATED {
        out.push_str(&format!("  {topic:width$}  {about}\n"));
    }
    let kit = crate::help_package::kit_packages().join(", ");
    out.push_str(&format!(
        "\n  recipes <key>   one recipe (keys: the list at the top of `wb help recipes`)\n  traps <word>    the traps that mention a word\n  <CODE>          what a finding's code means, its usual cause and its fix (A056, E001, WB007)\n  codes [<letter>]  every code, one row each\n  package <name>  a kit package's exported signatures from its `///` docs ({kit})\n  <verb>          the verb's own help: `wb help check` is `wb check --help`\n",
    ));
    out
}

/// The `## <keys>` section of the recipes page whose heading lists `key` (a heading may list several, `pick, drag`).
fn recipe(key: &str) -> Option<String> {
    let page = PAGES.iter().find(|p| p.topic == "recipes")?.text;
    let mut found: Option<String> = None;
    for line in page.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            if found.is_some() {
                break;
            }
            if heading.split(',').any(|k| k.trim().eq_ignore_ascii_case(key)) {
                found = Some(format!("{line}\n"));
            }
        } else if let Some(s) = found.as_mut() {
            s.push_str(line);
            s.push('\n');
        }
    }
    found.map(|s| s.trim_end().to_owned() + "\n")
}

/// The keys the recipes page lists, from its `## ` headings.
fn recipe_keys() -> Vec<String> {
    let page = PAGES.iter().find(|p| p.topic == "recipes").map_or("", |p| p.text);
    page.lines()
        .filter_map(|l| l.strip_prefix("## "))
        .flat_map(|h| h.split(',').map(|k| k.trim().to_owned()).collect::<Vec<_>>())
        .collect()
}

/// The traps whose text mentions `word`: each trap is a title line and the indented lines after it.
fn traps_about(word: &str) -> Option<String> {
    let page = PAGES.iter().find(|p| p.topic == "traps")?.text;
    let want = word.to_lowercase();
    let mut blocks: Vec<String> = Vec::new();
    for line in page.lines().skip(1) {
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            blocks.push(String::new());
        }
        if let Some(b) = blocks.last_mut() {
            b.push_str(line);
            b.push('\n');
        }
    }
    let hits: Vec<&String> = blocks.iter().filter(|b| b.to_lowercase().contains(&want)).collect();
    if hits.is_empty() {
        return None;
    }
    Some(hits.iter().map(|b| b.as_str()).collect::<Vec<_>>().join("\n"))
}

/// `wb help <args>`: the topic pages, a recipe, the traps, a code, or a verb's help.
pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    match args {
        [] => Output::ok(help::PRIMER),
        ["topics" | "help"] => Output::ok(topics()),
        ["codes"] => help_codes::list(None),
        ["codes", letter] => help_codes::list(Some(letter)),
        ["recipes", key] => match recipe(key) {
            Some(r) => Output::ok(r),
            None => Output::usage(format!(
                "`{key}` is no recipe key. The keys are: {}. `wb help recipes` prints them with their goals.\n",
                recipe_keys().join(", ")
            )),
        },
        ["traps", word] => match traps_about(word) {
            Some(t) => Output::ok(t),
            None => Output::usage(format!(
                "no trap mentions `{word}`. `wb help traps` prints every trap, each with a title line.\n"
            )),
        },
        ["package", name] => crate::help_package::run(name),
        [one] => one_word(one, host),
        _ => Output::usage(
            "`wb help` takes one topic, code or verb (`wb help topics` lists them), or `recipes <key>`, `traps <word>`, `codes <letter>`, `package <name>`.\n"
                .to_owned(),
        ),
    }
}

fn one_word(word: &str, host: &dyn Host) -> Output {
    if let Some(p) = PAGES.iter().find(|p| p.topic == word) {
        return Output::ok(p.text);
    }
    if word == "run-verbs" {
        return Output::ok(wb_verbs::docs::page());
    }
    if help_codes::is_code(&word.to_ascii_uppercase()) {
        return match help_codes::explain(word) {
            Some(t) => Output::ok(t),
            None => Output::usage(format!(
                "`{word}` is no code this wb gives. `wb help codes` lists them, or `wb help codes <letter>` one family.\n"
            )),
        };
    }
    if VERBS.contains(&word) {
        return run_cli(&[word.to_owned(), "--help".to_owned()], host);
    }
    if bench_check::is_builtin_package(word) {
        return Output::usage(format!(
            "`{word}` is a kit package, not a help topic: run `wb help package {word}`.\n"
        ));
    }
    let names: Vec<&str> = PAGES
        .iter()
        .map(|p| p.topic)
        .chain(GENERATED.iter().map(|g| g.0))
        .chain(VERBS.iter().copied())
        .collect();
    Output::usage(format!(
        "`{word}` is no help topic, code or verb.{} Run `wb help topics` to list them.\n",
        help::near(word, &names).map_or(String::new(), |n| format!(" Did you mean `wb help {n}`?"))
    ))
}

/// The topics that are not a guide file: generated from a table that cannot drift from the code.
const GENERATED: &[(&str, &str)] = &[(
    "run-verbs",
    "every `wb run` verb: arguments, units, windows (from the verb table)",
)];

/// The verbs whose own `--help` `wb help <verb>` shows. A topic of the same name (`gpu`) wins: `wb gpu --help` is the verb's.
const VERBS: [&str; 10] = [
    "check", "play", "show", "preview", "gpu", "bench", "bundle", "run", "export", "package",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    struct NoHost;
    impl bench_check::SourceProvider for NoHost {
        fn file(&self, _: &str) -> Option<String> {
            None
        }
        fn package(&self, _: &str) -> Option<String> {
            None
        }
    }
    impl Host for NoHost {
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

    fn help_of(args: &[&str]) -> Output {
        run(args, &NoHost)
    }

    fn guide_pages(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).expect("read_dir").map(|e| e.expect("entry")) {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "skeleton") {
                    guide_pages(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p);
            }
        }
    }

    #[test]
    fn every_page_of_the_guide_is_reachable_by_a_topic_with_its_exact_text() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guide");
        let mut pages = Vec::new();
        guide_pages(&root, &mut pages);
        let mut served = 0;
        for path in pages {
            if path == root.join("README.md") {
                continue; // for the people who edit the pages, not for a model building a workbench
            }
            let text = std::fs::read_to_string(&path).expect("read");
            let hit = PAGES.iter().find(|p| p.text == text);
            let rel = path.strip_prefix(&root).expect("under guide").display().to_string();
            let hit = hit.unwrap_or_else(|| panic!("guide/{rel} is served by no topic: add it to PAGES"));
            assert_eq!(
                help_of(&[hit.topic]).stdout,
                text,
                "wb help {} is not guide/{rel}",
                hit.topic
            );
            served += 1;
        }
        assert_eq!(served, PAGES.len(), "a topic serves a page that is not in guide/");
    }

    #[test]
    fn topic_names_are_unique_and_never_a_code() {
        let mut seen = std::collections::BTreeSet::new();
        for p in PAGES {
            assert!(seen.insert(p.topic), "{} twice", p.topic);
            assert!(!help_codes::is_code(&p.topic.to_ascii_uppercase()));
        }
    }

    #[test]
    fn the_topics_list_names_every_topic_with_what_it_is_for() {
        let o = help_of(&["topics"]);
        assert_eq!(o.exit, crate::Exit::Ok);
        for p in PAGES {
            assert!(
                o.stdout
                    .lines()
                    .any(|l| l.trim_start().starts_with(p.topic) && l.contains(p.about)),
                "{}",
                p.topic
            );
        }
    }

    #[test]
    fn a_recipe_is_found_by_any_key_of_its_heading() {
        let r = help_of(&["recipes", "drag"]);
        assert_eq!(r.exit, crate::Exit::Ok, "{}", r.stderr);
        assert!(r.stdout.starts_with("## pick, drag, mistake\n"), "{}", r.stdout);
        assert!(!r.stdout.contains("## form, text"), "only its own section");
        assert_eq!(help_of(&["recipes", "PICK"]).stdout, r.stdout);
        let none = help_of(&["recipes", "zzz"]);
        assert_eq!(none.exit, crate::Exit::Usage);
        assert!(
            none.stderr.contains("pick") && none.stderr.contains("compose"),
            "{}",
            none.stderr
        );
    }

    #[test]
    fn traps_can_be_narrowed_to_a_word() {
        let t = help_of(&["traps", "clock"]);
        assert_eq!(t.exit, crate::Exit::Ok, "{}", t.stderr);
        assert!(t.stdout.contains("A run that never steps"), "{}", t.stdout);
        assert!(!t.stdout.contains("A drawing upside down"), "{}", t.stdout);
        assert_eq!(help_of(&["traps", "qqqqzz"]).exit, crate::Exit::Usage);
    }

    #[test]
    fn a_code_a_verb_and_a_stranger() {
        assert!(help_of(&["A056"]).stdout.starts_with("A056  error\n"));
        let unknown_code = help_of(&["A999"]);
        assert_eq!(unknown_code.exit, crate::Exit::Usage);
        assert!(unknown_code.stderr.contains("wb help codes"));
        let verb = help_of(&["package"]);
        assert_eq!(verb.exit, crate::Exit::Ok);
        assert!(verb.stdout.starts_with("wb package"), "{}", verb.stdout);
        assert_eq!(
            help_of(&["gpu"]).stdout,
            PAGES.iter().find(|p| p.topic == "gpu").expect("gpu").text,
            "a topic wins over a verb of its name"
        );
        let near = help_of(&["recipez"]);
        assert_eq!(near.exit, crate::Exit::Usage);
        assert!(
            near.stderr.contains("Did you mean `wb help recipes`?"),
            "{}",
            near.stderr
        );
        assert_eq!(
            help_of(&["help"]).stdout,
            help_of(&["topics"]).stdout,
            "`wb help help` is the topic list, not a near miss for `shell`"
        );
        assert_eq!(help_of(&["a", "b", "c"]).exit, crate::Exit::Usage);
        assert_eq!(help_of(&[]).stdout, help::PRIMER);
    }

    /// Every verb of the primer has words: `wb help <verb>` is its own `--help`, it starts with the verb's usage line,
    /// and the primer lists it.
    #[test]
    fn every_verb_has_a_help_page_the_primer_lists() {
        for verb in VERBS {
            let page = help_of(&[verb]);
            assert_eq!(page.exit, crate::Exit::Ok, "wb help {verb}: {}", page.stderr);
            if verb != "gpu" {
                assert!(
                    page.stdout.starts_with(&format!("wb {verb}")),
                    "wb help {verb} starts with its usage line: {}",
                    page.stdout
                );
            }
            assert!(
                help::PRIMER.contains(&format!("\n  wb {verb} ")),
                "the primer lists `wb {verb}`"
            );
        }
        let export = help_of(&["export"]);
        for flag in [
            "--program",
            "--workbench",
            "--out",
            "--budgets",
            "--platform",
            "--build",
        ] {
            assert!(export.stdout.contains(flag), "wb help export names {flag}");
        }
        assert_eq!(
            crate::run_cli(&["export".into(), "c".into(), "--help".into()], &NoHost).stdout,
            export.stdout,
            "`wb export c --help` is the same page"
        );
    }

    #[test]
    fn run_verbs_is_the_generated_verb_page_and_the_topics_and_run_help_point_to_it() {
        let page = help_of(&["run-verbs"]);
        assert_eq!(page.exit, crate::Exit::Ok, "{}", page.stderr);
        assert_eq!(page.stdout, wb_verbs::docs::page());
        for spec in wb_verbs::VERBS {
            assert!(page.stdout.contains(&format!("\n{}  ", spec.name)), "{}", spec.name);
        }
        assert!(
            help_of(&["topics"])
                .stdout
                .lines()
                .any(|l| l.trim_start().starts_with("run-verbs")),
            "listed in the topics"
        );
        assert!(
            help_of(&["run"]).stdout.contains("wb help run-verbs"),
            "`wb run --help` points to the page"
        );
    }
}
