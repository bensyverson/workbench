//! The picture platform function (c/platform_pictures.c over the vendored Wuffs and stb_image_write): its
//! decode and encode slots held to wb's own codecs (the pure-Rust ones of `wb run`, included by path: the
//! oracle), the caps of `[host.blob-cap]`, hostile files under the sanitizers, and a build that offers no
//! pictures. The driver is compiled once per flavor (plain, and `-fsanitize=address,undefined`); the
//! vendored files cost about a second of the compiler each time.

use crate::cc::{c_dir, compile, compilers, scratch};
use crate::fixtures::Fixture;
use crate::oracle_memo::split;
use bench_c::Budgets;
use bench_export::session::session;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use wb_host::{Picture, PictureCodecs, PictureError, PictureFormat};

#[path = "../../../wb-cli/src/pictures.rs"]
#[allow(dead_code)]
pub(crate) mod oracle;

const DRIVER_C: &str = r#"/* The test driver of the picture platform (c/platform_pictures.c).
 *
 * decode <file> <fit> <out>                    D <outcome> <w> <h> <why>   (pixels to <out> on done)
 * encode <rgba> <w> <h> <png|jpeg> <q> <out>   E <outcome> <len> <why>     (bytes to <out> on done)
 * fuzz <file> <seed> <ms>                      Z <rounds> <done> <failed> <toolarge>
 * prefixes <file>                              P <tries> <done> <failed> <toolarge> (every prefix)
 * chain <file> <fit> <out>                     C <outcome...> (decode, encode PNG, decode again, compare)
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "platform_pictures.h"

static uint8_t *slurp(const char *path, size_t *len) {
  FILE *f = fopen(path, "rb");
  uint8_t *buf = NULL;
  size_t cap = 0, n = 0, got;
  if (f == NULL) return NULL;
  for (;;) {
    if (n == cap) {
      cap = cap ? cap * 2 : 65536;
      buf = realloc(buf, cap);
    }
    got = fread(buf + n, 1, cap - n, f);
    if (got == 0) break;
    n += got;
  }
  fclose(f);
  *len = n;
  return buf ? buf : malloc(1);
}

static void spit(const char *path, const uint8_t *b, size_t n) {
  FILE *f = fopen(path, "wb");
  if (f == NULL) exit(2);
  if (n) fwrite(b, 1, n, f);
  fclose(f);
}

static uint64_t rng_state;
static uint32_t rnd(void) {
  rng_state ^= rng_state << 13;
  rng_state ^= rng_state >> 7;
  rng_state ^= rng_state << 17;
  return (uint32_t)(rng_state >> 11);
}

typedef struct { unsigned done, failed, large; } tally;
static void count(tally *t, wb_outcome r) {
  if (r == WB_DONE) t->done++;
  else if (r == WB_TOO_LARGE) t->large++;
  else t->failed++;
}

static wb_outcome one(const uint8_t *b, size_t n, uint32_t fit, tally *t) {
  wb_picture p;
  char why[200];
  wb_outcome r = wbp_decode(NULL, b, n, fit, &p, why, sizeof why);
  if (r == WB_DONE) {
    if (p.rgba == NULL || p.width == 0 || p.height == 0) { printf("BAD done picture\n"); exit(3); }
    /* touch every byte: a short block is an address error under the sanitizer */
    { size_t i, n4 = (size_t)p.width * p.height * 4; unsigned x = 0; for (i = 0; i < n4; i += 4093) x += p.rgba[i]; if (x == 12345678u) putchar(' '); }
    free(p.rgba);
  } else if (p.rgba != NULL) {
    printf("BAD picture with a refusal\n");
    exit(3);
  }
  if (t) count(t, r);
  return r;
}

int main(int argc, char **argv) {
  size_t len = 0;
  if (argc >= 5 && !strcmp(argv[1], "decode")) {
    uint8_t *b = slurp(argv[2], &len);
    wb_picture p;
    char why[200] = "";
    wb_outcome r = wbp_decode(NULL, b, len, (uint32_t)atol(argv[3]), &p, why, sizeof why);
    printf("D %d %u %u %s\n", (int)r, p.width, p.height, r == WB_DONE ? "" : why);
    if (r == WB_DONE) { spit(argv[4], p.rgba, (size_t)p.width * p.height * 4); free(p.rgba); }
    free(b);
    return 0;
  }
  if (argc >= 8 && !strcmp(argv[1], "encode")) {
    uint8_t *px = slurp(argv[2], &len), *out = NULL;
    size_t out_len = 0;
    wb_picture p;
    char why[200] = "";
    wb_outcome r;
    p.width = (uint32_t)atol(argv[3]);
    p.height = (uint32_t)atol(argv[4]);
    p.rgba = px;
    r = wbp_encode(NULL, &p, !strcmp(argv[5], "png") ? WB_PICTURE_PNG : WB_PICTURE_JPEG, atoi(argv[6]), &out,
                   &out_len, why, sizeof why);
    printf("E %d %zu %s\n", (int)r, out_len, r == WB_DONE ? "" : why);
    if (r == WB_DONE) { spit(argv[7], out, out_len); free(out); }
    else if (out != NULL) { printf("BAD bytes with a refusal\n"); return 3; }
    free(px);
    return 0;
  }
  if (argc >= 5 && !strcmp(argv[1], "fuzz")) {
    uint8_t *b = slurp(argv[2], &len), *m;
    tally t = {0, 0, 0};
    unsigned rounds = 0;
    clock_t stop = clock() + (clock_t)((double)atol(argv[4]) * CLOCKS_PER_SEC / 1000.0);
    rng_state = 0x9E3779B97F4A7C15ull ^ (uint64_t)atol(argv[3]);
    m = malloc(len + 64);
    while (clock() < stop) {
      size_t n = len, k, edits = 1 + rnd() % 6;
      memcpy(m, b, len);
      for (k = 0; k < edits; k++) {
        uint32_t what = rnd() % 6;
        size_t at = rnd() % (n ? n : 1);
        if (what == 0) m[at] ^= (uint8_t)(1u << (rnd() % 8));
        else if (what == 1) m[at] = (uint8_t)rnd();
        else if (what == 2) m[at] = (rnd() & 1) ? 0xff : 0x00;
        else if (what == 3 && n > 16) n = at + 1 > 16 ? at + 1 : 16; /* truncate */
        else if (what == 4 && at + 8 < n) memset(m + at, (int)(rnd() & 0xff), 4);
        else if (at + 24 < n) memmove(m + at + 8, m + at, 16); /* a repeated stretch */
      }
      one(m, n, (rounds % 3) == 0 ? 0 : (uint32_t)(1 + rnd() % 40), &t);
      rounds++;
    }
    printf("Z %u %u %u %u\n", rounds, t.done, t.failed, t.large);
    free(m);
    free(b);
    return 0;
  }
  if (argc >= 3 && !strcmp(argv[1], "prefixes")) {
    uint8_t *b = slurp(argv[2], &len);
    tally t = {0, 0, 0};
    size_t n;
    for (n = 0; n <= len; n++) one(b, n, 0, &t); /* a prefix of every length, the empty one too */
    printf("P %zu %u %u %u\n", len + 1, t.done, t.failed, t.large);
    free(b);
    return 0;
  }
  if (argc >= 5 && !strcmp(argv[1], "chain")) {
    uint8_t *b = slurp(argv[2], &len), *png = NULL;
    size_t png_len = 0;
    wb_picture p, q;
    char why[200] = "";
    wb_outcome r = wbp_decode(NULL, b, len, (uint32_t)atol(argv[3]), &p, why, sizeof why);
    printf("C %d", (int)r);
    if (r == WB_DONE) {
      r = wbp_encode(NULL, &p, WB_PICTURE_PNG, 90, &png, &png_len, why, sizeof why);
      printf(" %d", (int)r);
      if (r == WB_DONE) {
        r = wbp_decode(NULL, png, png_len, 0, &q, why, sizeof why);
        printf(" %d same=%d %ux%u", (int)r,
               r == WB_DONE && q.width == p.width && q.height == p.height &&
                   memcmp(q.rgba, p.rgba, (size_t)p.width * p.height * 4) == 0,
               p.width, p.height);
        if (r == WB_DONE) free(q.rgba);
        free(png);
      }
      spit(argv[4], p.rgba, (size_t)p.width * p.height * 4);
      free(p.rgba);
    }
    printf("\n");
    free(b);
    return 0;
  }
  return 1;
}
"#;

/// A flavor of the driver: plain `-O1`, or the sanitizers.
#[derive(Clone, Copy)]
enum Flavor {
    Plain,
    Sanitized,
}

impl Flavor {
    fn flags(self) -> &'static [&'static str] {
        match self {
            Flavor::Plain => &["-O1"],
            Flavor::Sanitized => &[
                "-O1",
                "-g",
                "-fsanitize=address,undefined",
                "-fno-sanitize-recover=undefined",
            ],
        }
    }
}

/// The driver built with clang (the vendored files are compiled once each, lax; the platform file and the
/// driver strict). `None` when the machine has no clang.
fn driver(flavor: Flavor) -> Option<PathBuf> {
    static PLAIN: OnceLock<Option<PathBuf>> = OnceLock::new();
    static SAN: OnceLock<Option<PathBuf>> = OnceLock::new();
    let cell = match flavor {
        Flavor::Plain => &PLAIN,
        Flavor::Sanitized => &SAN,
    };
    cell.get_or_init(|| {
        let (_, exe) = compilers().into_iter().find(|(n, _)| *n == "clang")?;
        let dir = scratch("pictures");
        let driver_c = dir.join("driver.c");
        std::fs::write(&driver_c, DRIVER_C).expect("write");
        let c = c_dir();
        let flags = flavor.flags();
        let mut objects = Vec::new();
        for (file, strict) in [
            ("platform_pictures_wuffs.c", false),
            ("platform_pictures_stb.c", false),
            ("platform_pictures.c", true),
        ] {
            let obj = dir.join(format!("{file}.o"));
            let mut with = flags.to_vec();
            if strict {
                with.extend(["-Wall", "-Wextra", "-Werror", "-pedantic"]);
            }
            let out = crate::cc::object(&exe, &c.join(file), &with, &obj);
            assert!(
                out.status.success() && (!strict || out.stderr.is_empty()),
                "{file}:\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
            objects.push(obj);
        }
        let exe_path = dir.join("driver");
        let dir_s = c.to_str().expect("utf-8");
        let mut link = vec![
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-I",
            dir_s,
            "-o",
            exe_path.to_str().expect("utf-8"),
        ];
        link.extend(flags);
        let objs: Vec<&str> = objects.iter().map(|o| o.to_str().expect("utf-8")).collect();
        let out = Command::new(&exe)
            .args(&link)
            .arg(&driver_c)
            .args(&objs)
            .arg("-lm")
            .output()
            .expect("clang");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        Some(exe_path)
    })
    .clone()
}

fn run(driver: &Path, args: &[&str]) -> String {
    let out = Command::new(driver).args(args).output().expect("runs");
    assert!(
        out.status.success(),
        "the driver ended {:?} on {args:?}:\n{}{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf-8")
}

/// What the C decode answered.
#[derive(Debug)]
struct Decoded {
    outcome: u32,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    why: String,
}

const DONE: u32 = 0;
const TOO_LARGE: u32 = 3;
const FAILED: u32 = 4;

fn c_decode(d: &Path, bytes: &[u8], fit: u32) -> Decoded {
    let dir = scratch("pictures-io");
    let (input, output) = (dir.join("in"), dir.join("out"));
    std::fs::write(&input, bytes).expect("write");
    let said = run(
        d,
        &[
            "decode",
            input.to_str().expect("utf-8"),
            &fit.to_string(),
            output.to_str().expect("utf-8"),
        ],
    );
    let mut w = said.trim().splitn(5, ' ');
    assert_eq!(w.next(), Some("D"), "{said}");
    let mut num = || w.next().expect("field").parse::<u32>().expect("number");
    let (outcome, width, height) = (num(), num(), num());
    let why = w.next().unwrap_or("").to_string();
    let rgba = if outcome == DONE {
        std::fs::read(&output).expect("pixels")
    } else {
        Vec::new()
    };
    Decoded {
        outcome,
        width,
        height,
        rgba,
        why,
    }
}

fn c_encode(d: &Path, p: &Picture, format: PictureFormat, quality: u32) -> Result<Vec<u8>, (u32, String)> {
    let dir = scratch("pictures-io");
    let (input, output) = (dir.join("rgba"), dir.join("file"));
    std::fs::write(&input, &p.rgba).expect("write");
    let said = run(
        d,
        &[
            "encode",
            input.to_str().expect("utf-8"),
            &p.width.to_string(),
            &p.height.to_string(),
            format.word(),
            &quality.to_string(),
            output.to_str().expect("utf-8"),
        ],
    );
    let mut w = said.trim().splitn(4, ' ');
    assert_eq!(w.next(), Some("E"), "{said}");
    let outcome: u32 = w.next().expect("outcome").parse().expect("number");
    w.next();
    if outcome == DONE {
        Ok(std::fs::read(&output).expect("bytes"))
    } else {
        Err((outcome, w.next().unwrap_or("").to_string()))
    }
}

// ---- pictures to feed it ----

/// A picture with smooth ramps, a hard edge, noise-ish detail and a varying alpha.
pub(crate) fn busy(w: u32, h: u32) -> Picture {
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let edge = if (x / 7 + y / 5) % 2 == 0 { 40 } else { 215 };
            rgba.extend_from_slice(&[
                (x * 255 / w.max(1)) as u8,
                (y * 255 / h.max(1)) as u8,
                ((x * 31 + y * 17) % 251) as u8 / 2 + edge / 2,
                (255 - (x * y) % 200) as u8,
            ]);
        }
    }
    Picture {
        width: w,
        height: h,
        rgba,
    }
}

pub(crate) fn opaque(mut p: Picture) -> Picture {
    for px in p.rgba.chunks_mut(4) {
        px[3] = 255;
    }
    p
}

fn rgb_of(p: &Picture) -> Vec<u8> {
    p.rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect()
}

pub(crate) fn jpeg(p: &Picture, quality: u8, progressive: bool, sampling: jpeg_encoder::SamplingFactor) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut out, quality);
    e.set_progressive(progressive);
    e.set_sampling_factor(sampling);
    e.encode(
        &rgb_of(p),
        p.width as u16,
        p.height as u16,
        jpeg_encoder::ColorType::Rgb,
    )
    .expect("encodes");
    out
}

pub(crate) fn png(p: &Picture) -> Vec<u8> {
    oracle::Codecs.encode(p, PictureFormat::Png, 90).expect("png")
}

/// `file` with an EXIF block saying `orientation` right after the start-of-image marker.
fn with_orientation(file: &[u8], orientation: u8, big_endian: bool) -> Vec<u8> {
    let mut tiff = Vec::new();
    let u16b = |v: u16| if big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
    let u32b = |v: u32| if big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
    tiff.extend_from_slice(if big_endian { b"MM" } else { b"II" });
    tiff.extend_from_slice(&u16b(42));
    tiff.extend_from_slice(&u32b(8));
    tiff.extend_from_slice(&u16b(1));
    tiff.extend_from_slice(&u16b(0x0112));
    tiff.extend_from_slice(&u16b(3));
    tiff.extend_from_slice(&u32b(1));
    tiff.extend_from_slice(&u16b(u16::from(orientation)));
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&u32b(0));
    let mut seg = b"Exif\0\0".to_vec();
    seg.extend_from_slice(&tiff);
    let mut out = file[..2].to_vec();
    out.extend_from_slice(&[0xff, 0xe1]);
    out.extend_from_slice(&((seg.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&seg);
    out.extend_from_slice(&file[2..]);
    out
}

/// How far two pictures of one size are apart: the largest channel difference and the mean.
fn distance(a: &[u8], b: &[u8]) -> (u32, f64) {
    assert_eq!(a.len(), b.len());
    let mut worst = 0;
    let mut sum = 0u64;
    for (x, y) in a.iter().zip(b) {
        let d = u32::from(x.abs_diff(*y));
        worst = worst.max(d);
        sum += u64::from(d);
    }
    (worst, sum as f64 / a.len().max(1) as f64)
}

/// The colors of fully clear pixels are invisible and the two decoders keep different ones (a `tRNS` key pixel is
/// 0 0 0 0 in Wuffs and its own gray with alpha 0 in the `png` crate): compare them as black.
fn clear_is_black(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks(4)
        .flat_map(|p| {
            if p[3] == 0 {
                [0, 0, 0, 0]
            } else {
                [p[0], p[1], p[2], p[3]]
            }
        })
        .collect()
}

macro_rules! need_clang {
    ($flavor:expr) => {
        match driver($flavor) {
            Some(d) => d,
            None => {
                eprintln!("no clang: skipped");
                return;
            }
        }
    };
}

// ---- decode against the oracle ----

#[test]
fn every_png_fixture_decodes_to_the_oracles_pixels() {
    let d = need_clang!(Flavor::Plain);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/png/fixtures");
    let mut seen = 0;
    for e in std::fs::read_dir(dir).expect("fixtures") {
        let path = e.expect("entry").path();
        if path.extension().is_none_or(|x| x != "png") {
            continue;
        }
        let bytes = std::fs::read(&path).expect("read");
        let want = oracle::Codecs.decode(&bytes, 0);
        let got = c_decode(&d, &bytes, 0);
        let name = path.file_name().expect("name").to_string_lossy().to_string();
        match want {
            Ok(w) => {
                assert_eq!(got.outcome, DONE, "{name}: {}", got.why);
                assert_eq!((got.width, got.height), (w.width, w.height), "{name}");
                assert_eq!(clear_is_black(&got.rgba), clear_is_black(&w.rgba), "{name}: pixels");
            }
            Err(_) => assert_ne!(got.outcome, DONE, "{name}: the oracle refuses it"),
        }
        seen += 1;
    }
    assert!(seen >= 25, "{seen} png fixtures");
}

#[test]
fn a_png_of_every_shape_decodes_exactly_and_fit_and_alpha_follow_the_oracle() {
    let d = need_clang!(Flavor::Plain);
    for (w, h) in [(1, 1), (3, 2), (17, 9), (64, 48), (130, 7), (7, 130)] {
        let p = busy(w, h);
        let bytes = png(&p);
        for fit in [0, 1, 2, 5, 16, 64, 1000] {
            let want = oracle::Codecs.decode(&bytes, fit).expect("oracle");
            let got = c_decode(&d, &bytes, fit);
            assert_eq!(got.outcome, DONE, "{w}x{h} fit {fit}: {}", got.why);
            assert_eq!((got.width, got.height), (want.width, want.height), "{w}x{h} fit {fit}");
            assert_eq!(got.rgba, want.rgba, "{w}x{h} fit {fit}: pixels");
        }
    }
}

#[test]
fn a_jpeg_decodes_close_to_the_oracle_in_every_flavor_and_orientation() {
    let d = need_clang!(Flavor::Plain);
    let mut worst = (0, 0.0f64);
    for (w, h) in [(16, 16), (33, 17), (80, 60), (7, 41)] {
        let p = opaque(busy(w, h));
        let cases = [
            (92, false, jpeg_encoder::SamplingFactor::R_4_4_4),
            (75, false, jpeg_encoder::SamplingFactor::R_4_2_0),
            (60, true, jpeg_encoder::SamplingFactor::R_4_2_0),
            (95, true, jpeg_encoder::SamplingFactor::R_4_4_4),
            (80, false, jpeg_encoder::SamplingFactor::R_4_2_2),
        ];
        for (q, progressive, sampling) in cases {
            let bytes = jpeg(&p, q, progressive, sampling);
            for fit in [0, 20] {
                let want = oracle::Codecs.decode(&bytes, fit).expect("oracle");
                let got = c_decode(&d, &bytes, fit);
                let tag = format!("{w}x{h} q{q} prog={progressive} {sampling:?} fit {fit}");
                assert_eq!(got.outcome, DONE, "{tag}: {}", got.why);
                assert_eq!((got.width, got.height), (want.width, want.height), "{tag}");
                let (max, mean) = distance(&got.rgba, &want.rgba);
                eprintln!("{tag}: max {max} mean {mean:.3}");
                worst = (worst.0.max(max), worst.1.max(mean));
                // two correct JPEG decoders round their IDCT and chroma upsampling differently
                assert!(max <= 24 && mean < 2.5, "{tag}: max {max} mean {mean:.3}");
            }
        }
    }
    eprintln!("worst over all: max {} mean {:.3}", worst.0, worst.1);
    // the alpha of a JPEG is 255 everywhere
    let got = c_decode(
        &d,
        &jpeg(&opaque(busy(9, 9)), 90, false, jpeg_encoder::SamplingFactor::R_4_4_4),
        0,
    );
    assert!(got.rgba.chunks(4).all(|px| px[3] == 255));
}

#[test]
fn each_exif_orientation_turns_a_jpeg_as_the_oracle_does() {
    let d = need_clang!(Flavor::Plain);
    let p = opaque(busy(40, 24));
    let base = jpeg(&p, 90, false, jpeg_encoder::SamplingFactor::R_4_4_4);
    for orientation in 1..=8u8 {
        for big_endian in [false, true] {
            let bytes = with_orientation(&base, orientation, big_endian);
            for fit in [0, 16] {
                let want = oracle::Codecs.decode(&bytes, fit).expect("oracle");
                let got = c_decode(&d, &bytes, fit);
                let tag = format!("orientation {orientation} be={big_endian} fit {fit}");
                assert_eq!(got.outcome, DONE, "{tag}: {}", got.why);
                assert_eq!((got.width, got.height), (want.width, want.height), "{tag}");
                let (max, mean) = distance(&got.rgba, &want.rgba);
                assert!(max <= 24 && mean < 2.5, "{tag}: max {max} mean {mean:.3}");
            }
        }
    }
    // 5 to 8 stand the picture on its side
    let on_side = c_decode(&d, &with_orientation(&base, 6, false), 0);
    assert_eq!((on_side.width, on_side.height), (24, 40));
}

#[test]
fn bytes_that_are_no_picture_are_failed_with_a_reason() {
    let d = need_clang!(Flavor::Plain);
    for (name, bytes) in [
        ("empty", Vec::new()),
        ("text", b"hello, this is not a picture at all".to_vec()),
        (
            "gif",
            b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;".to_vec(),
        ),
        ("png magic only", b"\x89PNG\r\n\x1a\n".to_vec()),
        ("jpeg magic only", b"\xff\xd8\xff".to_vec()),
    ] {
        let want = oracle::Codecs.decode(&bytes, 0);
        let got = c_decode(&d, &bytes, 0);
        assert!(matches!(want, Err(PictureError::Failed(_))), "{name}");
        assert_eq!(got.outcome, FAILED, "{name}");
        assert!(!got.why.is_empty(), "{name}");
    }
}

// ---- the caps ----

/// A PNG whose header (and nothing else) says `w` by `h`: a decoder that trusts it would allocate.
fn png_header_only(w: u32, h: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        let mut crc = 0xffff_ffffu32;
        for b in &body {
            crc ^= u32::from(*b);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        out.extend_from_slice(&(!crc).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    // Wuffs reports the size once it has met the first IDAT
    chunk(b"IDAT", &[0x78, 0x01]);
    out
}

#[test]
fn a_picture_past_the_pixel_limit_is_too_large_from_its_header_alone() {
    let d = need_clang!(Flavor::Plain);
    for (w, h, fit) in [
        (8193, 8192, 0),
        (8193, 8192, 100),
        (0xff_ffff, 0xff_ffff, 0),
        (40_000, 40_000, 64),
    ] {
        let got = c_decode(&d, &png_header_only(w, h), fit);
        assert_eq!(got.outcome, TOO_LARGE, "{w}x{h} fit {fit}: {}", got.why);
    }
    // exactly the limit passes the size check (and fails for want of data, not size)
    let got = c_decode(&d, &png_header_only(8192, 8192), 64);
    assert_eq!(got.outcome, FAILED, "{}", got.why);
}

/// A 6000 by 6000 PNG of one color: 36 megapixels, 144 MB of pixels, 144 KB of file.
pub(crate) fn big_png() -> Vec<u8> {
    let (w, h) = (6000u32, 6000u32);
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut wr = e.write_header().expect("header");
    wr.write_image_data(&vec![0x40u8; w as usize * h as usize * 4])
        .expect("data");
    wr.finish().expect("finish");
    out
}

#[test]
fn a_decode_answer_past_128_mib_is_too_large_and_one_that_fit_shrinks_is_done() {
    let d = need_clang!(Flavor::Plain);
    let bytes = big_png();
    // 6000 * 6000 * 4 = 144,000,000 bytes: past the blob cap of 134,217,728, as wb's `Outcome::decoded` judges it
    let got = c_decode(&d, &bytes, 0);
    assert_eq!(got.outcome, TOO_LARGE);
    // asked for a smaller one, the same file is fine
    let got = c_decode(&d, &bytes, 600);
    assert_eq!(got.outcome, DONE, "{}", got.why);
    assert_eq!((got.width, got.height), (600, 600));
    assert!(got.rgba.chunks(4).all(|p| p == [0x40; 4]));
}

#[test]
fn encode_past_the_pixel_limit_or_with_the_wrong_size_is_refused() {
    let d = need_clang!(Flavor::Plain);
    // a picture whose sides pass the limit without a byte behind them: the driver reads `rgba` only if it is let
    let p = Picture {
        width: 8193,
        height: 8192,
        rgba: vec![0; 16],
    };
    assert_eq!(
        c_encode(&d, &p, PictureFormat::Png, 90).expect_err("too large").0,
        TOO_LARGE
    );
    let tall = Picture {
        width: 1,
        height: 70_000,
        rgba: vec![0; 16],
    };
    assert_eq!(
        c_encode(&d, &tall, PictureFormat::Jpeg, 90).expect_err("too large").0,
        TOO_LARGE
    );
    let none = Picture {
        width: 0,
        height: 5,
        rgba: vec![0; 4],
    };
    assert_eq!(
        c_encode(&d, &none, PictureFormat::Png, 90).expect_err("failed").0,
        FAILED
    );
}

// ---- encode against the oracle ----

#[test]
fn an_encoded_png_decodes_to_the_same_pixels_in_the_oracle() {
    let d = need_clang!(Flavor::Plain);
    for (w, h) in [(1, 1), (2, 3), (31, 17), (200, 120)] {
        let p = busy(w, h);
        let bytes = c_encode(&d, &p, PictureFormat::Png, 90).expect("encodes");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let back = oracle::Codecs.decode(&bytes, 0).expect("the oracle reads it");
        assert_eq!((back.width, back.height), (w, h));
        assert_eq!(back.rgba, p.rgba, "{w}x{h}: lossless, alpha included");
        let theirs = oracle::Codecs
            .encode(&p, PictureFormat::Png, 90)
            .expect("oracle encodes");
        eprintln!("{w}x{h}: stb PNG {} bytes, the oracle's {}", bytes.len(), theirs.len());
    }
}

#[test]
fn an_encoded_jpeg_reads_back_near_the_picture_over_black() {
    let d = need_clang!(Flavor::Plain);
    let p = busy(64, 40);
    let over_black: Vec<u8> = p
        .rgba
        .chunks(4)
        .flat_map(|c| {
            let f = |v: u8| ((u16::from(v) * u16::from(c[3]) + 127) / 255) as u8;
            [f(c[0]), f(c[1]), f(c[2]), 255]
        })
        .collect();
    let mut sizes = Vec::new();
    for quality in [30, 75, 100] {
        let bytes = c_encode(&d, &p, PictureFormat::Jpeg, quality).expect("encodes");
        assert!(bytes.starts_with(b"\xff\xd8\xff"));
        let back = oracle::Codecs.decode(&bytes, 0).expect("the oracle reads it");
        assert_eq!((back.width, back.height), (64, 40));
        let (max, mean) = distance(&back.rgba, &over_black);
        eprintln!("q{quality}: {} bytes, max {max} mean {mean:.2}", bytes.len());
        sizes.push(bytes.len());
        // and the oracle's JPEG of the same picture is no further from it than ours by a wide margin
        let theirs = oracle::Codecs
            .encode(&p, PictureFormat::Jpeg, quality as u8)
            .expect("oracle");
        let theirs_back = oracle::Codecs.decode(&theirs, 0).expect("reads");
        let (_, their_mean) = distance(&theirs_back.rgba, &over_black);
        eprintln!("   the oracle's: {} bytes, mean {their_mean:.2}", theirs.len());
        assert!(
            mean < their_mean * 2.0 + 3.0,
            "q{quality}: mean {mean} against the oracle's {their_mean}"
        );
    }
    assert!(
        sizes[0] < sizes[1] && sizes[1] < sizes[2],
        "quality moves the size: {sizes:?}"
    );
    // our own decoder reads our own JPEG back too
    let bytes = c_encode(&d, &p, PictureFormat::Jpeg, 90).expect("encodes");
    let got = c_decode(&d, &bytes, 0);
    assert_eq!((got.outcome, got.width, got.height), (DONE, 64, 40), "{}", got.why);
}

/// A non-game Program that exercises a picture: a thumbnail maker (a file in, a 64-pixel PNG out).
pub const THUMBNAIL: &str = r#"
use host { File, Blob, Picture, Decode, Decoded, Encode, Encoded, PictureFormat, Save, Saved }
use view { Node, View, el, text, pick }

pub builder Thumbnail {}

record State { name: String = "", said: String = "" }

pub language Thumbnail {
  fn clock(p: Thumbnail) -> Clock { return .frame }
  fn init(p: Thumbnail) -> State { return State() }
  fn step(st: inout State, p: Thumbnail,
    source: [File last 1],
    decodes: inout [Decode max 1], decoded: [Decoded max 4],
    encodes: inout [Encode max 1], encoded: [Encoded max 1],
    saves: inout [Save max 1], saved: [Saved max 1]) {
    for f in source {
      st.name = f.name
      decodes.push(Decode(blob: f.blob, fit: 64))
    }
    for d in decoded {
      match d {
        .done(request, picture) => { encodes.push(Encode(picture: picture, format: .png, quality: 90)) }
        .refused(request, why) => { st.said = "too large" }
        .failed(request, why) => { st.said = "not a picture: {why}" }
      }
    }
    for e in encoded {
      match e {
        .done(request, bytes) => { saves.push(Save(name: "thumbnail.png", media: "image/png", bytes: bytes)) }
        .refused(request, why) => { st.said = "too large to write" }
        .failed(request, why) => { st.said = "not written: {why}" }
      }
    }
    for s in saved {
      match s {
        .done(request) => { st.said = "saved" }
        .refused(request, why) => { st.said = "not saved" }
        .failed(request, why) => { st.said = "not saved: {why}" }
      }
    }
  }

}

pub ui Thumbnail {
  page = .pane(view: studio)

  /// Choose a picture
  control source = .file(accept: [".jpg", ".jpeg", ".png"])

  /// Thumbnail maker
  fn studio(st: State, p: Thumbnail, v: View) -> Node {
    return el(.div, .(), [el(.button, .(on: pick(source)), [text("Choose a picture")]), text(st.said)])
  }

  preview empty() -> (State, Thumbnail) {
    return (State(), Thumbnail())
  }
}

pub let thumb = Thumbnail()
"#;

/// What the run does for the thumbnail Program's requests, by hand through the slots: decode to 64 pixels, encode a
/// PNG, read it back. (The run's own Decode and Encode calls are the host leaf's; its header is `header.rs`'s test.)
#[test]
fn a_thumbnail_chain_through_the_slots_keeps_every_pixel_of_the_small_picture() {
    let d = need_clang!(Flavor::Plain);
    let big = png(&busy(300, 200));
    let dir = scratch("pictures-chain");
    let (input, output) = (dir.join("in.png"), dir.join("out"));
    std::fs::write(&input, &big).expect("write");
    let said = run(
        &d,
        &[
            "chain",
            input.to_str().expect("utf-8"),
            "64",
            output.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(said.trim(), "C 0 0 0 same=1 64x43", "{said}");
    let want = oracle::Codecs.decode(&big, 64).expect("oracle");
    assert_eq!(std::fs::read(&output).expect("pixels"), want.rgba);
}

// ---- hostile files ----

/// Fuzzes the seed files under the sanitizers: every prefix of each, then `ms` of mutations per seed and per random
/// stream. The default test is short (the sanitized build is most of its time); the prerelease one runs for minutes.
fn hostile_seeds(ms: &str) {
    let d = need_clang!(Flavor::Sanitized);
    let dir = scratch("pictures-fuzz");
    let p = opaque(busy(24, 16));
    let seeds: Vec<(&str, Vec<u8>)> = vec![
        ("png", png(&busy(24, 16))),
        ("jpeg", jpeg(&p, 80, false, jpeg_encoder::SamplingFactor::R_4_2_0)),
        ("progressive", jpeg(&p, 70, true, jpeg_encoder::SamplingFactor::R_4_2_0)),
        (
            "exif",
            with_orientation(&jpeg(&p, 85, false, jpeg_encoder::SamplingFactor::R_4_4_4), 6, false),
        ),
    ];
    for (name, bytes) in &seeds {
        let path = dir.join(name);
        std::fs::write(&path, bytes).expect("write");
        let path = path.to_str().expect("utf-8");
        let said = run(&d, &["prefixes", path]);
        eprintln!("{name}: {}", said.trim());
        assert!(said.starts_with("P "), "{said}");
    }
    // each file has `ms` of its own, so they run side by side
    let runs: Vec<(&str, &str)> = seeds.iter().flat_map(|(n, _)| [(*n, "1"), (*n, "2")]).collect();
    split(runs.len() as u64, 8, |r| {
        for (name, seed) in &runs[r.start as usize..r.end as usize] {
            let path = dir.join(name);
            let said = run(&d, &["fuzz", path.to_str().expect("utf-8"), seed, ms]);
            eprintln!("{name} seed {seed}: {}", said.trim());
            assert!(said.starts_with("Z "), "{said}");
        }
    });
}

fn hostile_fixtures(ms: &str) {
    let d = need_clang!(Flavor::Sanitized);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/png/fixtures");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("fixtures")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    files.sort();
    split(files.len() as u64, 6, |r| {
        for f in &files[r.start as usize..r.end as usize] {
            let said = run(&d, &["fuzz", f.to_str().expect("utf-8"), "7", ms]);
            assert!(said.starts_with("Z "), "{said}");
        }
    });
}

#[test]
fn hostile_and_truncated_files_never_crash_under_the_sanitizers() {
    hostile_seeds("150");
}

#[test]
fn every_png_fixture_survives_the_fuzzer_under_the_sanitizers() {
    hostile_fixtures("25");
}

#[test]
#[ignore = "prerelease"]
fn hostile_files_for_minutes_under_the_sanitizers() {
    hostile_seeds("8000");
    hostile_fixtures("1500");
}

// ---- a build with no pictures ----

/// A Program with no picture request exports and builds with none of the vendored files (nor
/// platform_pictures.*) beside it, and its object refers to no codec symbol.
#[test]
fn a_program_with_no_picture_builds_without_the_vendored_files() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("no C compiler: skipped");
        return;
    };
    let mut fix = Fixture::example_program("lens-bench", "lens-bench.bench", Some("stage"));
    let s = session(fix.ck, &mut fix.eval, &fix.program, Budgets::Keep).expect("exports");
    assert!(
        !s.header.text.contains("Decode"),
        "a Program without pictures names none"
    );
    let dir = scratch("pictures-none");
    let put = |name: &str, text: &str| std::fs::write(dir.join(name), text).expect("write");
    put("wb.h", bench_export::header::WB_H);
    put(&format!("{}.h", s.header.prefix), &s.header.text);
    put(&format!("{}.c", s.header.prefix), &s.c);
    put("bench_math.h", bench_c::MATH_H);
    put("bench_math.c", bench_c::MATH_C);
    let p = &s.header.prefix;
    put(
        "main.c",
        &format!(
            "#include \"{p}.h\"\n#include <stdlib.h>\nint main(void) {{ void *b = calloc(1, 1 << 22); {p}_run *r = 0; wb_host h = {{0}}; \
             wb_status st = {p}_open(b, 1 << 22, &h, 0, &r); if (r) {p}_close(r); free(b); return st == WB_OK ? 0 : 1; }}\n"
        ),
    );
    // only what this folder holds: no vendor/, no platform_pictures.*
    assert!(!dir.join("vendor").exists() && !dir.join("platform_pictures.c").exists());
    let exe_path = dir.join("tool");
    let mut sources = vec![dir.join("main.c"), dir.join(format!("{p}.c")), c_dir().join("hash.c")];
    if !s.math.is_empty() {
        sources.push(dir.join("bench_math.c"));
    }
    let refs: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    compile(&exe, &refs, &exe_path, &["-I", dir.to_str().expect("utf-8"), "-lm"]).expect("builds");
    assert!(Command::new(&exe_path).status().expect("runs").success());
    let nm = Command::new("nm").arg(&exe_path).output().expect("nm");
    let symbols = String::from_utf8_lossy(&nm.stdout);
    for word in ["wbp_", "wuffs", "stbi"] {
        assert!(
            !symbols.contains(word),
            "a symbol of {word} in a build with no pictures"
        );
    }
}
