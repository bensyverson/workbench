//! A workbench's own edit of its texts, as the run worker hands it to the editor core: a list of file edits that the
//! editor takes as one undo step, all or none (project/2026-12-07-package-file-writes-design.md). One definition for both
//! ends: the run worker writes it with [`encode_commits`] into a live frame's blob, the page passes the bytes on untouched,
//! and the editor core reads them with [`decode_commits`].
//!
//! Layout: a `u32` count, then each edit as a flag byte (1 when a file path follows), the path, `start`, `del`, the
//! replacement and `base_hash`. A string is a `u32` byte length and UTF-8; the replacement is a `u32` count of UTF-16
//! units and the units; numbers are little-endian.

/// One file's edit: `del` UTF-16 units at `start` become `text`, if that file's text is still the one with `base_hash`
/// ([`crate::text_hash`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// `None` for the Program; otherwise the package file's run path, `<package label>/<path in the package>`
    /// ([`crate::RunFile::path`]).
    pub file: Option<String>,
    pub start: u32,
    pub del: u32,
    pub text: Vec<u16>,
    pub base_hash: u32,
}

fn word(out: &mut Vec<u8>, w: u32) {
    out.extend_from_slice(&w.to_le_bytes());
}

/// The bytes of `list`.
pub fn encode_commits(list: &[Commit]) -> Vec<u8> {
    let mut out = Vec::new();
    word(&mut out, list.len() as u32);
    for c in list {
        out.push(u8::from(c.file.is_some()));
        if let Some(f) = &c.file {
            word(&mut out, f.len() as u32);
            out.extend_from_slice(f.as_bytes());
        }
        word(&mut out, c.start);
        word(&mut out, c.del);
        word(&mut out, c.text.len() as u32);
        for u in &c.text {
            out.extend_from_slice(&u.to_le_bytes());
        }
        word(&mut out, c.base_hash);
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}

/// The list `bytes` hold; `None` when they are cut, have bytes left over, or hold a path that is not UTF-8.
pub fn decode_commits(bytes: &[u8]) -> Option<Vec<Commit>> {
    let mut r = Reader(bytes);
    let n = r.word()? as usize;
    // each edit is at least 17 bytes: a count past what is left is a corrupt buffer, not an allocation to make
    if n > bytes.len() / 17 {
        return None;
    }
    let mut list = Vec::with_capacity(n);
    for _ in 0..n {
        let file = match r.take(1)?[0] {
            0 => None,
            1 => {
                let len = r.word()? as usize;
                Some(String::from_utf8(r.take(len)?.to_vec()).ok()?)
            }
            _ => return None,
        };
        let (start, del) = (r.word()?, r.word()?);
        let units = r.word()? as usize;
        let raw = r.take(units.checked_mul(2)?)?;
        let text = raw.as_chunks::<2>().0.iter().map(|u| u16::from_le_bytes(*u)).collect();
        list.push(Commit {
            file,
            start,
            del,
            text,
            base_hash: r.word()?,
        });
    }
    r.0.is_empty().then_some(list)
}
