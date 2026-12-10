//! `png_rgba`: an RGBA image's PNG (color type 6, 8 bits a channel), stored deflate blocks like the palette one, so the
//! same pixels give the same bytes. Read back here by a small decoder.

use wb_panel::png_rgba;

fn be32(b: &[u8]) -> usize {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
}

/// (width, height, RGBA bytes) of a PNG made of an IHDR of color type 6, IDATs of stored blocks and an IEND.
fn decode(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let (mut at, mut kinds, mut idat) = (8, Vec::new(), Vec::new());
    let (mut w, mut h) = (0, 0);
    while at < bytes.len() {
        let len = be32(&bytes[at..]);
        let kind = String::from_utf8(bytes[at + 4..at + 8].to_vec()).unwrap();
        let data = &bytes[at + 8..at + 8 + len];
        if kind == "IHDR" {
            (w, h) = (be32(data), be32(&data[4..]));
            assert_eq!(&data[8..], &[8, 6, 0, 0, 0], "8 bits, RGBA, no interlace");
        }
        if kind == "IDAT" {
            idat.extend_from_slice(data);
        }
        kinds.push(kind);
        at += 12 + len;
    }
    assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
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
    assert_eq!(raw.len(), (w * 4 + 1) * h);
    let mut px = Vec::new();
    for row in raw.chunks(w * 4 + 1) {
        assert_eq!(row[0], 0, "no filter");
        px.extend_from_slice(&row[1..]);
    }
    (w, h, px)
}

#[test]
fn a_png_of_rgba_pixels_reads_back_as_the_same_pixels() {
    let px: Vec<u8> = (0..3 * 2 * 4).map(|i| (i * 11) as u8).collect();
    assert_eq!(decode(&png_rgba(3, 2, &px)), (3, 2, px));
}

#[test]
fn a_large_image_spans_several_stored_blocks() {
    let px: Vec<u8> = (0..256 * 256 * 4).map(|i| (i % 251) as u8).collect();
    let (w, h, back) = decode(&png_rgba(256, 256, &px));
    assert_eq!((w, h), (256, 256));
    assert!(back == px);
}

#[test]
fn the_same_pixels_give_the_same_bytes() {
    let px = vec![9u8; 16];
    assert_eq!(png_rgba(2, 2, &px), png_rgba(2, 2, &px));
}
