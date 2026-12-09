//! The picture: a PNG with stored deflate blocks, drawn as the retired JS panel module's picture.js draws it. The PNG is read back here by
//! a small decoder, so the tests say what is in the pixels.

use wb_base::Value;
use wb_panel::{Child, Image, Ink, Monospace, Node, PALETTE, PICTURES, inspect, picture, png, ui};

fn n(x: f64) -> Value {
    Value::Number(x)
}
fn p<const N: usize>(entries: [(&str, Value); N]) -> Value {
    ui::props(entries)
}
fn text(x: &str) -> Child {
    ui::text(x, None).into()
}

struct Decoded {
    width: usize,
    height: usize,
    palette: Vec<[u8; 3]>,
    pixels: Vec<u8>,
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn be32(b: &[u8]) -> usize {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
}

/// A PNG whose image data is stored deflate blocks, checked chunk by chunk.
fn decode(bytes: &[u8]) -> Decoded {
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let (mut at, mut kinds) = (8, Vec::new());
    let (mut width, mut height, mut palette, mut idat) = (0, 0, Vec::new(), Vec::new());
    while at < bytes.len() {
        let len = be32(&bytes[at..]);
        let kind = String::from_utf8(bytes[at + 4..at + 8].to_vec()).unwrap();
        let data = &bytes[at + 8..at + 8 + len];
        assert_eq!(
            crc32(&bytes[at + 4..at + 8 + len]) as usize,
            be32(&bytes[at + 8 + len..]),
            "crc of {kind}"
        );
        match kind.as_str() {
            "IHDR" => {
                (width, height) = (be32(data), be32(&data[4..]));
                assert_eq!(&data[8..], &[8, 3, 0, 0, 0]);
            }
            "PLTE" => palette = data.chunks(3).map(|c| [c[0], c[1], c[2]]).collect(),
            "IDAT" => idat.extend_from_slice(data),
            _ => {}
        }
        kinds.push(kind);
        at += 12 + len;
    }
    assert_eq!(kinds, ["IHDR", "PLTE", "IDAT", "IEND"]);
    assert_eq!(&idat[..2], &[0x78, 0x01]);
    let (mut raw, mut at) = (Vec::new(), 2);
    loop {
        let last = idat[at] == 1;
        let len = usize::from(u16::from_le_bytes([idat[at + 1], idat[at + 2]]));
        let not = u16::from_le_bytes([idat[at + 3], idat[at + 4]]);
        assert_eq!(not, !(len as u16), "a stored block's complement");
        raw.extend_from_slice(&idat[at + 5..at + 5 + len]);
        at += 5 + len;
        if last {
            break;
        }
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    assert_eq!(be32(&idat[at..]), ((b << 16) | a) as usize, "adler32");
    assert_eq!(raw.len(), (width + 1) * height);
    let mut pixels = Vec::new();
    for row in raw.chunks(width + 1) {
        assert_eq!(row[0], 0, "no filter");
        pixels.extend_from_slice(&row[1..]);
    }
    Decoded {
        width,
        height,
        palette,
        pixels,
    }
}

fn count(d: &Decoded, ink: Ink) -> usize {
    d.pixels.iter().filter(|&&p| p == ink as u8).count()
}

fn panel(width: f64, kids: Vec<Child>) -> wb_panel::Inspected {
    let node = ui::col(Some(&p([("pad", n(4.0))])), kids);
    inspect(&node, width, 60.0, &Monospace).unwrap()
}

#[test]
fn a_png_is_signature_chunks_with_crcs_and_stored_blocks() {
    let image = Image {
        width: 3,
        height: 2,
        pixels: vec![0, 1, 2, 2, 1, 0],
        palette: vec![[1, 2, 3], [4, 5, 6], [7, 8, 9]],
    };
    let d = decode(&png(&image));
    assert_eq!((d.width, d.height), (3, 2));
    assert_eq!(d.palette, image.palette);
    assert_eq!(d.pixels, image.pixels);
}

#[test]
fn an_image_bigger_than_one_stored_block_is_split_and_reads_back() {
    let (w, h) = (700u32, 200u32);
    let pixels: Vec<u8> = (0..w * h).map(|i| (i % 7) as u8).collect();
    let image = Image {
        width: w,
        height: h,
        pixels: pixels.clone(),
        palette: vec![[0, 0, 0]; 7],
    };
    let bytes = png(&image);
    assert!(bytes.len() > 2 * 65535);
    assert_eq!(decode(&bytes).pixels, pixels);
}

#[test]
fn the_same_panel_gives_the_same_bytes() {
    let a = picture(&panel(200.0, vec![text("hello")]));
    let b = picture(&panel(200.0, vec![text("hello")]));
    assert_eq!(a[0].png, b[0].png);
}

#[test]
fn a_panel_that_fits_has_no_mark_and_its_text_is_in_ink() {
    let inspected = panel(200.0, vec![text("hello")]);
    assert!(inspected.problems.is_empty());
    let pics = picture(&inspected);
    assert_eq!(pics.len(), 1);
    assert!(pics[0].problems.is_empty() && !pics[0].cut && pics[0].undrawn.is_empty());
    let d = decode(&pics[0].png);
    assert_eq!(d.palette, PALETTE.to_vec());
    assert_eq!(count(&d, Ink::Mark), 0);
    assert!(count(&d, Ink::Ink) > 20, "the letters are drawn");
    // The cell's own edge is drawn, dashed, and the picture is the cell and its margins at 2x.
    assert!(count(&d, Ink::Edge) > 0);
    assert_eq!((d.width, d.height), ((200 + 20) * 2, (60 + 20) * 2));
}

#[test]
fn a_problem_is_outlined_and_numbered_in_the_mark_color() {
    let inspected = panel(
        60.0,
        vec![ui::text("a long line that cannot fit", Some(&p([("wrap", Value::Bool(false))]))).into()],
    );
    assert!(!inspected.problems.is_empty());
    let pics = picture(&inspected);
    let numbers: Vec<usize> = inspected.problems.iter().map(|q| q.number).collect();
    assert_eq!(pics[0].problems, numbers);
    assert!(count(&decode(&pics[0].png), Ink::Mark) > 40);
}

#[test]
fn an_overfull_scrolling_box_is_drawn_whole_beside_the_cell() {
    let rows: Vec<Child> = (0..12).map(|i| text(&format!("row {i}"))).collect();
    let node = ui::col(Some(&p([("scroll", Value::Bool(true)), ("height", n(60.0))])), rows);
    let inspected = inspect(&node, 100.0, 60.0, &Monospace).unwrap();
    let pics = picture(&inspected);
    let d = decode(&pics[0].png);
    // wider than the cell by the second part and the gap, and as tall as the content plus its label line
    assert!(d.width > (100 + 20) * 2);
    assert!(d.height > (60 + 20) * 2);
}

#[test]
fn each_tab_past_the_first_takes_a_picture_and_the_limit_names_the_rest() {
    let labels: Vec<Value> = (0..35).map(|i| Value::string(format!("t{i}"))).collect();
    let kids: Vec<Child> = (0..35).map(|i| text(&format!("page {i}"))).collect();
    let node: Node = ui::tabs(Some(&p([("labels", Value::Array(labels))])), kids);
    let inspected = inspect(&node, 300.0, 80.0, &Monospace).unwrap();
    let pics = picture(&inspected);
    assert_eq!(pics.len(), PICTURES);
    assert_eq!(pics[0].suffix, "");
    assert_eq!(pics[1].suffix, "tab2");
    assert_eq!(pics[0].undrawn.len(), 35 - PICTURES);
    assert_eq!(pics[0].undrawn[0], format!("tab{}", PICTURES + 1));
    assert_ne!(pics[0].png, pics[1].png, "another tab shows other text");
}
