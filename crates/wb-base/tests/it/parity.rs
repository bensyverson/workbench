//! Reads the goldens the retired JS parity job writes from the JS reference.

use std::path::PathBuf;
use wb_base::{Rng, Value, canonical, parse, sha256_sri};

fn golden(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; the golden is a frozen fixture of a retired JS reference",
            path.display()
        )
    });
    parse(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn field<'a>(case: &'a Value, key: &str) -> &'a Value {
    case.get(key).unwrap_or_else(|| panic!("golden case lacks {key}"))
}

#[test]
fn canonical_matches_kit_build() {
    let golden = golden("canonical.json");
    let cases = golden.as_array().expect("an array of cases");
    assert!(cases.len() >= 10, "the corpus shrank to {}", cases.len());
    for case in cases {
        let name = field(case, "name").as_str().unwrap();
        let input = field(case, "input").as_str().unwrap();
        let want = field(case, "canonical").as_str().unwrap();
        let got = canonical(&parse(input).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        assert_eq!(got, want, "{name}");
        // Canonical text reads back and writes the same.
        assert_eq!(canonical(&parse(want).unwrap()), want, "{name}: round trip");
        assert_eq!(
            sha256_sri(want.as_bytes()),
            field(case, "sha256").as_str().unwrap(),
            "{name}: sha256"
        );
    }
}

#[test]
fn rng_matches_the_js_streams() {
    let golden = golden("rng.json");
    let cases = golden.as_array().expect("an array of cases");
    assert!(cases.len() >= 5);
    for case in cases {
        let seed = field(case, "seed").as_f64().unwrap() as u32;
        let mut rng = Rng::new(seed);
        for (i, want) in field(case, "next").as_array().unwrap().iter().enumerate() {
            assert_eq!(rng.next_u32() as f64, want.as_f64().unwrap(), "seed {seed}, draw {i}");
        }
    }
}
