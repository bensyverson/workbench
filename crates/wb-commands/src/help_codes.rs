//! `wb help <CODE>` and `wb help codes`: the catalog of every diagnostic code a finding can print.
//!
//! The meaning of a code is its registry title, read from the crate that gives it, so it cannot differ from what the
//! checker says. The usual cause and the fix are `help_codes.txt`; the tests hold that file to the crates' own code
//! lists (a registry, and a scan of every `"<letters><3 digits>"` literal in `crates/*/src`).

use crate::Output;
use wb_base::{Code, Severity};

const CATALOG: &str = include_str!("help_codes.txt");

/// One line of the catalog.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub code: &'static str,
    pub cause: &'static str,
    pub fix: &'static str,
    /// The meaning of a code no registry in this crate's reach titles.
    pub meaning: Option<&'static str>,
}

/// Every catalog line.
pub(crate) fn entries() -> Vec<Entry> {
    CATALOG
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let mut f = l.split(" | ");
            let code = f.next().unwrap_or_default();
            Entry {
                code,
                cause: f.next().unwrap_or_default(),
                fix: f.next().unwrap_or_default(),
                meaning: f.next(),
            }
        })
        .collect()
}

/// A code's registry entry, if a registry in this crate's reach holds it. The page's own codes (`WB`) live in wb-core,
/// which this crate cannot see, so their meaning is the catalog's.
pub(crate) fn registered(code: &str) -> Option<Code> {
    let find = |codes: &[Code]| codes.iter().find(|c| c.code == code).copied();
    bench_check::codes::registry()
        .get(code)
        .copied()
        .or_else(|| bench_syntax::codes::registry().get(code).copied())
        .or_else(|| find(wb_panel::codes::CODES))
        .or_else(|| find(wb_package::CODES))
        .or_else(|| find(wb_run::CODES))
        .or_else(|| find(wb_book::CODES))
}

/// Whether a word is shaped like a code: one or two capital letters then three digits.
pub(crate) fn is_code(word: &str) -> bool {
    let letters = word.bytes().take_while(u8::is_ascii_uppercase).count();
    (1..=2).contains(&letters) && word.len() == letters + 3 && word[letters..].bytes().all(|b| b.is_ascii_digit())
}

/// The families that are the IR and LIR verifiers' own: findings there are the kit's bugs.
const VERIFIER_LETTERS: [char; 2] = ['V', 'L'];

/// What `wb help <code>` prints, or `None` when the code is not one this wb gives.
pub(crate) fn explain(code: &str) -> Option<String> {
    let code = code.to_ascii_uppercase();
    if !is_code(&code) {
        return None;
    }
    if code.len() == 4 && code.starts_with(VERIFIER_LETTERS) {
        return Some(format!(
            "{code}\n  The compiler's own verifier found something wrong with a program it built. It is a kit bug, never your code.\n\ncause  a lowering the verifier refuses\nfix    report it with the program that shows it; `wb bench ir` and `wb bench lir` print the stage\n"
        ));
    }
    let entry = entries().into_iter().find(|e| e.code == code)?;
    let registry = registered(&code);
    let head = match registry {
        Some(c) => format!("{code}  {}", severity_word(c.severity)),
        None => code.clone(),
    };
    let meaning = registry.map(|c| c.title).or(entry.meaning).unwrap_or_default();
    Some(format!(
        "{head}\n  {meaning}\n\ncause  {}\nfix    {}\n",
        entry.cause, entry.fix
    ))
}

/// `wb help codes [<letter>]`: one row per code, `<CODE>  <severity>  <meaning>`.
pub(crate) fn list(letter: Option<&str>) -> Output {
    let want = letter.map(str::to_ascii_uppercase);
    if want
        .as_deref()
        .is_some_and(|w| w.len() == 1 && w.starts_with(VERIFIER_LETTERS))
    {
        // The verifiers' codes are one family with no rows of its own: `explain` answers any of them alike.
        return Output::ok(
            "V and L codes (V101, L110, ...) come from the compiler's own verifiers. Each one is a kit bug, never your code: report it with the program that shows it. `wb help V101` explains one.\n"
                .to_owned(),
        );
    }
    let mut out = String::new();
    for e in entries() {
        let prefix = e.code.trim_end_matches(|c: char| c.is_ascii_digit());
        if want.as_deref().is_some_and(|w| w != prefix) {
            continue;
        }
        let registry = registered(e.code);
        let severity = registry.map_or("", |c| severity_word(c.severity));
        let meaning = registry.map(|c| c.title).or(e.meaning).unwrap_or_default();
        out.push_str(&format!("{}  {severity}  {meaning}\n", e.code));
    }
    if out.is_empty() {
        return Output::usage(format!(
            "`{}` is no family of codes. The letters are A B E G H I K L M N R S V W WB Y; run `wb help codes` to list every code.\n",
            letter.unwrap_or_default()
        ));
    }
    Output::ok(out)
}

fn severity_word(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Note => "note",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Exit;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// The letters a code starts with that this catalog covers. V and L are the IR and LIR verifiers' own (a kit bug,
    /// answered as one family); the others are the families the checker, parser, panel, package, run, page and render
    /// checks give.
    const LETTERS: [&str; 14] = ["A", "B", "E", "G", "H", "I", "K", "M", "N", "R", "S", "W", "WB", "Y"];

    fn crates_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).expect("read_dir").map(|e| e.expect("entry")) {
            let p = e.path();
            if p.is_dir() {
                rust_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// Every `"<letters><3 digits>"` literal in the sources of the crates that give diagnostics.
    fn emitted() -> BTreeSet<String> {
        let mut files = Vec::new();
        for c in std::fs::read_dir(crates_dir())
            .expect("crates")
            .map(|e| e.expect("entry").path())
        {
            // wb-base's literals are its own tests' fixtures; the verifiers are kit-bug families.
            let name = c.file_name().expect("name").to_string_lossy().into_owned();
            if name == "wb-base" || name == "bench-lir" || !c.join("src").is_dir() {
                continue;
            }
            rust_files(&c.join("src"), &mut files);
        }
        let mut found = BTreeSet::new();
        for f in files {
            let path = f.to_string_lossy().into_owned();
            if path.contains("bench-ir/src/verify") || path.contains("wb-commands/src/help_") {
                continue;
            }
            let text = std::fs::read_to_string(&f).expect("read");
            for piece in text.split('"').skip(1).step_by(2) {
                if is_code(piece)
                    && LETTERS
                        .iter()
                        .any(|l| piece.trim_end_matches(|c: char| c.is_ascii_digit()) == *l)
                {
                    found.insert(piece.to_owned());
                }
            }
        }
        found
    }

    fn registries() -> Vec<Code> {
        let mut all: Vec<Code> = Vec::new();
        all.extend(bench_check::codes::registry().iter().copied());
        all.extend(bench_syntax::codes::registry().iter().copied());
        all.extend(wb_panel::codes::CODES.iter().copied());
        all.extend(wb_package::CODES.iter().copied());
        all.extend(wb_run::CODES.iter().copied());
        all.extend(wb_book::CODES.iter().copied());
        all
    }

    #[test]
    fn every_code_a_crate_can_emit_has_an_entry() {
        let have: BTreeSet<String> = entries().iter().map(|e| e.code.to_owned()).collect();
        let emitted = emitted();
        let missing: Vec<&String> = emitted.iter().filter(|c| !have.contains(*c)).collect();
        assert!(
            missing.is_empty(),
            "codes in the crates with no line in help_codes.txt: {missing:?}"
        );
        assert!(
            emitted.len() > 200,
            "the scan found only {}: it is not reading the sources",
            emitted.len()
        );
    }

    #[test]
    fn every_registered_code_has_an_entry_and_no_entry_for_one_nothing_emits() {
        let have: BTreeSet<String> = entries().iter().map(|e| e.code.to_owned()).collect();
        for c in registries() {
            assert!(
                have.contains(c.code),
                "{} is registered and has no catalog line",
                c.code
            );
        }
        let emitted = emitted();
        for e in entries() {
            assert!(
                emitted.contains(e.code),
                "{} has a catalog line and no crate gives it",
                e.code
            );
        }
    }

    #[test]
    fn a_registry_title_is_the_meaning_and_a_catalog_meaning_is_for_the_rest() {
        for e in entries() {
            assert!(
                !e.cause.is_empty() && !e.fix.is_empty(),
                "{}: a cause and a fix",
                e.code
            );
            match (registered(e.code), e.meaning) {
                (Some(_), Some(_)) => panic!(
                    "{} has a registry title: its catalog meaning would be dead text",
                    e.code
                ),
                (None, None) => panic!("{} has no registry title and no meaning of its own", e.code),
                _ => {}
            }
        }
    }

    #[test]
    fn codes_are_listed_once() {
        let codes: Vec<&str> = entries().iter().map(|e| e.code).collect();
        let unique: BTreeSet<&&str> = codes.iter().collect();
        assert_eq!(unique.len(), codes.len(), "a code is listed twice");
        assert!(!codes.is_empty(), "the catalog is empty");
    }

    #[test]
    fn explaining_a_code_prints_its_meaning_cause_and_fix() {
        let text = explain("A056").expect("A056 is a code");
        assert!(text.starts_with("A056  error\n"), "{text}");
        assert!(
            text.contains("A plain number where a ranged place is expected"),
            "{text}"
        );
        assert!(text.contains("cause"), "{text}");
        assert!(text.contains("clamped"), "{text}");
        assert!(text.contains("fix"), "{text}");
        assert_eq!(explain("a056"), explain("A056"), "lowercase finds it too");
        let page = explain("WB007").expect("a page code");
        assert!(
            page.starts_with("WB007  note\n") || page.starts_with("WB007\n"),
            "{page}"
        );
    }

    #[test]
    fn the_verifiers_codes_are_one_family_and_a_stranger_is_none() {
        assert!(explain("V101").expect("verifier").contains("kit bug"));
        assert!(explain("L110").expect("verifier").contains("kit bug"));
        assert_eq!(explain("A999"), None);
        assert_eq!(explain("hello"), None);
    }

    #[test]
    fn the_list_has_a_row_per_code_and_filters_by_letter() {
        let all = list(None);
        assert_eq!(all.exit, Exit::Ok);
        assert!(
            all.stdout.lines().any(|l| l.starts_with("A056  error  ")),
            "{}",
            all.stdout
        );
        let only_e = list(Some("e"));
        assert!(only_e.stdout.lines().count() >= 21);
        assert!(only_e.stdout.lines().all(|l| l.starts_with('E')));
        let none = list(Some("Q"));
        assert_eq!(none.exit, Exit::Usage);
    }

    #[test]
    fn the_verifier_letters_are_a_family_the_list_can_name() {
        for letter in ["V", "l"] {
            let o = list(Some(letter));
            assert_eq!(o.exit, Exit::Ok, "{letter}: {}", o.stderr);
            assert!(
                o.stdout.contains("kit bug") && o.stdout.contains("wb help V101"),
                "{}",
                o.stdout
            );
        }
    }
}
