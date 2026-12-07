//! What the page sees of a view at a release (`Seen`): its codec, and the bytes the page's writer makes.

use wb_abi::{Seen, SeenDecodeError};

fn seen() -> Seen {
    Seen {
        view: [0.0, -2.5, 300.0, 200.0],
        overflow: [-20.0, -10.0, 450.0, 200.0],
        area: Some([-100.0, -50.0, 900.0, 450.0]),
    }
}

#[test]
fn a_seen_reads_back_as_written_with_or_without_an_area() {
    for s in [seen(), Seen { area: None, ..seen() }] {
        let mut bytes = Vec::new();
        s.encode(&mut bytes);
        assert_eq!(Seen::decode(&bytes), Ok(s));
    }
}

#[test]
fn bytes_that_are_short_or_not_finite_are_refused() {
    let mut bytes = Vec::new();
    seen().encode(&mut bytes);
    assert_eq!(Seen::decode(&bytes[..bytes.len() - 4]), Err(SeenDecodeError::Short));
    let mut bad = bytes.clone();
    bad[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(Seen::decode(&bad), Err(SeenDecodeError::NotFinite));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `web/test/dom-views.test.mjs` encodes the same boxes with `encodeSeen` and compares with this file.
#[test]
fn the_bytes_of_a_seen_are_the_ones_the_page_writes() {
    let mut bytes = Vec::new();
    seen().encode(&mut bytes);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/test/fixtures/seen-bytes.hex");
    let want = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(hex(&bytes), want.trim(), "regenerate {path} from this test's encoding");
}
