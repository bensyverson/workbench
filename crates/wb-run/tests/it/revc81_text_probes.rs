//! Review revC81 probes of 3a97d902 (a rebuild's text held shared, a changed one as a patch): every text reads back as
//! the string it was made from, through a patch at any char boundary, CRLF, astral characters, an empty or equal text,
//! a base no handle holds any more, and the record's JSON.

use crate::common::s;
use wb_base::{Value, canonical, parse};
use wb_run::{Input, RunLog, Text};

/// A small deterministic generator, so a failure names its seed.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
}

const PIECES: [&str; 9] = ["a", "\r\n", "\n", "é", "😀", "中", "\u{301}", " ", "\""];

fn text_of(g: &mut Lcg, chars: usize) -> String {
    (0..chars).map(|_| PIECES[g.below(PIECES.len())]).collect()
}

/// `s` with a span of chars replaced by a few generated ones.
fn edit(g: &mut Lcg, s: &str) -> String {
    let bounds: Vec<usize> = s.char_indices().map(|(i, _)| i).chain([s.len()]).collect();
    let a = bounds[g.below(bounds.len())];
    let b = bounds[g.below(bounds.len())];
    let (a, b) = (a.min(b), a.max(b).min(a + 40));
    let b = bounds.iter().copied().filter(|&x| x <= b).max().unwrap_or(a).max(a);
    let n = g.below(4);
    let mid = text_of(g, n);
    format!("{}{}{}", &s[..a], mid, &s[b..])
}

fn reads_as(t: &Text, want: &str, seed: u64) {
    assert_eq!(&*t.get(), want, "seed {seed}");
    assert!(t.is(want), "seed {seed}");
    assert_eq!(t.len(), want.len(), "seed {seed}");
    assert_eq!(*t, Text::new(want), "seed {seed}");
}

#[test]
fn every_patch_reads_back_as_its_string_at_any_boundary() {
    let mut patches = 0;
    for seed in 0..300u64 {
        let mut g = Lcg(seed);
        let n = 600 + g.below(800);
        let base = text_of(&mut g, n);
        let b = Text::new(&base);
        let mut held = vec![(b, base.clone())];
        let mut cur = base.clone();
        for _ in 0..6 {
            cur = edit(&mut g, &cur);
            let t = Text::new(&cur);
            reads_as(&t, &cur, seed);
            patches += usize::from(t.own_bytes() * 2 < t.len());
            held.push((t, cur.clone()));
        }
        for (t, want) in &held {
            reads_as(t, want, seed);
        }
        // a text differs from one it is not
        let (first, last) = (&held[0], &held[held.len() - 1]);
        assert_eq!(first.0 == last.0, first.1 == last.1, "seed {seed}");
    }
    assert!(patches > 500, "many edits were held as patches: {patches} of 1800");
}

#[test]
fn an_empty_text_a_text_equal_to_its_base_and_an_edge_change_read_back() {
    let base = format!("{}\r\n{}", "😀".repeat(400), "é".repeat(400));
    let b = Text::new(&base);
    reads_as(&Text::new(""), "", 0);
    reads_as(&Text::new(&base), &base, 0);
    // a change at the very start, at the very end, a deletion of everything after the first char, a growth
    for s in [
        format!("x{}", &base[4..]),
        format!("{}y", &base[..base.len() - 2]),
        base[..4].to_string(),
        format!("{base}{base}"),
        format!("{}\n{}", "😀".repeat(400), "é".repeat(400)),
    ] {
        reads_as(&Text::new(&s), &s, 1);
    }
    drop(b);
}

#[test]
fn a_patch_outlives_every_handle_on_its_base() {
    let base = "é".repeat(2000);
    let changed = format!("{}ü{}", "é".repeat(1000), "é".repeat(999));
    let patch = {
        let b = Text::new(&base);
        let p = Text::new(&changed);
        assert!(p.own_bytes() < 8, "a patch on the base: {}", p.own_bytes());
        drop(b);
        p
    };
    // a new whole text takes the base's place in the table
    let other = "q".repeat(5000);
    let o = Text::new(&other);
    reads_as(&patch, &changed, 2);
    reads_as(&o, &other, 2);
    // the base is gone from every handle; a new one is made whole again and is equal
    reads_as(&Text::new(&base), &base, 2);
}

#[test]
fn a_rebuild_record_of_any_text_round_trips_in_the_same_bytes() {
    for seed in 0..60u64 {
        let mut g = Lcg(1000 + seed);
        let base = text_of(&mut g, 700);
        let _b = Text::new(&base);
        let changed = edit(&mut g, &base);
        let log = RunLog {
            program: "p".into(),
            seed: 1,
            inputs: vec![
                Input::rebuild(s(1, 1), &base),
                Input::rebuild_in(s(2, 1), "v", &changed),
            ],
        };
        let bytes = canonical(&log.to_json());
        let want_value = |t: &str| canonical(&Value::string(t));
        assert!(bytes.contains(&want_value(&changed)), "seed {seed}");
        let back = RunLog::from_json(&parse(&bytes).unwrap()).unwrap();
        assert_eq!(
            back.inputs[1].rebuild_source().as_deref(),
            Some(changed.as_str()),
            "seed {seed}"
        );
        assert_eq!(canonical(&back.to_json()), bytes, "seed {seed}");
    }
}
