//! The page's viewport at a release (`Seen`): its codec, and the bytes the page's writer makes.

use wb_abi::{Seen, SeenDecodeError};

fn seen() -> Seen {
    Seen {
        viewport: [-100.0, -50.5, 900.0, 450.0],
    }
}

#[test]
fn a_seen_reads_back_as_written() {
    let mut bytes = Vec::new();
    seen().encode(&mut bytes);
    assert_eq!(bytes.len(), 16, "one box");
    assert_eq!(Seen::decode(&bytes), Ok(seen()));
}

#[test]
fn bytes_that_are_short_or_not_finite_are_refused() {
    let mut bytes = Vec::new();
    seen().encode(&mut bytes);
    assert_eq!(Seen::decode(&bytes[..bytes.len() - 4]), Err(SeenDecodeError::Short));
    let mut bad = bytes.clone();
    bad[0..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(Seen::decode(&bad), Err(SeenDecodeError::NotFinite));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `web/test/dom-seen.test.mjs` encodes the same boxes with `encodeSeen` and compares with this file.
#[test]
fn the_bytes_of_a_seen_are_the_ones_the_page_writes() {
    let mut bytes = Vec::new();
    seen().encode(&mut bytes);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/test/fixtures/seen-bytes.hex");
    let want = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(hex(&bytes), want.trim(), "regenerate {path} from this test's encoding");
}
