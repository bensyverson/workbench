use wb_package::paths::{is_dot_path, is_module_path, is_package_path, resolve_relative};

#[test]
fn normalized_relative_paths_are_package_paths() {
    for p in [
        "a.bench",
        "lib/noise.bench",
        "data/a b.json",
        "é/ü.txt",
        "a.b/c..d",
        "a-b_c/+x",
    ] {
        assert!(is_package_path(p), "{p:?}");
    }
}

#[test]
fn everything_else_is_not() {
    for p in [
        "",
        "/a",
        "a/",
        "a//b",
        "./a",
        "a/./b",
        "../a",
        "a/../b",
        "a\\b",
        "C:/a",
        "a:b",
        "a?b",
        "a#b",
        "a%20b",
        "a\u{0}b",
        "a\u{1f}b",
        "a\u{7f}b",
        " a",
        "a ",
        "a/ b",
        "a /b",
        "\u{a0}a",
        "a\u{feff}/b",
        "a\u{2028}",
    ] {
        assert!(!is_package_path(p), "{p:?}");
    }
    assert!(
        is_package_path("a\u{85}b"),
        "NEL is not a JS space nor a refused control"
    );
}

#[test]
fn a_module_is_a_lowercase_bench_file() {
    assert!(is_module_path("a.bench"));
    assert!(is_module_path("x/y.bench"));
    for p in ["a.js", "a.BENCH", "a.bench.txt", "bench", "a.Bench"] {
        assert!(!is_module_path(p), "{p:?}");
    }
}

#[test]
fn a_dot_part_marks_a_dotfile() {
    for p in [".DS_Store", "a/.git/config", ".hidden.bench"] {
        assert!(is_dot_path(p), "{p:?}");
    }
    assert!(!is_dot_path("a/b.c/d"));
    assert!(!is_dot_path("a.bench"));
}

#[test]
fn a_relative_specifier_resolves_from_its_file() {
    assert_eq!(resolve_relative("a/b.bench", "c.bench").as_deref(), Some("a/c.bench"));
    assert_eq!(resolve_relative("a/b.bench", "./c.bench").as_deref(), Some("a/c.bench"));
    assert_eq!(
        resolve_relative("a/b/c.bench", "../d.bench").as_deref(),
        Some("a/d.bench")
    );
    assert_eq!(resolve_relative("a.bench", "x/y.bench").as_deref(), Some("x/y.bench"));
}

#[test]
fn a_specifier_that_leaves_the_package_or_is_not_normalized_resolves_to_nothing() {
    assert_eq!(resolve_relative("a.bench", "../x.bench"), None);
    assert_eq!(resolve_relative("a/b.bench", "../../x.bench"), None);
    assert_eq!(resolve_relative("a.bench", "x//y.bench"), None);
    assert_eq!(resolve_relative("a.bench", "x/"), None);
    assert_eq!(resolve_relative("a.bench", ""), None);
    assert_eq!(resolve_relative("a.bench", "."), None);
}
