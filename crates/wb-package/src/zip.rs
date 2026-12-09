//! A store-only zip: the entries' bytes as they are, each behind a local header, then the central
//! directory and the end record (PKWARE's APPNOTE, 4.3). Nothing is compressed and there is no
//! Zip64. The bytes are the retired JS zip module's, entry for entry, so a package zips the same on either side.

use crate::paths::{file_and_folder, is_format_control};

const SIG_LOCAL: u32 = 0x0403_4b50;
const SIG_CENTRAL: u32 = 0x0201_4b50;
const SIG_END: u32 = 0x0605_4b50;
const SIZE_LOCAL: u64 = 30;
const SIZE_CENTRAL: u64 = 46;
const SIZE_END: usize = 22;
/// Version 2.0: what folders in a name need.
const VERSION: u16 = 20;
/// General purpose bit 11: the name is UTF-8.
const UTF8_NAME: u16 = 1 << 11;
const STORED: u16 = 0;
/// 1980-01-01 00:00, the format's first moment, so the same entries make the same bytes.
const DOS_TIME: u16 = 0;
const DOS_DATE: u16 = (1 << 5) | 1;
/// A field with every bit set means "see Zip64", so the largest value that is itself is one less.
const MAX_U16: usize = 0xfffe;
const MAX_U32: u64 = 0xffff_fffe;
const MAX_NAME: usize = 0xffff;

/// One file of the archive: `name` is a relative path with `/` between folders.
#[derive(Clone, Copy, Debug)]
pub struct ZipEntry<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

/// Why `zip_stored` refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZipError {
    /// More entries than a zip without Zip64 can count (the count).
    TooManyEntries(usize),
    /// A name that is not a relative path of a file.
    BadName(String),
    DuplicateName(String),
    /// One name is a file and the folder of another (`a` and `a/b`): the file, then the entry inside it.
    FileAndFolder {
        file: String,
        inside: String,
    },
    /// A name of this many UTF-8 bytes.
    NameTooLong(usize),
    /// 4 GB or more.
    TooLarge,
}

impl std::fmt::Display for ZipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ZipError::TooManyEntries(n) => write!(f, "too many entries for a zip: {n}, at most {MAX_U16}"),
            ZipError::BadName(n) => write!(f, "zip entry name {n:?} is not a relative path of a file"),
            ZipError::DuplicateName(n) => write!(f, "zip entry name {n:?} is given twice"),
            ZipError::FileAndFolder { file, inside } => {
                write!(
                    f,
                    "zip entry {file:?} is a file and a folder of {inside:?}: no folder can hold both"
                )
            }
            ZipError::NameTooLong(n) => write!(f, "zip entry name too long: {n} bytes, at most {MAX_NAME}"),
            ZipError::TooLarge => write!(f, "too large for a zip without Zip64: 4 GB or more"),
        }
    }
}

impl std::error::Error for ZipError {}

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc_table();

/// CRC-32 as zip (and PNG) count it.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c = CRC_TABLE[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}

/// Whether a name stays inside the folder it is unzipped into, names a file and has no format control
/// (`paths::FORMAT_CONTROLS`), which would make it read as another name.
fn plain(name: &str) -> bool {
    !name.contains(['\\', '\0'])
        && !name.chars().any(is_format_control)
        && name.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

/// The size of the whole archive: the local part, the directory and the end record. Refuses one a zip
/// without Zip64 cannot hold. Checked before the buffer is sized, so the sum cannot overflow a 32-bit `usize`.
fn archive_size(local: u64, directory: u64) -> Result<usize, ZipError> {
    let total = local
        .checked_add(directory)
        .and_then(|t| t.checked_add(SIZE_END as u64))
        .filter(|&t| t <= MAX_U32)
        .ok_or(ZipError::TooLarge)?;
    usize::try_from(total).map_err(|_| ZipError::TooLarge)
}

/// One archive holding the entries, in order. Refuses a name that is not a plain relative path, a name given
/// twice, and anything past what a zip without Zip64 can count.
pub fn zip_stored(entries: &[ZipEntry<'_>]) -> Result<Vec<u8>, ZipError> {
    if entries.len() > MAX_U16 {
        return Err(ZipError::TooManyEntries(entries.len()));
    }
    let mut seen = std::collections::HashSet::new();
    let mut before = 0u64;
    let mut directory = 0u64;
    struct Laid<'a> {
        name: &'a [u8],
        bytes: &'a [u8],
        at: u64,
        crc: u32,
    }
    let mut laid = Vec::with_capacity(entries.len());
    for e in entries {
        if !plain(e.name) {
            return Err(ZipError::BadName(e.name.to_string()));
        }
        if !seen.insert(e.name) {
            return Err(ZipError::DuplicateName(e.name.to_string()));
        }
        let name = e.name.as_bytes();
        if name.len() > MAX_NAME {
            return Err(ZipError::NameTooLong(name.len()));
        }
        let at = before;
        before += SIZE_LOCAL + name.len() as u64 + e.bytes.len() as u64;
        directory += SIZE_CENTRAL + name.len() as u64;
        laid.push(Laid {
            name,
            bytes: e.bytes,
            at,
            crc: crc32(e.bytes),
        });
    }
    if let Some((file, inside)) = file_and_folder(entries.iter().map(|e| e.name)) {
        return Err(ZipError::FileAndFolder {
            file: file.to_string(),
            inside: inside.to_string(),
        });
    }
    let mut out = Vec::with_capacity(archive_size(before, directory)?);
    let u16 = |out: &mut Vec<u8>, v: u16| out.extend_from_slice(&v.to_le_bytes());
    let u32 = |out: &mut Vec<u8>, v: u32| out.extend_from_slice(&v.to_le_bytes());
    // What a local header and a directory record both say of a file.
    let shared = |out: &mut Vec<u8>, f: &Laid<'_>| {
        u16(out, VERSION);
        u16(out, UTF8_NAME);
        u16(out, STORED);
        u16(out, DOS_TIME);
        u16(out, DOS_DATE);
        u32(out, f.crc);
        u32(out, f.bytes.len() as u32);
        u32(out, f.bytes.len() as u32);
        u16(out, f.name.len() as u16);
        u16(out, 0); // no extra field
    };
    for f in &laid {
        u32(&mut out, SIG_LOCAL);
        shared(&mut out, f);
        out.extend_from_slice(f.name);
        out.extend_from_slice(f.bytes);
    }
    for f in &laid {
        u32(&mut out, SIG_CENTRAL);
        u16(&mut out, VERSION);
        shared(&mut out, f);
        u16(&mut out, 0); // no comment
        u16(&mut out, 0); // disk 0
        u16(&mut out, 0); // no internal attributes
        u32(&mut out, 0); // no external attributes
        u32(&mut out, f.at as u32);
        out.extend_from_slice(f.name);
    }
    u32(&mut out, SIG_END);
    u16(&mut out, 0);
    u16(&mut out, 0);
    u16(&mut out, laid.len() as u16);
    u16(&mut out, laid.len() as u16);
    u32(&mut out, directory as u32);
    u32(&mut out, before as u32);
    u16(&mut out, 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_archive_is_sized_before_a_buffer_is() {
        assert_eq!(archive_size(0, 0), Ok(SIZE_END));
        let room = MAX_U32 - SIZE_END as u64;
        assert_eq!(archive_size(room - 5, 5), Ok(MAX_U32 as usize));
        assert_eq!(archive_size(room - 5, 6), Err(ZipError::TooLarge));
        assert_eq!(archive_size(MAX_U32, 0), Err(ZipError::TooLarge));
        assert_eq!(archive_size(MAX_U32 - 100, 100), Err(ZipError::TooLarge));
        assert_eq!(archive_size(u64::MAX, u64::MAX), Err(ZipError::TooLarge));
    }
}
