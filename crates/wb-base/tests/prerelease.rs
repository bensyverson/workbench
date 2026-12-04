//! Slow tests: `cargo test` skips them; `npm run test:prerelease` runs them (`--ignored`).

use wb_base::{OffsetMap, Rng, Value, canonical, parse, sha256};

fn random_string(r: &mut Rng) -> String {
    let pool = [
        'a',
        'Z',
        '"',
        '\\',
        '\n',
        '\u{1}',
        'é',
        '€',
        '\u{FFFF}',
        '\u{10000}',
        '😀',
        '/',
        ' ',
    ];
    (0..r.int(0, 6)).map(|_| *r.pick(&pool)).collect()
}

fn random_number(r: &mut Rng) -> f64 {
    match r.int(0, 3) {
        0 => r.int(-1000, 1000) as f64,
        1 => r.between(-1e6, 1e6),
        2 => f64::from_bits(((r.next_u32() as u64) << 32) | r.next_u32() as u64),
        _ => *r.pick(&[
            0.0,
            -0.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e21,
            1e-7,
            5e-324,
        ]),
    }
}

fn random_value(r: &mut Rng, depth: usize) -> Value {
    match r.int(0, if depth >= 4 { 3 } else { 5 }) {
        0 => Value::Null,
        1 => Value::Bool(r.chance(0.5)),
        2 => Value::Number(random_number(r)),
        3 => Value::string(random_string(r)),
        4 => Value::Array((0..r.int(0, 4)).map(|_| random_value(r, depth + 1)).collect()),
        _ => Value::object((0..r.int(0, 4)).map(|_| (random_string(r), random_value(r, depth + 1)))),
    }
}

#[test]
#[ignore = "prerelease"]
fn canonical_text_is_a_fixed_point_of_read_then_write() {
    let mut r = Rng::new(20261204);
    for case in 0..20_000 {
        let text = canonical(&random_value(&mut r, 0));
        let again = canonical(&parse(&text).unwrap_or_else(|e| panic!("case {case}: {e:?} in {text}")));
        assert_eq!(again, text, "case {case}");
    }
}

#[test]
#[ignore = "prerelease"]
fn offset_map_round_trips_random_text() {
    let mut r = Rng::new(7);
    for case in 0..2_000 {
        let text: String = (0..r.int(0, 200))
            .map(|_| *r.pick(&['a', 'é', '€', '😀', '\n', 'z']))
            .collect();
        let map = OffsetMap::new(&text);
        for (b, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let u = map.utf16(b).unwrap();
            assert_eq!(map.byte(u), Some(b), "case {case}");
            assert_eq!(text[..b].encode_utf16().count(), u, "case {case}");
        }
    }
}

#[test]
#[ignore = "prerelease"]
fn sha256_of_a_long_stream_is_independent_of_chunking() {
    let mut r = Rng::new(99);
    let data: Vec<u8> = (0..1_000_000).map(|_| r.next_u32() as u8).collect();
    let whole = sha256(&data);
    let mut h = wb_base::Sha256::new();
    let mut at = 0;
    while at < data.len() {
        let n = (r.int(1, 200) as usize).min(data.len() - at);
        h.update(&data[at..at + n]);
        at += n;
    }
    assert_eq!(h.finalize(), whole);
}
