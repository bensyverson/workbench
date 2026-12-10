//! `wb run`'s `shot` of a view that draws an `image` node (`[image.node]`): the executable writes the image's own pixels
//! as a PNG, which is read back here and compared pixel by pixel with what the Program computed.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn be32(b: &[u8]) -> usize {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
}

/// (width, height, RGBA) of a PNG of color type 6 whose image data is stored blocks.
fn decode(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10], "a PNG");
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
    let px = raw.chunks(w * 4 + 1).flat_map(|r| r[1..].to_vec()).collect();
    (w, h, px)
}

#[test]
fn wb_run_shot_writes_the_image_nodes_pixels_to_a_png_file() {
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/run/image.bench");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-run-image");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let stem = dir.join("shot");
    let mut child = Command::new(WB)
        .arg("run")
        .arg(&entry)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(format!("wait for=0.2\nshot file={}\n", stem.display()).as_bytes())
        .expect("script");
    let o = child.wait_with_output().expect("wait");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stdout));
    let png = dir.join("shot-picture-image1.png");
    let (w, h, px) = decode(&std::fs::read(&png).unwrap_or_else(|e| panic!("{}: {e}", png.display())));
    assert_eq!((w, h), (4, 2));
    for y in 0..2usize {
        for x in 0..4usize {
            let at = (y * 4 + x) * 4;
            assert_eq!(
                &px[at..at + 4],
                &[(x * 16) as u8, (y * 128) as u8, 200, 255],
                "pixel ({x}, {y})"
            );
        }
    }
}
