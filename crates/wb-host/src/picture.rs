//! The host's picture call (bench/HOST.md `[host.decode]`): what a place that decodes and encodes pictures itself (headless
//! `wb run`) gives the session, and the two rules every place keeps, the size limit and the size a `fit` scales to. The
//! browser does the same work in `web/pictures.js`; this crate does no codec work.

/// The most pixels a picture may have, decoded or encoded: past it the answer is `.tooLarge`. 64 megapixels of RGBA is
/// 256 MB, which a decode holds a few times over.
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
    /// Past [`MOST_PIXELS`].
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
