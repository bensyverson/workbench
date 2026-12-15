//! `wb run`'s picture codecs (bench/HOST.md `[host.decode]`): a Program asks the host to `Decode` a picked file and
//! to `Encode` what it made of it.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

/// A photo filter: it inverts what it decodes and encodes the result for a `Save`.
const FILTER: &str = r#"bench 1
use host { File, Save, Saved, Picture, PictureFormat, Decode, Decoded, Encode, Encoded }
use view { Node, View, el, text }

record Go { jpeg: bool = false, quality: int in 1...100 = 90 }
record State { shown: Picture? = none, said: String = "", kind: PictureFormat = .png }
pub builder Photo { fit: int = 0 }
pub language Photo {
  fn clock(p: Photo) -> Clock { return .demand }
  fn init(p: Photo) -> State { return State() }
  fn step(st: inout State, p: Photo, source: [File last 1], go: [Go max 1],
          opens: inout [Decode max 1], opened: [Decoded max 1],
          packs: inout [Encode max 1], packed: [Encoded max 1],
          saves: inout [Save max 1], saved: [Saved max 1]) {
    for f in source { opens.push(Decode(blob: f.blob, fit: p.fit)) }
    for d in opened {
      match d {
        .done(request, picture) => {
          var rgba = picture.rgba
          for i in 0..<picture.width * picture.height {
            rgba[i * 4] = 255 - rgba[i * 4]
          }
          st.shown = Picture(width: picture.width, height: picture.height, rgba: rgba)
          st.said = "opened {picture.width}x{picture.height}"
        }
        .refused(request, why) => { st.said = "refused {why}" }
        .failed(request, why) => { st.said = "failed " + why }
      }
    }
    for g in go {
      let picture = st.shown
      if picture == none {
        st.said = "nothing to save"
        continue
      }
      st.kind = if g.jpeg { PictureFormat.jpeg } else { PictureFormat.png }
      packs.push(Encode(picture: picture, format: st.kind, quality: g.quality))
    }
    for e in packed {
      match e {
        .done(request, bytes) => {
          saves.push(Save(name: if st.kind == .jpeg { "out.jpg" } else { "out.png" }, media: "image/x", bytes: bytes))
        }
        .refused(request, why) => { st.said = "refused {why}" }
        .failed(request, why) => { st.said = "failed " + why }
      }
    }
    for a in saved {
      st.said = match a {
        .done(request) => "saved " + request.name
        .refused(request, why) => "refused {why}"
        .failed(request, why) => "failed " + why
      }
    }
  }
  fn text(st: State, p: Photo) -> String { return st.said }
}
pub let photo = Photo()

pub ui Photo {
  /// Photo
  control source = .file(accept: ["image/*"])
  /// Save
  control go = .record
  /// Board
  fn board(st: State, p: Photo, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
"#;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str, program: &str) -> Dir {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-run-pictures-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("filter.bench"), program).expect("write");
        Dir(dir)
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(name), bytes).expect("fixture");
    }

    fn saved(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.0.join("files").join(name)).expect("saved")
    }

    fn run(&self, args: &[&str], script: &str) -> Output {
        let mut child = Command::new(WB)
            .arg("run")
            .arg(self.0.join("filter.bench"))
            .args(args)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn wb");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(script.as_bytes())
            .expect("write script");
        child.wait_with_output().expect("wait")
    }

    /// Runs a script that must pass.
    fn ok(&self, args: &[&str], script: &str) -> String {
        let o = self.run(args, script);
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(o.status.code(), Some(0), "{said}");
        said
    }
}

fn png_of(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, width, height);
    e.set_color(color);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().expect("header").write_image_data(data).expect("data");
    out
}

fn read_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("png");
    let mut data = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut data).expect("frame");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width, info.height, data)
}

/// A flat JPEG of one color.
fn jpeg_of(width: u16, height: u16, rgb: [u8; 3]) -> Vec<u8> {
    let data: Vec<u8> = rgb
        .iter()
        .copied()
        .cycle()
        .take(usize::from(width) * usize::from(height) * 3)
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 95)
        .encode(&data, width, height, jpeg_encoder::ColorType::Rgb)
        .expect("jpeg");
    out
}

fn read_jpeg(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut d = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(bytes));
    let data = d.decode().expect("jpeg");
    let (w, h) = d.dimensions().expect("size");
    (w, h, data)
}

const PIXELS: [u8; 8] = [10, 20, 30, 255, 40, 50, 60, 128];

#[test]
fn a_png_is_decoded_filtered_and_saved_as_a_png_with_exact_pixels() {
    let dir = Dir::new("png", FILTER);
    dir.put("in.png", &png_of(2, 1, png::ColorType::Rgba, &PIXELS));
    let said = dir.ok(
        &["--out", "files"],
        "pick input=source path=in.png\nexpect text=photo has=\"opened 2x1\"\ncontrol name=go jpeg=false\nexpect text=photo has=\"saved out.png\"\n",
    );
    assert!(said.contains("effect opens Decode(blob: "), "{said}");
    assert!(
        said.contains("effect packs Encode(picture: 2x1, format: .png, quality: 90)"),
        "{said}"
    );
    assert!(
        said.contains("picture: Picture(width: 2, height: 1, rgba: 8 bytes)"),
        "{said}"
    );
    let (w, h, rgba) = read_png(&dir.saved("out.png"));
    assert_eq!((w, h), (2, 1));
    assert_eq!(rgba, [245, 20, 30, 255, 215, 50, 60, 128]);
}

#[test]
fn a_png_without_alpha_or_in_gray_decodes_to_four_bytes_a_pixel() {
    let dir = Dir::new("gray", FILTER);
    dir.put("in.png", &png_of(2, 1, png::ColorType::Grayscale, &[0, 200]));
    dir.ok(
        &["--out", "files"],
        "pick input=source path=in.png\ncontrol name=go\nexpect text=photo has=\"saved out.png\"\n",
    );
    assert_eq!(read_png(&dir.saved("out.png")).2, [255, 0, 0, 255, 55, 200, 200, 255]);
}

#[test]
fn a_jpeg_is_decoded_and_a_jpeg_is_written() {
    let dir = Dir::new("jpeg", FILTER);
    dir.put("in.jpg", &jpeg_of(16, 8, [200, 100, 50]));
    dir.ok(
        &["--out", "files"],
        "pick input=source path=in.jpg\nexpect text=photo has=\"opened 16x8\"\ncontrol name=go jpeg=true\nexpect text=photo has=\"saved out.jpg\"\n",
    );
    let (w, h, rgb) = read_jpeg(&dir.saved("out.jpg"));
    assert_eq!((w, h), (16, 8));
    for (got, want) in rgb[..3].iter().zip([55u8, 100, 50]) {
        assert!(got.abs_diff(want) <= 4, "{:?}", &rgb[..3]);
    }
}

#[test]
fn quality_changes_the_jpegs_size() {
    let dir = Dir::new("quality", FILTER);
    let noisy: Vec<u8> = (0..64u32 * 64 * 4)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    dir.put("in.png", &png_of(64, 64, png::ColorType::Rgba, &noisy));
    dir.ok(
        &["--out", "files"],
        "pick input=source path=in.png\ncontrol name=go jpeg=true quality=95\n",
    );
    let high = dir.saved("out.jpg").len();
    dir.ok(
        &["--out", "files"],
        "pick input=source path=in.png\ncontrol name=go jpeg=true quality=10\n",
    );
    assert!(dir.saved("out.jpg").len() < high / 2);
}

#[test]
fn fit_bounds_the_longer_side_and_keeps_the_shape() {
    let dir = Dir::new(
        "fit",
        &FILTER.replace(
            "pub builder Photo { fit: int = 0 }",
            "pub builder Photo { fit: int = 4 }",
        ),
    );
    dir.put("wide.png", &png_of(10, 5, png::ColorType::Rgb, &[100; 150]));
    dir.put("tall.jpg", &jpeg_of(8, 32, [1, 2, 3]));
    dir.put("small.png", &png_of(2, 3, png::ColorType::Rgb, &[7; 18]));
    dir.ok(
        &[],
        "pick input=source path=wide.png\nexpect text=photo value=\"opened 4x2\"\npick input=source path=tall.jpg\nexpect text=photo value=\"opened 1x4\"\npick input=source path=small.png\nexpect text=photo value=\"opened 2x3\"\n",
    );
}

/// An EXIF `Orientation` of 6 is a camera held on its side: the stored 4x2 picture is shown 2x4.
#[test]
fn a_cameras_orientation_is_applied() {
    let mut jpeg = jpeg_of(4, 2, [1, 2, 3]);
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
    let mut segment = vec![0xff, 0xe1];
    segment.extend_from_slice(&u16::try_from(exif.len() + 2).expect("short").to_be_bytes());
    segment.append(&mut exif);
    jpeg.splice(2..2, segment);
    let dir = Dir::new("exif", FILTER);
    dir.put("side.jpg", &jpeg);
    dir.ok(
        &[],
        "pick input=source path=side.jpg\nexpect text=photo value=\"opened 2x4\"\n",
    );
}

#[test]
fn a_file_that_is_no_picture_is_a_failed_outcome_with_a_reason() {
    let dir = Dir::new("not-a-picture", FILTER);
    dir.put("a.png", b"hello, not a picture");
    let mut cut = png_of(4, 4, png::ColorType::Rgb, &[1; 48]);
    cut.truncate(40);
    dir.put("cut.png", &cut);
    dir.ok(
        &[],
        "pick input=source path=a.png\nexpect text=photo has=\"failed not a PNG or JPEG\"\npick input=source path=cut.png\nexpect text=photo has=\"failed \"\n",
    );
}

#[test]
fn a_picture_past_the_pixel_limit_is_refused_as_too_large() {
    // a header that claims 100000 x 100000 and holds almost nothing
    let mut png = png_of(1, 1, png::ColorType::Rgb, &[1, 2, 3]);
    png[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    png[20..24].copy_from_slice(&100_000u32.to_be_bytes());
    let crc = crc32(&png[12..29]);
    png[29..33].copy_from_slice(&crc.to_be_bytes());
    let dir = Dir::new("too-large", FILTER);
    dir.put("huge.png", &png);
    dir.ok(
        &[],
        "pick input=source path=huge.png\nexpect text=photo value=\"refused tooLarge\"\n",
    );
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |mut c, b| {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1));
        }
        c
    })
}

#[test]
fn respond_and_deny_answer_a_picture_request_without_a_codec() {
    let dir = Dir::new("respond", FILTER);
    dir.put("in.png", &png_of(2, 1, png::ColorType::Rgba, &PIXELS));
    dir.ok(
        &[],
        "respond to=opens outcome=refused why=declined\npick input=source path=in.png\nexpect text=photo value=\"refused declined\"\nrespond to=opens outcome=failed why=\"no luck\"\npick input=source path=in.png\nexpect text=photo value=\"failed no luck\"\n",
    );
    dir.ok(
        &["--deny", "host.image"],
        "pick input=source path=in.png\nexpect text=photo value=\"refused notOffered\"\n",
    );
}

#[test]
fn a_picture_whose_bytes_do_not_match_its_size_is_not_encoded() {
    let program = FILTER.replace(
        "Picture(width: picture.width, height: picture.height, rgba: rgba)",
        "Picture(width: picture.width + 1, height: picture.height, rgba: rgba)",
    );
    let dir = Dir::new("mismatch", &program);
    dir.put("in.png", &png_of(2, 1, png::ColorType::Rgba, &PIXELS));
    dir.ok(
        &[],
        "pick input=source path=in.png\ncontrol name=go\nexpect text=photo has=\"failed \"\n",
    );
}

/// Each of two 32-megapixel pictures is one blob's cap exactly and answers `.done`; with their files they pass what one
/// record may carry, so the record is not written (`[host.blob-cap]`).
#[test]
#[ignore = "prerelease"]
fn a_record_of_two_pictures_at_the_cap_is_refused_when_it_is_written() {
    // without the invert loop, which would run past the step budget at this size
    let program = FILTER.replace("rgba[i * 4] = 255 - rgba[i * 4]", "break");
    assert_ne!(program, FILTER);
    let dir = Dir::new("record-cap", &program);
    for (name, color) in [("a.png", 1), ("b.png", 2)] {
        let pixels = vec![color; 8192 * 4096];
        dir.put(name, &png_of(8192, 4096, png::ColorType::Grayscale, &pixels));
    }
    let o = dir.run(
        &[],
        "pick input=source path=a.png\npick input=source path=b.png\nrecord file=r.json\n",
    );
    let said = String::from_utf8_lossy(&o.stdout);
    assert_ne!(o.status.code(), Some(0), "{said}");
    assert!(said.contains("N028") && said.contains("268435456"), "{said}");
    assert!(!dir.0.join("r.json").exists(), "no record is left behind");
}
