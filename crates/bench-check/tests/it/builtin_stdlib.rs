//! `csv`, `date`, `json`, `regex`, `text` and `wav` are the kit's own packages, built in as `png` is (`[wb.kit-package]`): each resolves with no
//! folder, and each built-in text is the file its folder holds, so the two never drift.

use crate::common;

use bench_check::*;
use common::*;
use std::path::PathBuf;

const PROGRAM: &str = "bench 1\nuse csv { parse }\nuse date { fromDay, iso }\nuse json { Json, print }\nuse regex { compile }\nuse text { lower }\nuse wav { encode }\n\
fn rows() -> int fails { let r = try parse(\"a,b\\n1,2\\n\")\n return r.count }\n\
fn today() -> String fails { return iso(try fromDay(20000)) }\n\
fn text() -> String { return print(.array(items: [.null, .bool(b: true)])) }\n\nfn cased() -> String { return lower(\"AB\") }\nfn patterned() -> int fails { let p = try compile(\"a+\", \"m\")\n return p.groups }\nfn tone() -> int fails { let b = try encode([0.0], 8000, 1)\n return b.count }\n";

#[test]
fn csv_date_json_regex_text_and_wav_resolve_with_no_folder() {
    let c = check("main.bench", PROGRAM, &MemorySources::new());
    assert!(c.ok(), "{}", describe(&c));
    for name in ["csv", "date", "json", "regex", "text", "wav"] {
        assert!(is_builtin_package(name), "{name} is built in");
    }
}

#[test]
fn each_built_in_module_is_the_text_its_folder_holds() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/packages");
    for name in ["csv", "date", "json", "regex", "text", "wav"] {
        let manifest = std::fs::read_to_string(root.join(name).join("wb-package.json")).expect("the manifest");
        let json = wb_base::parse(&manifest).expect("JSON");
        let modules: Vec<String> = json
            .get("modules")
            .and_then(|m| m.as_array())
            .expect("modules")
            .iter()
            .map(|m| m.as_str().expect("a path").to_owned())
            .collect();
        let files: Vec<(String, String)> = modules
            .iter()
            .map(|p| {
                (
                    p.clone(),
                    std::fs::read_to_string(root.join(name).join(p)).expect("a module"),
                )
            })
            .collect();
        let list: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        let m = MemorySources::new().with_package_files(name, &list);
        let c = check("main.bench", PROGRAM, &m);
        assert!(
            c.ok(),
            "{name}'s folder conflicts with its built-in text: {}",
            describe(&c)
        );
    }
}

/// A package folder that is not in the registry would be a kit package no `use` finds and no help names.
#[test]
fn the_registry_is_the_package_folders_and_the_check_file_uses_each() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/packages");
    let mut folders: Vec<String> = std::fs::read_dir(&root)
        .expect("read_dir")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.join("wb-package.json").is_file())
        .map(|p| p.file_name().expect("a name").to_string_lossy().into_owned())
        .collect();
    folders.sort();
    assert_eq!(builtin_package_names().collect::<Vec<_>>(), folders);
    let entry = std::fs::read_to_string(root.join("check.bench")).expect("check.bench");
    for name in folders {
        let line = format!("use {name}");
        assert!(entry.lines().any(|l| l == line), "check.bench lacks `{line}`");
    }
}

#[test]
fn a_held_package_of_a_built_in_name_is_pointed_at_the_kits_help() {
    let m = MemorySources::new().with_package_files("roots", &[("roots.bench", "bench 1\n")]);
    let c = check("main.bench", "bench 1\nuse roots { solveCubic }\n", &m);
    let text = describe(&c);
    assert!(text.contains("A078"), "{text}");
    assert!(text.contains("wb help package roots"), "{text}");
}
