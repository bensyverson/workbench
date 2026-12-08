//! The two spellings of `use` (`[lines.imports]`): a package is named bare, a file by its quoted path.

use bench_syntax::ast::Use;
use bench_syntax::format::format;
use bench_syntax::parse;

fn uses(body: &str) -> Vec<Use> {
    let src = format!("bench 1\n{body}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body:?}: {:?}", p.diagnostics);
    p.file.uses
}

#[test]
fn a_bare_name_is_a_package() {
    let u = &uses("use view { el, text }")[0];
    assert_eq!(u.path, "view");
    assert!(!u.is_file);
    assert!(u.bare);
    assert_eq!(u.names.as_ref().map(Vec::len), Some(2));
}

#[test]
fn a_bare_package_with_no_braces_parses() {
    let u = &uses("use view")[0];
    assert_eq!((u.path.as_str(), u.is_file, u.bare), ("view", false, true));
    assert!(u.names.is_none());
}

#[test]
fn a_quoted_bench_path_is_a_file() {
    let u = &uses("use \"geo.bench\" { f }")[0];
    assert_eq!(u.path, "geo.bench");
    assert!(u.is_file);
    assert!(!u.bare);
}

#[test]
fn a_quoted_package_still_parses_so_the_checker_can_offer_the_fix() {
    let u = &uses("use \"view\" { el }")[0];
    assert_eq!((u.path.as_str(), u.is_file, u.bare), ("view", false, false));
}

#[test]
fn an_unquoted_file_path_is_refused_with_a_message_that_says_to_quote_it() {
    let src = "bench 1\nuse geo.bench { f }\n";
    let p = parse(src);
    assert!(!p.ok());
    let m = &p.diagnostics[0];
    assert!(
        m.message.contains("quote") || m.tip.contains("quote"),
        "{} / {}",
        m.message,
        m.tip
    );
}

#[test]
fn the_formatter_keeps_each_spelling_and_is_idempotent() {
    let src = "bench 1\nuse view { el }\nuse \"geo.bench\" { f }\n\nfn g() {}\n";
    let once = format(src).unwrap();
    assert!(once.contains("use view { el }"), "{once}");
    assert!(once.contains("use \"geo.bench\" { f }"), "{once}");
    assert_eq!(format(&once).unwrap(), once);
}
