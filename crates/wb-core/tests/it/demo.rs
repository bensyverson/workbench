//! The demo document (a Bench port plus a zero-parameter function that makes a list of points)
//! through the session: it checks clean, plots, and shows a finding where the edit put it.

use wb_abi::{Frame, Patch};
use wb_core::Session;

const DEMO: &str = include_str!("../fixtures/demo.bench");

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn attrs<'a>(f: &'a Frame, name: &str) -> Vec<&'a str> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { name: n, value, .. } if n == name => Some(value.as_str()),
            _ => None,
        })
        .collect()
}

fn texts(f: &Frame) -> Vec<&str> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn session() -> Session {
    let mut s = Session::new();
    s.init();
    s.load("optics.bench", &units(DEMO), 0.0);
    s
}

#[test]
fn the_demo_checks_clean_lists_its_functions_and_plots_the_first_list_of_pairs() {
    let mut s = session();
    let f = s.tick(300.0).expect("settles");
    assert!(f.diags.is_empty(), "{:?}", f.diags);
    assert!(texts(&f).contains(&"ok"));
    // The first parameterless function is the plotted one: 6 + 12 + ... + 48 = 216 rays.
    let d = attrs(&f, "d");
    assert_eq!(d.len(), 1, "one path");
    assert_eq!(d[0].matches("h0").count(), 216);
    assert!(d[0].starts_with('M'));
    assert!(texts(&f).iter().any(|t| t.starts_with("216 points; x ")));
}

#[test]
fn choosing_the_record_function_draws_a_table() {
    let mut s = session();
    s.tick(300.0);
    let f = s.event(s.pane_node("fn").unwrap(), wb_abi::schema::event::CHANGE, 1, 400.0);
    for column in ["ok", "efl", "imgZ", "mag"] {
        assert!(texts(&f).contains(&column), "{column} in {:?}", texts(&f));
    }
}

#[test]
fn a_typo_shows_in_place_and_stops_the_run_until_it_is_fixed() {
    let mut s = session();
    s.tick(300.0);
    let at = DEMO.find("radius: 52.0").expect("the singlet's radius") + "radius: 5".len();
    let at16 = DEMO[..at].encode_utf16().count();
    let f = s.edit(at16, at16, &units("@"), 1000.0).unwrap();
    assert!(!f.diags.is_empty(), "the parser's finding is immediate");
    let hit = &f.diags[0];
    assert_eq!((hit.start as usize, hit.end as usize), (at16, at16 + 1));
    let f = s.tick(1300.0).unwrap();
    assert!(texts(&f).contains(&"Fix the findings to run a function."));
    assert!(attrs(&f, "d").is_empty(), "no stale plot is drawn");
    // Undo the typo: the plot comes back with the same points.
    let f = s.undo(1400.0).expect("one step");
    assert!(f.diags.is_empty(), "the parser is clean the moment the typo is undone");
    let f = s.tick(1700.0).unwrap();
    assert_eq!(attrs(&f, "d")[0].matches("h0").count(), 216);
}

#[test]
fn a_changed_surface_moves_the_spots() {
    let mut s = session();
    let first = s.tick(300.0).unwrap();
    let before = attrs(&first, "d")[0].to_string();
    let at = DEMO.find("radius: 52.0").unwrap() + "radius: ".len();
    let at16 = DEMO[..at].encode_utf16().count();
    s.edit(at16, at16 + 2, &units("40"), 1000.0).unwrap();
    let after = s.tick(1300.0).unwrap();
    assert!(after.diags.is_empty());
    assert_ne!(attrs(&after, "d")[0], before);
}
