//! The two messages of the GPU's requests (version 10): the table that says what a program's
//! uniform words mean, and the page's answer to a read or a failed compile. The page draws and
//! reads; what a uniform is for, and what the pixels mean, stay in the core.
//!
//! Version 10 adds texture rows ([`GpuTexture`]): the texture a `Picture` capture became. The
//! rows are additive and come after the uniforms', so a table without textures encodes to the
//! bytes a version-9 page reads; a draw carries each texture's texels as words after the uniforms'
//! (an RGBA8 texel is one word), in table order, so a draw with no textures is what it was.
//!
//! Version 18: an `RGBA32UI` row (a list's data texture) says the most rows a draw may give it, and each draw's words for
//! it start with one word, its rows this time (1 to the row's height), before `width * rows` texels. So a list's size is
//! a property of a draw, and one program serves every count.

use crate::schema::{gpu_answer, gpu_texture_format, gpu_type};
use crate::wire::{KIND_GPU_ANSWER, KIND_GPU_TABLE, Reader, RunDecodeError, Writer};

/// The most words a draw can carry: its byte length is one `u32` (`GPU_DRAW`'s `f`). `readGpuTable` in `web/abi.js` refuses the same.
const MAX_WORDS: u64 = (u32::MAX / 4) as u64;

/// The most texels one side of a texture may hold: the ES 3.0 floor of `MAX_TEXTURE_SIZE`, as
/// R008 keeps 224 and not the measured 1024. A picture's size is a value, so this is a run-time
/// finding: the surface draws nothing and says why.
pub const MAX_TEXTURE_SIZE: u32 = 2048;

/// The texture row an accumulating surface's programs list for the sum so far (`bench_gpu::ACC`, VIEWS.md
/// `[gpu.accumulate]`): an `RGBA32F` texture the page owns, sized to the canvas, so the row's own size is nominal and it
/// carries no texels in a draw. A draw of a program with this row is an accumulating draw ([`GpuTable::accumulates`]).
pub const GPU_ACCUMULATOR: &str = crate::schema::gpu_name::ACCUMULATOR;

/// One uniform of a program: the page sets it by the generic rule `uniform{size}{f|i|ui}v` with
/// `len` values of `size` words each, read from the draw's words in table order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuUniform {
    pub name: String,
    /// A `schema::gpu_type`.
    pub ty: u32,
    /// Components of one value, 1 to 4.
    pub size: u32,
    /// How many values (1 for a scalar or vector, more for an array).
    pub len: u32,
}

/// One texture of a program: the row a `Picture` capture became. Its bytes ride the draws after
/// the uniform words; the table only names the texture and its shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuTexture {
    pub name: String,
    /// A `schema::gpu_texture_format`.
    pub format: u32,
    pub width: u32,
    pub height: u32,
}

impl GpuTexture {
    /// Whether each draw says how many rows of it the draw carries, in a word before the texels (a data texture).
    pub fn rows_in_draw(&self) -> bool {
        self.format == gpu_texture_format::RGBA32UI
    }

    /// How many words this texture's texels are in a draw at its row's size: one for an RGBA8 texel, four for the
    /// 16-byte formats; for [`Self::rows_in_draw`] the most. The bytes of a texture are whole words, so no padding is
    /// ever needed.
    pub fn words(&self) -> usize {
        if self.name == GPU_ACCUMULATOR {
            return 0;
        }
        let per = if self.format == gpu_texture_format::RGBA8 { 1 } else { 4 };
        self.width as usize * self.height as usize * per
    }
}

/// A program's uniforms, in the order its draw's words hold them, and its textures. A program with the accumulator row
/// (`GPU_ACCUMULATOR`) is one of an accumulating surface's two; a draw of it carries, after its own uniforms' words and
/// texels, the words of the surface's `show` program: its id, the number of passes, then that program's uniforms' words and
/// texels (its own table says how many). The page runs the passes and draws the show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuTable {
    pub uniforms: Vec<GpuUniform>,
    /// The program's textures. Empty in a program without textures, which is the whole encoding.
    pub textures: Vec<GpuTexture>,
}

impl GpuTable {
    /// Whether this is a program of an accumulating surface: it reads the sum so far.
    pub fn accumulates(&self) -> bool {
        self.textures.iter().any(|t| t.name == GPU_ACCUMULATOR)
    }

    /// How many words of uniforms a draw carries for this table; the textures' texels follow
    /// them ([`GpuTable::texture_words`]), in table order.
    pub fn words(&self) -> usize {
        self.uniforms.iter().map(|u| u.size as usize * u.len as usize).sum()
    }

    /// The words a draw of this program takes off the front of `words`: its uniforms', then each texture's, a data
    /// texture's rows word and that many rows. `None` when they are not there or a rows word is not 1 to the row's height.
    /// (An accumulating draw goes on with the show's.)
    pub fn draw_len(&self, words: &[u32]) -> Option<usize> {
        let mut at = self.words();
        for t in &self.textures {
            if t.rows_in_draw() {
                let rows = *words.get(at)?;
                if rows == 0 || rows > t.height {
                    return None;
                }
                at += 1 + t.width as usize * rows as usize * 4;
            } else {
                at += t.words();
            }
        }
        (at <= words.len()).then_some(at)
    }

    /// How many words of texels follow the uniforms' in a draw at the rows' sizes: the sum of each texture's.
    pub fn texture_words(&self) -> usize {
        self.textures.iter().map(GpuTexture::words).sum()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_GPU_TABLE);
        w.word(self.uniforms.len() as u32);
        for u in &self.uniforms {
            w.str(&u.name);
            w.word(u.ty);
            w.word(u.size);
            w.word(u.len);
        }
        // The texture rows are additive: a table without them ends here, as a version-9 page reads it.
        if !self.textures.is_empty() {
            w.word(self.textures.len() as u32);
            for t in &self.textures {
                w.str(&t.name);
                w.word(t.format);
                w.word(t.width);
                w.word(t.height);
            }
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<GpuTable, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_GPU_TABLE)?;
        let n = r.count(16)?;
        let mut uniforms = Vec::with_capacity(n);
        let mut total: u64 = 0;
        for _ in 0..n {
            let name = r.str()?;
            let (ty, size, len) = (r.word()?, r.word()?, r.word()?);
            if ![gpu_type::F32, gpu_type::I32, gpu_type::U32].contains(&ty) {
                return Err(RunDecodeError::Corrupt("uniform type"));
            }
            if !(1..=4).contains(&size) {
                return Err(RunDecodeError::Corrupt("uniform size"));
            }
            // a draw's uniform words are addressed in bytes by one `u32` of the request record
            total += u64::from(size) * u64::from(len);
            if total > MAX_WORDS {
                return Err(RunDecodeError::Corrupt("uniform words"));
            }
            uniforms.push(GpuUniform { name, ty, size, len });
        }
        let textures = if r.done() {
            Vec::new()
        } else {
            // a row is a name (a length and its bytes) and three words: 16 bytes at least
            let n = r.count(16)?;
            // the rows are present only when there is one: a zero count would not encode back
            if n == 0 {
                return Err(RunDecodeError::Corrupt("zero texture count"));
            }
            let mut textures = Vec::with_capacity(n);
            for _ in 0..n {
                let name = r.str()?;
                // the page binds a uniform or a sampler by its name: one binding per name
                if uniforms.iter().any(|u| u.name == name) || textures.iter().any(|t: &GpuTexture| t.name == name) {
                    return Err(RunDecodeError::Corrupt("duplicate texture name"));
                }
                let (format, width, height) = (r.word()?, r.word()?, r.word()?);
                if name == GPU_ACCUMULATOR && format != gpu_texture_format::RGBA32F {
                    return Err(RunDecodeError::Corrupt("accumulator format"));
                }
                if ![
                    gpu_texture_format::RGBA8,
                    gpu_texture_format::RGBA32F,
                    gpu_texture_format::RGBA32UI,
                ]
                .contains(&format)
                {
                    return Err(RunDecodeError::Corrupt("texture format"));
                }
                if width == 0 || height == 0 || width > MAX_TEXTURE_SIZE || height > MAX_TEXTURE_SIZE {
                    return Err(RunDecodeError::Corrupt("texture size"));
                }
                let texture = GpuTexture {
                    name,
                    format,
                    width,
                    height,
                };
                // the draw's one byte length covers the uniforms' words and every texture's texels
                total += texture.words() as u64;
                if total > MAX_WORDS {
                    return Err(RunDecodeError::Corrupt("draw words"));
                }
                textures.push(texture);
            }
            textures
        };
        r.end()?;
        Ok(GpuTable { uniforms, textures })
    }
}

/// What the page found.
#[derive(Clone, Debug, PartialEq)]
pub enum GpuOutcome {
    /// `RGBA32F` values, `width * height * 4` of them, rows from the bottom as `readPixels` gives them.
    Pixels { width: u32, height: u32, data: Vec<f32> },
    /// The compile and link log of a program that did not build.
    CompileFailed(String),
    /// Why a read could not be made.
    ReadFailed(String),
}

/// The page's answer to a `GPU_READ` (its tag is the read's) or to a program that failed (its tag is the program's id).
#[derive(Clone, Debug, PartialEq)]
pub struct GpuAnswer {
    pub tag: u32,
    pub outcome: GpuOutcome,
}

impl GpuAnswer {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new(KIND_GPU_ANSWER);
        w.word(self.tag);
        match &self.outcome {
            GpuOutcome::Pixels { width, height, data } => {
                w.word(gpu_answer::PIXELS);
                w.word(*width);
                w.word(*height);
                w.word(data.len() as u32);
                for v in data {
                    w.float(*v);
                }
            }
            GpuOutcome::CompileFailed(log) => {
                w.word(gpu_answer::COMPILE_FAILED);
                w.str(log);
            }
            GpuOutcome::ReadFailed(why) => {
                w.word(gpu_answer::READ_FAILED);
                w.str(why);
            }
        }
        w.0
    }

    pub fn decode(bytes: &[u8]) -> Result<GpuAnswer, RunDecodeError> {
        let mut r = Reader::new(bytes, KIND_GPU_ANSWER)?;
        let tag = r.word()?;
        let outcome = match r.word()? {
            gpu_answer::PIXELS => {
                let (width, height) = (r.word()?, r.word()?);
                let n = r.count(4)?;
                if u64::from(width) * u64::from(height) * 4 != n as u64 {
                    return Err(RunDecodeError::Corrupt("pixel count"));
                }
                let mut data = Vec::with_capacity(n);
                for _ in 0..n {
                    data.push(r.float()?);
                }
                GpuOutcome::Pixels { width, height, data }
            }
            gpu_answer::COMPILE_FAILED => GpuOutcome::CompileFailed(r.str()?),
            gpu_answer::READ_FAILED => GpuOutcome::ReadFailed(r.str()?),
            _ => return Err(RunDecodeError::Corrupt("answer kind")),
        };
        r.end()?;
        Ok(GpuAnswer { tag, outcome })
    }
}
