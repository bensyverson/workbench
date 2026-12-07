//! The page's text measuring: a [`MeasureJob`] asks the page how wide strings are in a face, and a
//! [`MeasureAnswer`] gives the widths. One job is one `Request::Measure` in a frame, so a frame asks at
//! most once however many strings a panel needs. The page reads the job and writes the answer with
//! `readMeasure` and `encodeWidths` in `web/abi.js`, generated from `schema::measure_words`.
//!
//! Layout, little-endian `u32` words: `VERSION`, the kind, the job's tag and the count; then a job's two
//! lengths (face, text) for each ask and every ask's UTF-8 bytes, face then text, padded to a whole word;
//! an answer's `f32` widths in the order asked.

use crate::schema::{self, measure_kind, measure_words as w};

/// Why bytes are not a job or an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeasureDecodeError {
    Short,
    Version(u32),
    Corrupt(&'static str),
}

/// One string to measure, and the face it is drawn in: a CSS `font` shorthand, which is also the cache's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub face: String,
    pub text: String,
}

/// What a frame asks the page to measure. `job` is the core's tag: the answer names it again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasureJob {
    pub job: u32,
    pub asks: Vec<Ask>,
}

/// The widths in CSS pixels, one for each ask of the job, in its order.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasureAnswer {
    pub job: u32,
    pub widths: Vec<f32>,
}

fn head(kind: u32, job: u32, count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut words = [0u32; w::WORDS as usize];
    words[w::VERSION as usize] = schema::VERSION;
    words[w::KIND as usize] = kind;
    words[w::JOB as usize] = job;
    words[w::COUNT as usize] = count as u32;
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// Reads the head: the job's tag and the count, after checking the version and the kind.
    fn new(bytes: &'a [u8], kind: u32) -> Result<(Reader<'a>, u32, usize), MeasureDecodeError> {
        let mut r = Reader { bytes, at: 0 };
        let words: Vec<u32> = (0..w::WORDS).map(|_| r.word()).collect::<Result<_, _>>()?;
        let version = words[w::VERSION as usize];
        if version != schema::VERSION {
            return Err(MeasureDecodeError::Version(version));
        }
        if words[w::KIND as usize] != kind {
            return Err(MeasureDecodeError::Corrupt("kind"));
        }
        Ok((r, words[w::JOB as usize], words[w::COUNT as usize] as usize))
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], MeasureDecodeError> {
        let end = self.at.checked_add(n).ok_or(MeasureDecodeError::Short)?;
        let b = self.bytes.get(self.at..end).ok_or(MeasureDecodeError::Short)?;
        self.at = end;
        Ok(b)
    }
    fn word(&mut self) -> Result<u32, MeasureDecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn end(&self) -> Result<(), MeasureDecodeError> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(MeasureDecodeError::Corrupt("trailing bytes"))
        }
    }
}

impl MeasureJob {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = head(measure_kind::ASK, self.job, self.asks.len());
        for a in &self.asks {
            out.extend_from_slice(&(a.face.len() as u32).to_le_bytes());
            out.extend_from_slice(&(a.text.len() as u32).to_le_bytes());
        }
        for a in &self.asks {
            out.extend_from_slice(a.face.as_bytes());
            out.extend_from_slice(a.text.as_bytes());
        }
        out.resize(out.len().div_ceil(4) * 4, 0);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<MeasureJob, MeasureDecodeError> {
        let (mut r, job, count) = Reader::new(bytes, measure_kind::ASK)?;
        // each ask takes two words, so a count past the bytes there are is refused before anything is made
        if count.checked_mul(8).is_none_or(|n| n > bytes.len()) {
            return Err(MeasureDecodeError::Short);
        }
        let lens: Vec<(usize, usize)> = (0..count)
            .map(|_| Ok((r.word()? as usize, r.word()? as usize)))
            .collect::<Result<_, MeasureDecodeError>>()?;
        let mut asks = Vec::with_capacity(count);
        let mut used = 0usize;
        for (face, text) in lens {
            let face_s = std::str::from_utf8(r.take(face)?).map_err(|_| MeasureDecodeError::Corrupt("utf-8"))?;
            let text_s = std::str::from_utf8(r.take(text)?).map_err(|_| MeasureDecodeError::Corrupt("utf-8"))?;
            used += face + text;
            asks.push(Ask {
                face: face_s.to_owned(),
                text: text_s.to_owned(),
            });
        }
        r.take(used.div_ceil(4) * 4 - used)?;
        r.end()?;
        Ok(MeasureJob { job, asks })
    }
}

impl MeasureAnswer {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = head(measure_kind::ANSWER, self.job, self.widths.len());
        for width in &self.widths {
            out.extend_from_slice(&width.to_le_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<MeasureAnswer, MeasureDecodeError> {
        let (mut r, job, count) = Reader::new(bytes, measure_kind::ANSWER)?;
        if count.checked_mul(4).is_none_or(|n| n > bytes.len()) {
            return Err(MeasureDecodeError::Short);
        }
        let widths = (0..count)
            .map(|_| r.word().map(f32::from_bits))
            .collect::<Result<_, _>>()?;
        r.end()?;
        Ok(MeasureAnswer { job, widths })
    }
}
