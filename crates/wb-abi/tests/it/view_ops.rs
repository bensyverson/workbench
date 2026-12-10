//! The patch opcodes a view's diff needs beyond the chrome's (insert before a sibling, a text node,
//! a move, an attribute removed, a property set, a marked box) and the events the page forwards
//! from a view's nodes (pointer, input, change, resize, activate). Leaf `nodes`.

use wb_abi::schema::{self, event, op};
use wb_abi::{Event, EventDecodeError, Frame, Patch, abi_js};

fn round_trip(patches: Vec<Patch>) -> Vec<Patch> {
    let f = Frame {
        patches,
        ..Frame::default()
    };
    let mut bytes = Vec::new();
    f.encode(&mut bytes);
    Frame::decode(&bytes).expect("decodes").patches
}

#[test]
fn the_version_moved_and_every_opcode_has_an_argument_count() {
    assert_eq!(schema::VERSION, 17);
    assert_eq!(schema::PATCH_ARGS.len(), op::ALL.len());
    for (i, (name, v)) in op::ALL.iter().enumerate() {
        assert_eq!(*v as usize, i + 1, "opcodes are 1.. in table order: {name}");
    }
}

#[test]
fn the_view_patches_round_trip() {
    let patches = vec![
        Patch::CreateBefore {
            id: 7,
            parent: 1,
            before: 5,
            svg: true,
            tag: "circle".into(),
        },
        Patch::CreateBefore {
            id: 8,
            parent: 1,
            before: 0,
            svg: false,
            tag: "li".into(),
        },
        Patch::TextNode {
            id: 9,
            parent: 1,
            before: 7,
            text: "h\u{e9}llo <b>".into(),
        },
        Patch::Move {
            id: 5,
            parent: 1,
            before: 0,
        },
        Patch::RemoveAttr {
            id: 7,
            name: "stroke-width".into(),
        },
        Patch::Prop {
            id: 7,
            name: "value".into(),
            value: "3.5".into(),
        },
        Patch::MarkBox { id: 7 },
        Patch::UnmarkBox { id: 7 },
    ];
    assert_eq!(round_trip(patches.clone()), patches);
}

#[test]
fn a_patch_with_a_blob_range_outside_the_blob_is_refused() {
    let mut bytes = Vec::new();
    Frame {
        patches: vec![Patch::Prop {
            id: 1,
            name: "value".into(),
            value: "x".into(),
        }],
        ..Frame::default()
    }
    .encode(&mut bytes);
    let at = (schema::header::WORDS as usize + 1) * 4;
    // the opcode, then id, nameOff, nameLen, valOff, valLen: push the value past the blob
    bytes[at + 5 * 4..at + 5 * 4 + 4].copy_from_slice(&900u32.to_le_bytes());
    assert!(Frame::decode(&bytes).is_err());
}

#[test]
fn the_event_kinds_are_distinct_and_keep_the_chromes() {
    assert_eq!((event::CLICK, event::CHANGE), (1, 2));
    let mut seen: Vec<u32> = event::ALL.iter().map(|t| t.1).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), event::ALL.len());
    for (name, _) in [
        ("POINTER_DOWN", 0),
        ("POINTER_MOVE", 0),
        ("POINTER_UP", 0),
        ("POINTER_CANCEL", 0),
        ("INPUT", 0),
        ("CHANGE_VALUE", 0),
        ("RESIZE", 0),
        ("ACTIVATE", 0),
        ("GAMEPAD", 0),
        ("MIDI", 0),
        ("GESTURE", 0),
    ] {
        assert!(event::ALL.iter().any(|(n, _)| *n == name), "{name}");
    }
}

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

#[test]
fn an_event_round_trips_with_its_point_box_and_value() {
    let mut e = pointer();
    let mut bytes = Vec::new();
    e.encode(&mut bytes);
    assert_eq!(bytes.len() % 4, 0);
    assert_eq!(Event::decode(&bytes), Ok(e.clone()));
    e.kind = event::INPUT;
    e.value = "caf\u{e9} 0.5".into();
    e.encode(&mut bytes);
    assert_eq!(Event::decode(&bytes), Ok(e.clone()));
    e.kind = event::POINTER_MOVE;
    e.value = String::new();
    e.under = vec![31, 12, 7, 7, 0];
    e.encode(&mut bytes);
    assert_eq!(
        Event::decode(&bytes),
        Ok(e.clone()),
        "the ids under the pointer, top first, repeats kept"
    );
    e.value = "x".into();
    e.encode(&mut bytes);
    assert_eq!(Event::decode(&bytes), Ok(e), "with a value too");
}

#[test]
fn a_list_of_ids_that_runs_past_the_bytes_is_refused() {
    let mut e = pointer();
    e.under = vec![1, 2, 3];
    let mut bytes = Vec::new();
    e.encode(&mut bytes);
    let at = schema::event_words::UNDER_LEN as usize * 4;
    bytes[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Event::decode(&bytes).is_err());
    e.encode(&mut bytes);
    bytes.truncate(bytes.len() - 4);
    assert!(Event::decode(&bytes).is_err());
}

#[test]
fn an_event_that_is_short_or_whose_value_overruns_is_refused() {
    let mut bytes = Vec::new();
    let mut e = pointer();
    e.value = "abc".into();
    e.encode(&mut bytes);
    assert_eq!(Event::decode(&bytes[..8]), Err(EventDecodeError::Short));
    assert_eq!(Event::decode(&bytes[..bytes.len() - 4]), Err(EventDecodeError::Short));
    let mut bad = bytes.clone();
    // the value's length word is the last header word: claim more than there is
    let len_at = (schema::event_words::VALUE_LEN as usize) * 4;
    bad[len_at..len_at + 4].copy_from_slice(&100u32.to_le_bytes());
    assert_eq!(Event::decode(&bad), Err(EventDecodeError::Short));
    // a value that is not UTF-8 is refused, never lossily read
    let mut text = Vec::new();
    e.encode(&mut text);
    let n = text.len();
    text[n - 4] = 0xff;
    assert_eq!(Event::decode(&text), Err(EventDecodeError::Utf8));
}

#[test]
fn the_page_decoder_writes_events_the_core_reads() {
    let js = abi_js();
    for want in [
        "export function encodeEvent",
        "POINTER_DOWN",
        "export const MODS",
        "EVENT_WORDS",
    ] {
        assert!(js.contains(want), "abi.js lacks {want}");
    }
}

#[test]
fn a_views_node_ids_start_above_the_chromes() {
    const { assert!(schema::VIEW_NODE_BASE >= 1 << 20) };
    const { assert!(schema::VIEW_NODE_SPAN >= 1 << 16) };
    const { assert!(schema::VIEW_NODE_BASE as u64 + schema::VIEW_NODE_SPAN as u64 <= u32::MAX as u64) };
}

fn pixels(id: u32, w: u32, h: u32, fill: u8) -> Patch {
    Patch::Pixels {
        id,
        width: w,
        height: h,
        rgba: std::rc::Rc::new(vec![fill; (w * h * 4) as usize]),
    }
}

#[test]
fn a_pixels_patch_round_trips_with_its_bytes_in_the_blob() {
    let patches = vec![pixels(7, 3, 2, 9), Patch::MarkBox { id: 7 }, pixels(8, 1, 1, 255)];
    assert_eq!(round_trip(patches.clone()), patches);
    assert_eq!(op::PIXELS, 15);
    assert_eq!(schema::PATCH_ARGS[op::PIXELS as usize - 1], 5);
}

#[test]
fn a_pixels_patch_costs_its_bytes_once_in_the_frame() {
    let mut bytes = Vec::new();
    Frame {
        patches: vec![pixels(7, 16, 16, 1)],
        ..Frame::default()
    }
    .encode(&mut bytes);
    let empty = {
        let mut b = Vec::new();
        Frame::default().encode(&mut b);
        b.len()
    };
    assert!(
        bytes.len() >= empty + 1024 && bytes.len() <= empty + 1024 + 64,
        "{}",
        bytes.len()
    );
}

#[test]
fn a_pixels_patch_whose_size_does_not_match_its_bytes_is_refused() {
    let mut bytes = Vec::new();
    Frame {
        patches: vec![pixels(7, 2, 2, 1)],
        ..Frame::default()
    }
    .encode(&mut bytes);
    let at = (schema::header::WORDS as usize + 1) * 4;
    // the opcode, then id, width, height, off, len: say the image is 3 wide
    bytes[at + 2 * 4..at + 2 * 4 + 4].copy_from_slice(&3u32.to_le_bytes());
    assert!(Frame::decode(&bytes).is_err());
}
