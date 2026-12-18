//! The one writer and reader of the messages the page forwards between instances without reading
//! them (`RunJob`, `RunReport`, `LogTail`, `RunSlots`, `KeyTable`, `GpuTable`, `GpuAnswer`):
//! little-endian `u32` words and length-prefixed UTF-8 strings. The first word is
//! `schema::VERSION`, the second names the message, so one cannot be read as another.

use crate::schema::VERSION;

pub(crate) use crate::schema::message_kind::{
    GPU_ANSWER as KIND_GPU_ANSWER, GPU_TABLE as KIND_GPU_TABLE, JOB as KIND_JOB, KEYS as KIND_KEYS, LOG as KIND_LOG,
    REPORT as KIND_REPORT, SLOTS as KIND_SLOTS,
};

/// Why bytes are not one of those messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunDecodeError {
    Short,
    Version(u32),
    Corrupt(&'static str),
}

pub(crate) struct Writer(pub(crate) Vec<u8>);

impl Writer {
    pub(crate) fn new(kind: u32) -> Writer {
        let mut w = Writer(Vec::new());
        w.word(VERSION);
        w.word(kind);
        w
    }
    pub(crate) fn word(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn float(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn long(&mut self, v: u64) {
        self.word(v as u32);
        self.word((v >> 32) as u32);
    }
    pub(crate) fn str(&mut self, s: &str) {
        self.bytes(s.as_bytes());
    }
    pub(crate) fn bytes(&mut self, b: &[u8]) {
        self.word(b.len() as u32);
        self.0.extend_from_slice(b);
    }
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8], kind: u32) -> Result<Reader<'a>, RunDecodeError> {
        let mut r = Reader { bytes, at: 0 };
        let v = r.word()?;
        if v != VERSION {
            return Err(RunDecodeError::Version(v));
        }
        if r.word()? != kind {
            return Err(RunDecodeError::Corrupt("kind"));
        }
        Ok(r)
    }
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], RunDecodeError> {
        let end = self.at.checked_add(n).ok_or(RunDecodeError::Short)?;
        let b = self.bytes.get(self.at..end).ok_or(RunDecodeError::Short)?;
        self.at = end;
        Ok(b)
    }
    pub(crate) fn word(&mut self) -> Result<u32, RunDecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub(crate) fn float(&mut self) -> Result<f32, RunDecodeError> {
        Ok(f32::from_bits(self.word()?))
    }
    pub(crate) fn long(&mut self) -> Result<u64, RunDecodeError> {
        let lo = u64::from(self.word()?);
        Ok(lo | u64::from(self.word()?) << 32)
    }
    pub(crate) fn str(&mut self) -> Result<String, RunDecodeError> {
        String::from_utf8(self.bytes()?).map_err(|_| RunDecodeError::Corrupt("utf-8"))
    }
    pub(crate) fn bytes(&mut self) -> Result<Vec<u8>, RunDecodeError> {
        let n = self.word()? as usize;
        Ok(self.take(n)?.to_vec())
    }
    /// A count of records of at least `min` bytes each: refused when the rest cannot hold them, so a
    /// forged count cannot make the reader reserve or loop for more than the message is long.
    pub(crate) fn count(&mut self, min: usize) -> Result<usize, RunDecodeError> {
        let n = self.word()? as usize;
        if n.checked_mul(min).is_none_or(|b| b > self.bytes.len() - self.at) {
            return Err(RunDecodeError::Short);
        }
        Ok(n)
    }
    /// A message ends where its last field does: more bytes mean it is not the message.
    pub(crate) fn end(&self) -> Result<(), RunDecodeError> {
        if self.done() {
            Ok(())
        } else {
            Err(RunDecodeError::Corrupt("trailing bytes"))
        }
    }
    /// Whether the whole message has been read: a decoder takes an optional last section from here.
    pub(crate) fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}
