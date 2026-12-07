//! The Event codec against hostile bytes, and against the page's own writer (review of 4293c8d).

use wb_abi::Event;
use wb_abi::schema::{self, event};

fn pointer() -> Event {
    Event {
        node: 12,
        target: 15,
        kind: event::POINTER_DOWN,
        mods: schema::mods::ALT | schema::mods::SHIFT,
        pointer: 3,
        x: 12.5,
        y: -4.25,
        box_w: 640.0,
        box_h: 360.0,
        value: String::new(),
        under: Vec::new(),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `web/test/dom-review.test.mjs` encodes the same fields with `encodeEvent` and compares with this
/// file, so the two sides are checked against each other and not each against its own copy of the layout.
#[test]
fn the_bytes_of_an_event_are_the_ones_the_page_writes() {
    let mut e = pointer();
    e.kind = event::INPUT;
    e.value = "caf\u{e9} 0.5".into();
    e.under = vec![7, 3, 3];
    let mut bytes = Vec::new();
    e.encode(&mut bytes);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/test/fixtures/event-bytes.hex");
    let want = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(hex(&bytes), want.trim(), "regenerate {path} from this test's encoding");
}

#[test]
fn hostile_event_bytes_are_refused_or_read_and_never_panic() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as u32
    };
    let mut good = Vec::new();
    let mut e = pointer();
    e.value = "abc".into();
    e.encode(&mut good);
    for _ in 0..20_000 {
        let mut b = good.clone();
        for _ in 0..1 + next() % 4 {
            let i = next() as usize % b.len();
            b[i] = next() as u8;
        }
        b.truncate(next() as usize % (b.len() + 1));
        let _ = Event::decode(&b);
    }
    for len in [u32::MAX, u32::MAX - 1, u32::MAX - 3, 1 << 31] {
        let mut b = good.clone();
        let at = (schema::event_words::VALUE_LEN as usize) * 4;
        b[at..at + 4].copy_from_slice(&len.to_le_bytes());
        let r = Event::decode(&b);
        assert!(r.is_err(), "{len}: {r:?}");
    }
}
