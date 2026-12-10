//! A shot of a view that holds `image` nodes (`[image.node]`): the view's markup as always, and each image's own pixels as a
//! PNG, since no rasterizer is linked and the markup alone shows an empty canvas. The PNG is read back here.

use wb_core::headless::{Batch, Page, Row, batch_text};
use wb_core::texts::Open;

/// A heat map of `side` by `side`: a red ramp across, a green ramp down, a blue that is the Program's `phase`.
fn program(side: i64) -> String {
    format!(
        "bench 1
use view {{ Node, View, el, text, image }}

pub builder Heat {{ phase: int in 0...255 = 40 }}
record State {{ px: Bytes = Bytes([]) }}

pub language Heat {{
  fn init(p: Heat) -> State {{
    var b = Bytes(count: {side} * {side} * 4)
    for y in 0 ..< {side} {{
      for x in 0 ..< {side} {{
        let word: u32 = u32(p.phase * 65536 + y * 256 + x) + 0xff000000
        b.setU32le((y * {side} + x) * 4, word)
      }}
    }}
    return State(px: b)
  }}
}}

pub ui Heat {{
  /// The map
  fn map(st: State, p: Heat, v: View) -> Node {{
    return el(.div, .(), [text(\"above\"), image({side}, {side}, st.px), image(2, 1, Bytes([1, 2, 3, 4, 5, 6, 7, 8]))])
  }}
}}

pub let heat = Heat()
"
    )
}

fn page(side: i64) -> Page {
    Page::open(Open {
        book: Vec::new(),
        program: Some(("heat.bench".to_owned(), program(side))),
        packages: Vec::new(),
    })
}

fn files(b: &Batch, block: usize) -> Vec<(String, Vec<u8>)> {
    b.blocks[block]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::File { path, bytes } => Some((path.clone(), bytes.clone())),
            _ => None,
        })
        .collect()
}

fn be32(b: &[u8]) -> usize {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
}

/// (width, height, RGBA) of a PNG of color type 6 with stored blocks.
fn decode(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let (mut at, mut idat, mut w, mut h) = (8, Vec::new(), 0, 0);
    while at < bytes.len() {
        let len = be32(&bytes[at..]);
        let data = &bytes[at + 8..at + 8 + len];
        match &bytes[at + 4..at + 8] {
            b"IHDR" => {
                (w, h) = (be32(data), be32(&data[4..]));
                assert_eq!(&data[8..], &[8, 6, 0, 0, 0]);
            }
            b"IDAT" => idat.extend_from_slice(data),
            _ => {}
        }
        at += 12 + len;
    }
    let (mut raw, mut at) = (Vec::new(), 2);
    loop {
        let last = idat[at] == 1;
        let len = usize::from(u16::from_le_bytes([idat[at + 1], idat[at + 2]]));
        raw.extend_from_slice(&idat[at + 5..at + 5 + len]);
        at += 5 + len;
        if last {
            break;
        }
    }
    let mut px = Vec::new();
    for row in raw.chunks(w * 4 + 1) {
        px.extend_from_slice(&row[1..]);
    }
    (w, h, px)
}

#[test]
fn a_shot_writes_each_image_nodes_pixels_as_a_png() {
    let mut page = page(16);
    let b = page.run_script("shot file=out/heat\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let f = files(&b, 0);
    let names: Vec<&str> = f.iter().map(|(p, _)| p.as_str()).collect();
    let pngs: Vec<&(String, Vec<u8>)> = f.iter().filter(|(p, _)| p.ends_with(".png")).collect();
    assert_eq!(pngs.len(), 2, "one PNG for each image: {names:?}");
    assert!(
        f.iter().any(|(p, _)| p.ends_with(".html")),
        "the markup is still written: {names:?}"
    );
    assert_ne!(pngs[0].0, pngs[1].0, "each image its own name: {names:?}");
    let (w, h, px) = decode(&pngs[0].1);
    assert_eq!((w, h), (16, 16));
    // pixel (x, y): R = x, G = y, B = the phase, A = 255 (ABGR in the little-endian word)
    for (x, y) in [(0, 0), (15, 0), (0, 15), (7, 9), (15, 15)] {
        let at = (y * 16 + x) * 4;
        assert_eq!(&px[at..at + 4], &[x as u8, y as u8, 40, 255], "pixel ({x}, {y})");
    }
    let (w, h, px) = decode(&pngs[1].1);
    assert_eq!((w, h, px), (2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]));
}

#[test]
fn a_shot_of_a_view_with_no_image_writes_no_png() {
    let mut page = Page::open(Open {
        book: Vec::new(),
        program: Some((
            "plain.bench".to_owned(),
            program(4).replace(
                "image(4, 4, st.px), image(2, 1, Bytes([1, 2, 3, 4, 5, 6, 7, 8]))",
                "text(\"b\")",
            ),
        )),
        packages: Vec::new(),
    });
    let b = page.run_script("shot file=out/p\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(files(&b, 0).iter().all(|(p, _)| !p.ends_with(".png")));
}

#[test]
fn a_shot_of_an_image_the_view_got_wrong_writes_no_png_for_it() {
    let bad = program(4).replace("image(4, 4, st.px)", "image(5, 5, st.px)");
    let mut page = Page::open(Open {
        book: Vec::new(),
        program: Some(("bad.bench".to_owned(), bad)),
        packages: Vec::new(),
    });
    let b = page.run_script("shot file=out/b\n");
    let f = files(&b, 0);
    assert_eq!(
        f.iter().filter(|(p, _)| p.ends_with(".png")).count(),
        1,
        "only the good one"
    );
}
