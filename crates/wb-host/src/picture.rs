//! The host's picture call (bench/HOST.md `[host.decode]`): what a place that decodes and encodes pictures itself (headless
//! `wb run`) gives the session, and the two rules every place keeps, the size limit and the size a `fit` scales to. The
//! browser does the same work in `web/pictures.js`; this crate does no codec work.

/// The most pixels a picture may have, encoded or as a `Decode`'s source: past it the answer is `.tooLarge`. 64
/// megapixels of RGBA is 256 MB, which a decode holds a few times over. What a `Decode` answers is held to a blob's cap
/// besides (`wb_run::blobs::decode_too_large`).
pub const MOST_PIXELS: u64 = 1 << 26;

/// The file formats `Encode` writes (the `host` package's `PictureFormat`, in its order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFormat {
    Png,
    Jpeg,
}

impl PictureFormat {
    /// The `PictureFormat` member's name.
    pub fn word(self) -> &'static str {
        match self {
            PictureFormat::Png => "png",
            PictureFormat::Jpeg => "jpeg",
        }
    }

    pub fn parse(word: &str) -> Option<PictureFormat> {
        [PictureFormat::Png, PictureFormat::Jpeg]
            .into_iter()
            .find(|f| f.word() == word)
    }
}

/// Rows of pixels, top row first, four bytes a pixel (red, green, blue, alpha; not premultiplied).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Why a codec did not do it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureError {
    /// Past [`MOST_PIXELS`], or a picture that would not fit one blob.
    TooLarge,
    /// The bytes are no picture the place reads, or the attempt went wrong.
    Failed(String),
}

/// A place's own codecs. PNG and JPEG both ways, by the content of the bytes.
pub trait PictureCodecs {
    /// The picture in `bytes`, its longer side at most `fit` (0 keeps its size).
    fn decode(&self, bytes: &[u8], fit: u32) -> Result<Picture, PictureError>;

    /// The bytes of a file of `format`. `quality` (1 to 100) is read for JPEG alone, which keeps no alpha: a clear
    /// pixel is written as over black.
    fn encode(&self, picture: &Picture, format: PictureFormat, quality: u8) -> Result<Vec<u8>, PictureError>;
}

/// The width and height a PNG's or a JPEG's header claims, read without decoding anything.
/// `None` for any other format, and for a header that is cut short or not where the format puts it: the codec that
/// reads the file is the judge of those.
pub fn header_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if let Some(chunk) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") {
        // the first chunk: its length, its name, then the width and the height
        if chunk.get(4..8)? != b"IHDR" {
            return None;
        }
        let side = |at: usize| Some(u32::from_be_bytes(chunk.get(at..at + 4)?.try_into().ok()?));
        return Some((side(8)?, side(12)?));
    }
    let mut rest = bytes.strip_prefix(b"\xff\xd8")?;
    loop {
        let [0xff, marker, after @ ..] = rest else {
            return None;
        };
        match *marker {
            // a fill byte before a marker
            0xff => rest = &rest[1..],
            // markers that stand alone
            0x01 | 0xd0..=0xd8 => rest = after,
            // the image's data starts, or the file ends, with no frame header seen
            0xd9 | 0xda => return None,
            marker => {
                let length = usize::from(u16::from_be_bytes(after.get(..2)?.try_into().ok()?));
                if length < 2 {
                    return None;
                }
                // a frame header (SOF) holds, after its length and precision, the height and then the width; 0xc4,
                // 0xc8 and 0xcc are other things
                if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                    let side = |at: usize| Some(u32::from(u16::from_be_bytes(after.get(at..at + 2)?.try_into().ok()?)));
                    let height = side(3)?;
                    return Some((side(5)?, height));
                }
                rest = after.get(length..)?;
            }
        }
    }
}

/// The size a picture of `width` by `height` has once its longer side is at most `fit`, keeping its shape; a side is at
/// least 1. A `fit` of 0, or one the picture is inside, keeps its size.
pub fn fitted(width: u32, height: u32, fit: u32) -> (u32, u32) {
    let long = width.max(height);
    if fit == 0 || long <= fit {
        return (width, height);
    }
    // the nearest whole number to `side * fit / long`
    let scale = |side: u32| {
        let side = (u64::from(side) * u64::from(fit) + u64::from(long) / 2) / u64::from(long);
        u32::try_from(side).unwrap_or(fit).max(1)
    };
    (scale(width), scale(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A JPEG's start: an APP1 segment, then a frame header of `marker` claiming 300 x 200.
    fn jpeg(marker: u8) -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0, 4, 0xff, 0xc0, 0xff, 0xff, marker, 0, 11, 8];
        out.extend_from_slice(&[0, 200, 1, 44, 1, 1, 0x11, 0]);
        out
    }

    #[test]
    fn a_header_says_its_size_without_a_decode() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&[0, 1, 0, 2, 0, 0, 0, 7]);
        assert_eq!(header_size(&png), Some((65_538, 7)));
        // baseline and progressive, past a segment whose own bytes look like a marker and a fill byte
        assert_eq!(header_size(&jpeg(0xc0)), Some((300, 200)));
        assert_eq!(header_size(&jpeg(0xc2)), Some((300, 200)));
    }

    #[test]
    fn bytes_with_no_size_to_read_say_none() {
        assert_eq!(header_size(b""), None);
        assert_eq!(header_size(b"RIFF\0\0\0\0WEBP"), None);
        assert_eq!(header_size(b"\x89PNG\r\n\x1a\n\0\0\0\x0dCgBI\0\0\0\0\0\0\0\0"), None);
        // a Huffman table is no frame header
        assert_eq!(header_size(&jpeg(0xc4)), None);
        for cut in 0..jpeg(0xc0).len() - 4 {
            assert_eq!(header_size(&jpeg(0xc0)[..cut]), None, "cut at {cut}");
        }
        assert_eq!(
            header_size(&[0xff, 0xd8, 0xff, 0xe0, 0, 0]),
            None,
            "a length that does not advance"
        );
    }

    #[test]
    fn fit_bounds_the_longer_side_and_never_loses_a_side() {
        assert_eq!(fitted(10, 5, 4), (4, 2));
        assert_eq!(fitted(8, 32, 4), (1, 4));
        assert_eq!(fitted(1000, 1, 10), (10, 1));
        assert_eq!(fitted(3000, 2000, 1000), (1000, 667));
        assert_eq!(fitted(2, 3, 4), (2, 3));
        assert_eq!(fitted(2, 3, 0), (2, 3));
    }
}
