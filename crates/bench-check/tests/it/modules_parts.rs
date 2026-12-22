//! MODULES.md "The parts of a module" and "Packages": `[mod.*]`, `[pkg.*]`,
//! `[decide.kit-prelude]`, `[decide.package-exports]`.

use crate::common;

use bench_check::*;
use common::*;

/// Packages are named by the checker's provider; a test lists each as its manifest's files.
fn with_packages(entry: &str, packages: &[(&str, &[(&str, &str)])], files: &[(&str, &str)]) -> Checked {
    let mut m = MemorySources::new();
    for (name, list) in packages {
        let list: Vec<(&str, String)> = list.iter().map(|(p, t)| (*p, format!("bench 1\n{t}\n"))).collect();
        let refs: Vec<(&str, &str)> = list.iter().map(|(p, t)| (*p, t.as_str())).collect();
        m = m.with_package_files(name, &refs);
    }
    for (p, t) in files {
        m = m.with_file(p, &format!("bench 1\n{t}\n"));
    }
    check("main.bench", &format!("bench 1\n{entry}\n"), &m)
}

fn pkg_accepts(entry: &str, packages: &[(&str, &[(&str, &str)])], files: &[(&str, &str)]) {
    let c = with_packages(entry, packages, files);
    assert!(c.ok(), "expected the program to check, got:\n{}", describe(&c));
}

fn pkg_refuses(entry: &str, packages: &[(&str, &[(&str, &str)])], files: &[(&str, &str)], code: &str) -> Checked {
    let c = with_packages(entry, packages, files);
    assert!(
        c.codes().contains(&code),
        "expected {code}, got {:?}\n{}",
        c.codes(),
        describe(&c)
    );
    c
}

/// A passing multi-package case for a rule.
macro_rules! ok_pkg {
    ($name:ident, $rule:literal, $entry:expr, $packages:expr, $files:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            pkg_accepts($entry, $packages, $files);
        }
    };
}

/// A refusing multi-package case for a rule.
macro_rules! bad_pkg {
    ($name:ident, $rule:literal, $code:expr, $entry:expr, $packages:expr, $files:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            pkg_refuses($entry, $packages, $files, $code);
        }
    };
}

// ---- [mod.parts] a module file is an ordinary file that may hold the module declarations ----
ok!(
    parts_ok,
    "mod.parts",
    "record Edge { from: int, to: int }\nenum Shape { sine, saw }\nunion Problem { loop(at: Edge), empty }\ntype Weights = [int: f64]\nlet LIMIT: int = 8\nfn count(es: [Edge]) -> int { return es.count }"
);
bad!(
    parts_bad,
    "mod.parts",
    codes::DUPLICATE_DECL,
    "record Edge { from: int }\nunion Edge { a }"
);

// ---- [mod.files] a module split over files with use ----
ok_files!(
    files_ok,
    "mod.files",
    "use \"defs.bench\" { Edge, Problem, Shape, Weights, LIMIT, count }\nfn f(es: [Edge]) -> int { return count(es) + LIMIT }",
    &[(
        "defs.bench",
        "pub record Edge { from: int, to: int }\npub union Problem { loop(at: Edge), empty }\npub enum Shape { sine, saw }\npub type Weights = [int: f64]\npub let LIMIT: int = 8\npub fn count(es: [Edge]) -> int { return es.count }"
    )]
);
bad_files!(
    files_bad,
    "mod.files",
    codes::USE_UNRESOLVED,
    "use \"defs.bench\" { hidden }\nfn f() {}",
    &[("defs.bench", "fn hidden() {}")]
);

// ---- [mod.kit-names] what the kit gives without a use ----
ok!(
    kit_names_ok,
    "mod.kit-names",
    "fn r(m: String) -> Report { return Report(message: m, tip: \"look\", at: none) }\nfn g(c: Clock, l: Level, t: Time) -> f64 {\n  let k: Clock = .tick(seconds: 0.5)\n  return t.now + t.dt\n}\nfn w() -> Report { return Report(level: .warning, message: \"x\") }"
);
bad!(
    kit_names_bad,
    "mod.kit-names",
    codes::UNKNOWN_TYPE,
    "fn f() -> Reports { return Report(message: \"x\") }"
);

// ---- [decide.kit-prelude] a declaration of yours shadows the kit's; core.<name> reaches it ----
ok!(
    kit_prelude_ok,
    "decide.kit-prelude",
    "record Report { text: String }\nfn mine() -> Report { return Report(text: \"a\") }\nfn kit() -> core.Report { return core.Report(message: \"m\") }"
);
bad!(
    kit_prelude_bad,
    "decide.kit-prelude",
    codes::UNKNOWN_TYPE,
    "fn f() -> core.Nothing { return 1 }"
);

// ---- [pkg.package] a package is a module's files together ----
ok_pkg!(
    package_ok,
    "pkg.package",
    "use geo { Pt, dist }\nfn f(a: Pt) -> f64 { return dist(a) }",
    &[(
        "geo",
        &[
            (
                "geo.bench",
                "use \"pt.bench\" { Pt }\nexport fn dist(p: Pt) -> f64 { return p.x }"
            ),
            ("pt.bench", "export record Pt { x: f64, y: f64 }")
        ]
    )],
    &[]
);
ok_pkg!(
    package_qualified_ok,
    "pkg.package",
    "use geo\nfn f(a: geo.Pt) -> f64 { return geo.dist(a) }",
    &[(
        "geo",
        &[
            (
                "geo.bench",
                "use \"pt.bench\" { Pt }\nexport fn dist(p: Pt) -> f64 { return p.x }"
            ),
            ("pt.bench", "export record Pt { x: f64, y: f64 }")
        ]
    )],
    &[]
);
bad_pkg!(
    package_bad,
    "pkg.package",
    codes::USE_UNRESOLVED,
    "use geo { nothing }\nfn f() {}",
    &[("geo", &[("geo.bench", "export fn dist() -> f64 { return 1.0 }")])],
    &[]
);

// ---- [pkg.export] pub within the package, export beyond it ----
ok_pkg!(
    export_pub_within_ok,
    "pkg.export",
    "use geo { dist }\nfn f() -> f64 { return dist() }",
    &[(
        "geo",
        &[
            (
                "geo.bench",
                "use \"util.bench\" { half }\nexport fn dist() -> f64 { return half(2.0) }"
            ),
            ("util.bench", "pub fn half(x: f64) -> f64 { return x / 2.0 }")
        ]
    )],
    &[]
);
bad_pkg!(
    export_pub_not_beyond_bad,
    "pkg.export",
    codes::USE_UNRESOLVED,
    "use geo { half }\nfn f() {}",
    &[(
        "geo",
        &[
            (
                "geo.bench",
                "use \"util.bench\" { half }\nexport fn dist() -> f64 { return half(2.0) }"
            ),
            ("util.bench", "pub fn half(x: f64) -> f64 { return x / 2.0 }")
        ]
    )],
    &[]
);
#[test]
fn export_outside_a_package_has_a_fix_to_pub() {
    let c = run("export fn f() {}");
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::EXPORT_OUTSIDE_PACKAGE)
        .expect("the refusal");
    assert!(d.diagnostic.tip.contains("pub"));
    // a package's module checked alone keeps `export`: the tip says how to check or run it
    assert!(
        d.diagnostic.tip.contains("use <package>") && d.diagnostic.tip.contains("wb bench run"),
        "{}",
        d.diagnostic.tip
    );
    let fixed = apply_edits(&src("export fn f() {}"), &d.diagnostic.edits);
    assert!(check_source(&fixed).ok(), "{fixed}");
}
bad!(
    export_outside_package_bad,
    "pkg.export",
    codes::EXPORT_OUTSIDE_PACKAGE,
    "export fn f() {}"
);
ok!(export_outside_package_pub_ok, "pkg.export", "pub fn f() {}");

// ---- [pkg.prelude] the core is a prelude: a package may export its own min ----
ok_pkg!(
    prelude_ok,
    "pkg.prelude",
    "use m { min }\nfn f() -> int { return min(1, 2, 3) + core.min(4, 5) }",
    &[(
        "m",
        &[("m.bench", "export fn min(a: int, b: int, c: int) -> int { return a }")]
    )],
    &[]
);
bad_pkg!(
    prelude_bad,
    "pkg.prelude",
    codes::ARITY,
    "fn f() -> int { return min(1, 2, 3) }",
    &[(
        "m",
        &[("m.bench", "export fn min(a: int, b: int, c: int) -> int { return a }")]
    )],
    &[]
);

// ---- [pkg.clash] two sources of one name are told apart ----
ok_pkg!(
    clash_ok,
    "pkg.clash",
    "use a { f }\nuse b { f as g }\nfn h() -> int { return f() + g() }",
    &[
        ("a", &[("a.bench", "export fn f() -> int { return 1 }")]),
        ("b", &[("b.bench", "export fn f() -> int { return 2 }")])
    ],
    &[]
);
bad_pkg!(
    clash_bad,
    "pkg.clash",
    codes::CLASH,
    "use a { f }\nuse b { f }\nfn h() -> int { return f() }",
    &[
        ("a", &[("a.bench", "export fn f() -> int { return 1 }")]),
        ("b", &[("b.bench", "export fn f() -> int { return 2 }")])
    ],
    &[]
);

// ---- [decide.package-exports] a package's exports are every file's export declarations ----
ok_pkg!(
    package_exports_ok,
    "decide.package-exports",
    "use geo { a, b }\nfn f() -> int { return a() + b() }",
    &[(
        "geo",
        &[
            ("one.bench", "export fn a() -> int { return 1 }"),
            ("two.bench", "export fn b() -> int { return 2 }")
        ]
    )],
    &[]
);
bad_pkg!(
    package_exports_bad,
    "decide.package-exports",
    codes::DUPLICATE_DECL,
    "use geo { a }\nfn f() {}",
    &[(
        "geo",
        &[
            ("one.bench", "export fn a() -> int { return 1 }"),
            ("two.bench", "export fn a() -> int { return 2 }")
        ]
    )],
    &[]
);

// ---- Files: [file.*], [settle.file-types], [settle.file-paths] ----
ok!(
    file_text_ok,
    "file.text",
    "file BANNER: String = \"banner.txt\"\nfn f() -> String { return BANNER.trim() }"
);
bad!(
    file_text_bad,
    "file.text",
    codes::FILE_TYPE,
    "file BANNER: int = \"banner.txt\""
);
ok!(
    file_json_ok,
    "file.json",
    "record Item { id: String, price: f64 = 1.0, note: String? }\nfile CATALOG: [Item] = \"catalog.json\"\nfn f() -> int { return CATALOG.count }"
);
bad!(
    file_json_bad,
    "file.json",
    codes::FILE_TYPE,
    "union Shape { dot, line(len: f64) }\nfile SHAPES: [Shape] = \"shapes.json\""
);
ok!(
    file_glob_ok,
    "file.glob",
    "record Lang { start: String }\nfile LANGS: [String: Lang] = \"langs/*.json\"\nfile TEXTS: [String: String] = \"texts/*.txt\"\nfn f() -> int { return LANGS.count + TEXTS.count }"
);
bad!(
    file_glob_bad,
    "file.glob",
    codes::FILE_TYPE,
    "file TEXTS: [String] = \"texts/*.txt\""
);
ok!(
    file_bytes_ok,
    "file.bytes",
    "file ROM: Bytes = \"rom.bin\"\nfile PNG: Bytes = \"img/photo.png\"\nfn f() -> int { return ROM.count + int(PNG[0]) + int(ROM.u16le(0)) }"
);
bad!(
    file_bytes_bad,
    "file.bytes",
    codes::FILE_TYPE,
    "file ROMS: [String: Bytes] = \"roms/*.bin\""
);
ok!(
    file_constant_ok,
    "file.constant",
    "file BANNER: String = \"banner.txt\"\nlet SHOUT: String = BANNER.trim()\nfn f() -> String { return BANNER }"
);
bad!(
    file_constant_bad,
    "file.constant",
    codes::NOT_ASSIGNABLE,
    "file BANNER: String = \"banner.txt\"\nfn f() { BANNER = \"x\" }"
);
ok!(
    file_types_ok,
    "settle.file-types",
    "enum Kind { a, b }\nrecord Row { k: Kind, n: int in 0...9, xs: [f64], m: [String: bool] }\nfile ROWS: [Row] = \"rows.json\""
);
bad!(
    file_types_bad,
    "settle.file-types",
    codes::FILE_TYPE,
    "record Row { p: (int, int) }\nfile ROWS: [Row] = \"rows.json\""
);
ok!(
    file_paths_ok,
    "settle.file-paths",
    "file A: String = \"data/a.txt\"\nfile B: String = \"./b.txt\""
);
bad!(
    file_paths_bad,
    "settle.file-paths",
    codes::FILE_PATH,
    "file A: String = \"../outside.txt\""
);
bad!(
    file_paths_glob_bad,
    "settle.file-paths",
    codes::FILE_PATH,
    "file A: [String: String] = \"data/*/*.txt\""
);
