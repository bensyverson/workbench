//! Boxes, rules and bitmap text into a palette image at 2x (the retired JS panel module's canvas.js). Places are the solver's layout px; a
//! font pixel is one image pixel, and each character starts where the solver's advances put it.

use crate::font;
use crate::glyphs;
use crate::measure::{Class, LINE, Measure, Monospace, class_of, graphemes};
use crate::png::Image;

pub const SCALE: f64 = 2.0;

/// A rectangle in layout px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The theme's color names in light, and two no panel can use: `Mark` for problems, `Edge` for where things end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Paper,
    Ink,
    Dim,
    Hair,
    Shade,
    Accent,
    Good,
    Warn,
    Bad,
    Mark,
    Edge,
}

/// The palette, in the order of `Ink`.
pub const PALETTE: [[u8; 3]; 11] = [
    [255, 255, 255],
    [24, 24, 24],
    [118, 118, 118],
    [200, 200, 200],
    [236, 236, 236],
    [0, 92, 197],
    [24, 122, 48],
    [168, 100, 0],
    [150, 28, 28],
    [228, 0, 196],
    [0, 150, 136],
];

impl Ink {
    /// A panel's color name; `None` for a name that is not one (a mistake the solver already reported).
    pub fn named(name: &str) -> Option<Ink> {
        Some(match name {
            "paper" => Ink::Paper,
            "ink" => Ink::Ink,
            "dim" => Ink::Dim,
            "hair" => Ink::Hair,
            "shade" => Ink::Shade,
            "accent" => Ink::Accent,
            "good" => Ink::Good,
            "warn" => Ink::Warn,
            "bad" => Ink::Bad,
            _ => return None,
        })
    }
}

/// JavaScript's `Math.round`: ties go up.
fn round(n: f64) -> i64 {
    (n + 0.5).floor() as i64
}

fn px(n: f64) -> i64 {
    round(n * SCALE)
}

#[derive(Clone, Copy)]
struct Bounds {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

pub struct Canvas {
    width: i64,
    height: i64,
    pixels: Vec<u8>,
    whole: Bounds,
    bounds: Bounds,
}

impl Canvas {
    /// A white canvas, `width` by `height` layout px.
    pub fn new(width: f64, height: f64) -> Canvas {
        let (w, h) = ((width * SCALE).ceil() as i64, (height * SCALE).ceil() as i64);
        let whole = Bounds {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        Canvas {
            width: w,
            height: h,
            pixels: vec![Ink::Paper as u8; (w * h) as usize],
            whole,
            bounds: whole,
        }
    }

    /// In image px.
    fn raw(&mut self, x: i64, y: i64, w: i64, h: i64, color: Ink) {
        let left = self.bounds.left.max(x);
        let right = self.bounds.right.min(x + w);
        if right <= left {
            return;
        }
        for j in self.bounds.top.max(y)..self.bounds.bottom.min(y + h) {
            let row = (j * self.width) as usize;
            self.pixels[row + left as usize..row + right as usize].fill(color as u8);
        }
    }

    pub fn fill(&mut self, r: Rect, color: Ink) {
        self.raw(
            px(r.x),
            px(r.y),
            px(r.x + r.w) - px(r.x),
            px(r.y + r.h) - px(r.y),
            color,
        );
    }

    /// Keeps later drawing inside a rect; without one, anywhere.
    pub fn clip(&mut self, r: Option<Rect>) {
        self.bounds = match r {
            Some(r) => Bounds {
                left: px(r.x).max(0),
                top: px(r.y).max(0),
                right: px(r.x + r.w).min(self.width),
                bottom: px(r.y + r.h).min(self.height),
            },
            None => self.whole,
        };
    }

    /// A 1 px outline inside the rect; `dash` draws it broken.
    pub fn stroke(&mut self, r: Rect, color: Ink, dash: bool) {
        let sides = [
            Rect { h: 1.0, ..r },
            Rect {
                y: r.y + r.h - 1.0,
                h: 1.0,
                ..r
            },
            Rect { w: 1.0, ..r },
            Rect {
                x: r.x + r.w - 1.0,
                w: 1.0,
                ..r
            },
        ];
        for s in sides {
            if !dash {
                self.fill(s, color);
                continue;
            }
            let mut at = 0.0;
            while at < s.w.max(s.h) {
                let piece = if s.w > 1.0 {
                    Rect {
                        x: s.x + at,
                        w: 3.0_f64.min(s.w - at),
                        ..s
                    }
                } else {
                    Rect {
                        y: s.y + at,
                        h: 3.0_f64.min(s.h - at),
                        ..s
                    }
                };
                self.fill(piece, color);
                at += 6.0;
            }
        }
    }

    /// One line of text with its top left at a place. A character the font lacks is a hollow box.
    pub fn text(&mut self, x: f64, y: f64, text: &str, color: Ink, bold: bool) {
        let top = px(y) + ((LINE * SCALE - font::HEIGHT as f64) / 2.0).floor() as i64;
        let mut at = x;
        for g in graphemes(text) {
            let advance = Monospace.width(g);
            let rows = g.chars().next().and_then(|c| glyphs::glyph(c as u32));
            let left = px(at);
            if let Some(rows) = rows {
                for shift in 0..=i64::from(bold) {
                    for (j, bits) in rows.iter().enumerate() {
                        for i in 0..font::WIDTH {
                            if bits & (1 << (font::WIDTH - 1 - i)) != 0 {
                                self.raw(left + shift + i as i64, top + j as i64, 1, 1, color);
                            }
                        }
                    }
                }
            } else if class_of(g) != Class::Zero {
                let w = 2.max(px(advance) - 2);
                let h = font::HEIGHT as i64 - 4;
                self.raw(left, top + 2, w, 1, color);
                self.raw(left, top + h + 1, w, 1, color);
                self.raw(left, top + 2, 1, h, color);
                self.raw(left + w - 1, top + 2, 1, h, color);
            }
            at += advance;
        }
    }

    /// The width in layout px of text drawn by `text`, rounded up.
    pub fn measure(text: &str) -> f64 {
        Monospace.width(text).ceil()
    }

    pub fn image(self) -> Image {
        Image {
            width: self.width as u32,
            height: self.height as u32,
            pixels: self.pixels,
            palette: PALETTE.to_vec(),
        }
    }
}
