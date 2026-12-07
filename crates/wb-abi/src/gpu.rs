//! The two messages of the GPU's requests (version 9): the table that says what a program's
//! uniform words mean, and the page's answer to a read or a failed compile. The page draws and
//! reads; what a uniform is for, and what the pixels mean, stay in the core.

use crate::schema::{gpu_answer, gpu_type};
use crate::wire::{KIND_GPU_ANSWER, KIND_GPU_TABLE, Reader, RunDecodeError, Writer};

/// The most words a draw can carry: its byte length is one `u32` (`GPU_DRAW`'s `f`). `readGpuTable` in `web/abi.js` refuses the same.
const MAX_WORDS: u64 = (u32::MAX / 4) as u64;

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

/// A program's uniforms, in the order its draw's words hold them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuTable {
    pub uniforms: Vec<GpuUniform>,
}

impl GpuTable {
    /// How many words a draw carries for this table.
    pub fn words(&self) -> usize {
        self.uniforms.iter().map(|u| u.size as usize * u.len as usize).sum()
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
        r.end()?;
        Ok(GpuTable { uniforms })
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
