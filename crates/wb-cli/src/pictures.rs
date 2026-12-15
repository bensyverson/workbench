//! `wb`'s picture codecs (bench/HOST.md `[host.decode]`): PNG and JPEG both ways, for `Decode` and `Encode` where there
//! is no browser. A camera's EXIF orientation is applied, as a browser applies it; color profiles are not.

use std::io::Cursor;
use wb_host::{MOST_PIXELS, Picture, PictureCodecs, PictureError, PictureFormat, fitted};
use wb_run::blobs::decode_too_large;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_MAGIC: &[u8] = b"\xff\xd8\xff";

pub struct Codecs;

impl PictureCodecs for Codecs {
    fn decode(&self, bytes: &[u8], fit: u32) -> Result<Picture, PictureError> {
        guarded(|| decoded(bytes, fit))
    }

    fn encode(&self, picture: &Picture, format: PictureFormat, quality: u8) -> Result<Vec<u8>, PictureError> {
        guarded(|| match format {
            PictureFormat::Png => encode_png(picture),
            PictureFormat::Jpeg => encode_jpeg(picture, quality),
        })
    }
}

/// What `work` gives, or a failure where a codec panics: a file made to break a decoder must not end `wb`.
fn guarded<T>(work: impl FnOnce() -> Result<T, PictureError>) -> Result<T, PictureError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| {
        Err(PictureError::Failed(
            "the picture's codec could not read or write it".to_string(),
        ))
    })
}

fn decoded(bytes: &[u8], fit: u32) -> Result<Picture, PictureError> {
    if bytes.starts_with(PNG_MAGIC) {
        Ok(scaled(decode_png(bytes, fit)?, fit))
    } else if bytes.starts_with(JPEG_MAGIC) {
        let (picture, orientation) = decode_jpeg(bytes, fit)?;
        Ok(oriented(scaled(picture, fit), orientation))
    } else {
        Err(PictureError::Failed(
            "not a PNG or JPEG: headless `wb run` reads no other picture".to_string(),
        ))
    }
}

/// Refused before the pixels are allocated: a source, or an answer at `fit`, that is too large (`[host.blob-cap]`).
fn small_enough(width: usize, height: usize, fit: u32) -> Result<(), PictureError> {
    let side = |n: usize| u32::try_from(n).map_err(|_| PictureError::TooLarge);
    if decode_too_large(side(width)?, side(height)?, fit) {
        return Err(PictureError::TooLarge);
    }
    Ok(())
}

fn unreadable(kind: &str, why: impl std::fmt::Debug) -> PictureError {
    PictureError::Failed(format!("not a readable {kind}: {why:?}"))
}

fn decode_png(bytes: &[u8], fit: u32) -> Result<Picture, PictureError> {
    let bad = |e: png::DecodingError| unreadable("PNG", e);
    // the size limits are checked from the header, before a frame is allocated
    let limits = png::Limits {
        bytes: MOST_PIXELS as usize * 8,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    let header = decoder.read_header_info().map_err(bad)?;
    small_enough(header.width as usize, header.height as usize, fit)?;
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = reader.output_buffer_size().ok_or(PictureError::TooLarge)?;
    let mut data = vec![0; size];
    let info = reader.next_frame(&mut data).map_err(bad)?;
    data.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Indexed => return Err(unreadable("PNG", "a palette with no colors")),
    };
    Ok(Picture {
        width: info.width,
        height: info.height,
        rgba,
    })
}

/// The picture as stored, and the EXIF orientation (1 to 8) it is to be shown by.
fn decode_jpeg(bytes: &[u8], fit: u32) -> Result<(Picture, u16), PictureError> {
    let bad = |e: zune_jpeg::errors::DecodeErrors| unreadable("JPEG", e);
    let options = DecoderOptions::default()
        .set_max_width(usize::from(u16::MAX))
        .set_max_height(usize::from(u16::MAX))
        // never RGBA: zune-jpeg writes a CMYK or YCCK picture's four-byte pixels three bytes at a time
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder.decode_headers().map_err(bad)?;
    let (width, height) = decoder.dimensions().ok_or_else(|| unreadable("JPEG", "no size"))?;
    small_enough(width, height, fit)?;
    let rgb = decoder.decode().map_err(bad)?;
    if rgb.len() != width * height * 3 {
        return Err(unreadable("JPEG", "a color space `wb` does not read"));
    }
    let rgba = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect();
    let orientation = decoder.exif().and_then(|tiff| orientation_of(tiff)).unwrap_or(1);
    let picture = Picture {
        width: width as u32,
        height: height as u32,
        rgba,
    };
    Ok((picture, orientation))
}

/// The `Orientation` tag (0x0112) of an EXIF block's first directory, `tiff` starting at its byte order mark.
fn orientation_of(tiff: &[u8]) -> Option<u16> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |at: usize| {
        let b: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |at: usize| {
        let b: [u8; 4] = tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let directory = u32_at(4)? as usize;
    let entries = u16_at(directory)?;
    (0..usize::from(entries))
        .filter_map(|i| directory.checked_add(2 + i * 12))
        .find(|&at| u16_at(at) == Some(0x0112))
        .and_then(|at| u16_at(at + 8))
}

/// `picture` turned and mirrored so that it is the way up its EXIF `orientation` says.
fn oriented(picture: Picture, orientation: u16) -> Picture {
    if !(2..=8).contains(&orientation) {
        return picture;
    }
    let (w, h) = (picture.width as usize, picture.height as usize);
    // 5 to 8 stand the picture on its side
    let (width, height) = if orientation >= 5 { (h, w) } else { (w, h) };
    let mut rgba = Vec::with_capacity(picture.rgba.len());
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let at = (sy * w + sx) * 4;
            rgba.extend_from_slice(&picture.rgba[at..at + 4]);
        }
    }
    Picture {
        width: width as u32,
        height: height as u32,
        rgba,
    }
}

/// `picture` with its longer side at most `fit`: each pixel the average of the block it stands for, colors weighted by
/// their alpha.
fn scaled(picture: Picture, fit: u32) -> Picture {
    let (width, height) = fitted(picture.width, picture.height, fit);
    if (width, height) == (picture.width, picture.height) {
        return picture;
    }
    let (w, h) = (picture.width as usize, picture.height as usize);
    // the source columns or rows `i` of `n` stands for: never none
    let span = |i: usize, n: u32, of: usize| {
        let from = i * of / n as usize;
        from..((i + 1) * of / n as usize).max(from + 1)
    };
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height as usize {
        let rows = span(y, height, h);
        for x in 0..width as usize {
            let columns = span(x, width, w);
            let (mut color, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);
            for sy in rows.clone() {
                for sx in columns.clone() {
                    let p = &picture.rgba[(sy * w + sx) * 4..][..4];
                    let a = u64::from(p[3]);
                    for (sum, c) in color.iter_mut().zip(p) {
                        *sum += u64::from(*c) * a;
                    }
                    alpha += a;
                    count += 1;
                }
            }
            for sum in color {
                rgba.push((sum + alpha / 2).checked_div(alpha).unwrap_or(0) as u8);
            }
            rgba.push(((alpha + count / 2) / count) as u8);
        }
    }
    Picture { width, height, rgba }
}

fn encode_png(picture: &Picture) -> Result<Vec<u8>, PictureError> {
    let bad = |e: png::EncodingError| PictureError::Failed(format!("the PNG could not be written: {e}"));
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(bad)?;
    writer.write_image_data(&picture.rgba).map_err(bad)?;
    writer.finish().map_err(bad)?;
    Ok(out)
}

/// JPEG keeps no alpha: a clear pixel is written as over black, as a browser's canvas writes it.
fn encode_jpeg(picture: &Picture, quality: u8) -> Result<Vec<u8>, PictureError> {
    let side = |n: u32| u16::try_from(n).map_err(|_| PictureError::TooLarge);
    let (width, height) = (side(picture.width)?, side(picture.height)?);
    let over_black = |c: u8, a: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
    let rgb: Vec<u8> = picture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, a]| [over_black(r, a), over_black(g, a), over_black(b, a)])
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality)
        .encode(&rgb, width, height, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| PictureError::Failed(format!("the JPEG could not be written: {e}")))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3x2 picture whose reds number its pixels row by row: 0 1 2 / 3 4 5.
    fn numbered() -> Picture {
        Picture {
            width: 3,
            height: 2,
            rgba: (0..6).flat_map(|n| [n, 0, 0, 255]).collect(),
        }
    }

    #[test]
    fn each_exif_orientation_turns_the_picture_its_way() {
        let cases: [(u16, u32, [u8; 6]); 8] = [
            (1, 3, [0, 1, 2, 3, 4, 5]),
            (2, 3, [2, 1, 0, 5, 4, 3]),
            (3, 3, [5, 4, 3, 2, 1, 0]),
            (4, 3, [3, 4, 5, 0, 1, 2]),
            (5, 2, [0, 3, 1, 4, 2, 5]),
            (6, 2, [3, 0, 4, 1, 5, 2]),
            (7, 2, [5, 2, 4, 1, 3, 0]),
            (8, 2, [2, 5, 1, 4, 0, 3]),
        ];
        for (orientation, width, reds) in cases {
            let p = oriented(numbered(), orientation);
            assert_eq!(p.width, width, "{orientation}");
            let got: Vec<u8> = p.rgba.iter().step_by(4).copied().collect();
            assert_eq!(got, reds, "{orientation}");
        }
    }

    /// The `png` crate panics on a palette that is not whole triples; `wb` must answer.
    #[test]
    fn a_picture_file_that_panics_its_decoder_is_a_failure() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 21, 13);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Four);
        encoder.set_palette(vec![1u8; 4]);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0x12; 11 * 13]).unwrap();
        writer.finish().unwrap();
        let got = Codecs.decode(&bytes, 0);
        assert!(matches!(got, Err(PictureError::Failed(_))), "{got:?}");
    }

    #[test]
    fn a_four_channel_jpeg_is_opaque_and_one_color_where_it_is_flat() {
        for kind in [jpeg_encoder::ColorType::Cmyk, jpeg_encoder::ColorType::Ycck] {
            let mut bytes = Vec::new();
            jpeg_encoder::Encoder::new(&mut bytes, 100)
                .encode(&[200, 100, 50, 255].repeat(16 * 16), 16, 16, kind)
                .unwrap();
            let p = Codecs.decode(&bytes, 0).expect("decodes");
            let first = &p.rgba[..4];
            assert_eq!(first[3], 255, "{kind:?}: {first:?}");
            assert!(p.rgba.chunks(4).all(|px| px == first), "{kind:?}: {:?}", &p.rgba[..16]);
        }
    }

    /// A PNG claiming `width` x `height`, its data cut off after the header: a decoder that goes past the size check
    /// fails on it.
    fn header_only(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let encoder = png::Encoder::new(&mut bytes, width, height);
        let mut writer = encoder.write_header().unwrap();
        writer.write_chunk(png::chunk::IDAT, &[0x78, 0x01]).unwrap();
        drop(writer);
        bytes
    }

    #[test]
    fn an_answer_past_one_blob_is_too_large_from_the_header_alone() {
        let decode = |w, h, fit| Codecs.decode(&header_only(w, h), fit);
        assert_eq!(decode(8192, 4097, 0), Err(PictureError::TooLarge));
        // at one blob, and past it but shrunk by `fit`, the size is let through and the data is what fails
        for (w, h, fit) in [(8192, 4096, 0), (8192, 4097, 100)] {
            let got = decode(w, h, fit);
            assert!(
                matches!(got, Err(PictureError::Failed(_))),
                "{w}x{h} fit {fit}: {got:?}"
            );
        }
    }

    #[test]
    fn orientation_is_read_in_either_byte_order() {
        let le = b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x08\0\0\0";
        assert_eq!(orientation_of(le), Some(8));
        assert_eq!(orientation_of(&le[..11]), None);
        assert_eq!(orientation_of(b"II\x2a\0\xff\xff\xff\xff"), None);
    }

    #[test]
    fn scaling_down_averages_and_weighs_colors_by_alpha() {
        let two = Picture {
            width: 2,
            height: 1,
            rgba: vec![200, 100, 0, 255, 0, 0, 0, 0],
        };
        assert_eq!(scaled(two, 1).rgba, [200, 100, 0, 128]);
        let flat = Picture {
            width: 5,
            height: 3,
            rgba: [9, 8, 7, 255].repeat(15),
        };
        assert_eq!(scaled(flat, 2).rgba, [9, 8, 7, 255, 9, 8, 7, 255]);
    }
}
