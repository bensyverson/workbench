//! `wb bench check` on real files reads the data files a `file` declaration names, so a data-name
//! typo is refused at check time (`[settle.data-checked]`).

use std::path::PathBuf;
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}

/// A fresh folder holding `files`, and the path of its `m.bench`.
fn package(name: &str, files: &[(&str, &str)]) -> String {
    let dir: PathBuf = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-data-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (p, t) in files {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().expect("parent")).expect("mkdir");
        std::fs::write(f, t).expect("write");
    }
    dir.join("m.bench").to_string_lossy().into_owned()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

const JSON_MODULE: &str = "bench 1\nfile CAT: [String] = \"names.json\"\nname N from CAT[]\nfn f() -> N { return N.";
const GLOB_MODULE: &str =
    "bench 1\nfile CSVS: [String: String] = \"data/*.csv\"\nname Sheet from CSVS\nfn f() -> Sheet { return Sheet.";

#[test]
fn a_json_data_name_typo_is_refused_and_a_listed_name_is_not() {
    let files = [("names.json", "[\"alpha\", \"beta\"]")];
    let mut ok = files.to_vec();
    ok.push((
        "m.bench",
        "bench 1\nfile CAT: [String] = \"names.json\"\nname N from CAT[]\nfn f() -> N { return N.beta }\n",
    ));
    let m = package("json-ok", &ok);
    let o = wb(&["bench", "check", &m]);
    assert!(o.status.success(), "{}", text(&o));

    let src = format!("{JSON_MODULE}bta }}\n");
    let mut bad = files.to_vec();
    bad.push(("m.bench", &src));
    let m = package("json-bad", &bad);
    let o = wb(&["bench", "check", &m]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains("A066") && text(&o).contains("Did you mean `beta`?"),
        "{}",
        text(&o)
    );
}

#[test]
fn a_json_file_that_does_not_decode_is_refused() {
    let src = "bench 1\nrecord Item { id: String }\nfile CAT: [Item] = \"names.json\"\n";
    let m = package("json-shape", &[("names.json", "[{}]"), ("m.bench", src)]);
    let o = wb(&["bench", "check", &m]);
    assert!(text(&o).contains("A075"), "{}", text(&o));
}

#[test]
fn a_glob_data_name_typo_is_refused_by_the_listing_of_the_folder() {
    let ok_src = format!("{GLOB_MODULE}sales }}\n");
    let m = package(
        "glob-ok",
        &[("data/sales.csv", "a,b"), ("data/other.txt", "x"), ("m.bench", &ok_src)],
    );
    let o = wb(&["bench", "check", &m]);
    assert!(o.status.success(), "{}", text(&o));

    let bad_src = format!("{GLOB_MODULE}sals }}\n");
    let m = package("glob-bad", &[("data/sales.csv", "a,b"), ("m.bench", &bad_src)]);
    let o = wb(&["bench", "check", &m]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("Did you mean `sales`?"), "{}", text(&o));
}

#[test]
fn a_file_the_disk_does_not_hold_is_not_read() {
    let src = format!("{JSON_MODULE}anything }}\n");
    let m = package("json-absent", &[("m.bench", &src)]);
    let o = wb(&["bench", "check", &m]);
    assert!(o.status.success(), "{}", text(&o));
}
