//! An image node's rules (`[image.size]`): what a size and a buffer of bytes must be for the page to draw them, and the
//! words for a pair that is not. One judgment serves the render check (the finding) and the lowering (nothing drawn),
//! so the two cannot disagree.

use crate::node::Image;
use std::rc::Rc;

/// The most pixels an image may hold: 4096 by 4096, 64 MiB of RGBA. A frame's blob is one allocation of the core's
/// memory and one `ImageData` of the page's, so the cap is what a page can carry a frame of, not a taste.
pub const MAX_PIXELS: u64 = 4096 * 4096;

/// The longest side an image may have. Browsers cap a canvas side, and a canvas past the cap draws nothing without an
/// error: Chrome and Brave stop at 65535 (measured, `scripts/canvas-limit/`), Firefox at 32767 (documented, not measured
/// here), so the cap is the lowest, which every browser draws. WebKit on a Mac drew 16,777,216 by 1.
pub const MAX_SIDE: u64 = 32767;

/// The pixels the page draws, as the size and the bytes of a valid, non-empty image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Rc<Vec<u8>>,
}

/// Why an image cannot be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A width or height under 0.
    Negative { width: i64, height: i64 },
    /// A width or height past [`MAX_SIDE`].
    TooLong { width: i64, height: i64 },
    /// More than [`MAX_PIXELS`] pixels.
    TooBig { width: i64, height: i64 },
    /// `rgba` is not `width * height * 4` bytes long.
    Length { want: u64, got: usize },
}

impl Refusal {
    /// What is wrong, as the finding says it.
    pub fn message(&self) -> String {
        match self {
            Refusal::Negative { width, height } => {
                format!("an image is {width} by {height} pixels: a size is not negative")
            }
            Refusal::TooLong { width, height } => {
                format!("an image of {width} by {height} pixels has a side past the cap of {MAX_SIDE} pixels")
            }
            Refusal::TooBig { width, height } => {
                format!("an image of {width} by {height} pixels is past the cap of {MAX_PIXELS} pixels (4096 by 4096)")
            }
            Refusal::Length { want, got } => {
                format!("an image's `rgba` is {got} bytes, and its size needs {want} (width * height * 4)")
            }
        }
    }

    pub fn fix(&self) -> &'static str {
        match self {
            Refusal::Negative { .. } => "give `image` a width and a height of 0 or more",
            Refusal::TooLong { .. } => {
                "draw an image with no side over 32767 pixels (and at most 4096 by 4096 pixels in all)"
            }
            Refusal::TooBig { .. } => "draw a smaller image: at most 4096 by 4096 pixels",
            Refusal::Length { .. } => "make `rgba` four bytes for each pixel: `Bytes(count: <w> * <h> * 4)`",
        }
    }
}

/// What the page draws for `i`: `Ok(None)` for an empty image (a size of 0, nothing to draw), `Ok(Some)` for a good one.
pub fn judge(i: &Image) -> Result<Option<Pixels>, Refusal> {
    if i.width < 0 || i.height < 0 {
        return Err(Refusal::Negative {
            width: i.width,
            height: i.height,
        });
    }
    if i.width > 0 && i.height > 0 && (i.width as u64 > MAX_SIDE || i.height as u64 > MAX_SIDE) {
        return Err(Refusal::TooLong {
            width: i.width,
            height: i.height,
        });
    }
    let area = (i.width as u64).checked_mul(i.height as u64);
    if area.is_none_or(|a| a > MAX_PIXELS) {
        return Err(Refusal::TooBig {
            width: i.width,
            height: i.height,
        });
    }
    let want = area.unwrap_or(0) * 4;
    if want != i.rgba.len() as u64 {
        return Err(Refusal::Length {
            want,
            got: i.rgba.len(),
        });
    }
    if want == 0 {
        return Ok(None);
    }
    Ok(Some(Pixels {
        width: i.width as u32,
        height: i.height as u32,
        rgba: i.rgba.clone(),
    }))
}
