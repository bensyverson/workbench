//! The workbench the page hands the core (`load_texts`): the Program and the packages' files. One definition for both ends:
//! the core reads it with [`Open::decode`], the page writes it with `encodeOpen` in `web/abi.js` (generated).
//!
//! Layout: a flag byte (1 when a Program follows), the Program's name and text, a `u32` count of packages, then each as its
//! label, a `u32` count of files and each file's path and bytes, then the book: a `u32` count of files and each file's
//! path and bytes. A string or bytes is a `u32` length and the content; numbers are little-endian.

/// A file as given: its path in the package and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// One package's files, as given (the manifest among them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageDoc {
    pub label: String,
    pub files: Vec<Doc>,
}

/// A workbench to open: the Program (name and text), if one is, and the packages it uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Open {
    pub program: Option<(String, String)>,
    pub packages: Vec<PackageDoc>,
    /// The workbench's book: its `book/` files by path (`book/<file>`), in reading order. They belong to no package.
    pub book: Vec<Doc>,
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn u32(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()?;
        self.take(n)
    }

    fn string(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }
}

impl Open {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.program.is_some())];
        if let Some((name, text)) = &self.program {
            put_bytes(&mut out, name.as_bytes());
            put_bytes(&mut out, text.as_bytes());
        }
        out.extend_from_slice(&(self.packages.len() as u32).to_le_bytes());
        for p in &self.packages {
            put_bytes(&mut out, p.label.as_bytes());
            out.extend_from_slice(&(p.files.len() as u32).to_le_bytes());
            for f in &p.files {
                put_bytes(&mut out, f.path.as_bytes());
                put_bytes(&mut out, &f.bytes);
            }
        }
        out.extend_from_slice(&(self.book.len() as u32).to_le_bytes());
        for f in &self.book {
            put_bytes(&mut out, f.path.as_bytes());
            put_bytes(&mut out, &f.bytes);
        }
        out
    }

    /// `None` when the buffer is cut, has bytes left over, or holds a name that is not UTF-8.
    pub fn decode(bytes: &[u8]) -> Option<Open> {
        let mut r = Reader(bytes);
        let program = match r.take(1)?[0] {
            0 => None,
            1 => Some((r.string()?, r.string()?)),
            _ => return None,
        };
        let mut packages = Vec::new();
        for _ in 0..r.u32()? {
            let label = r.string()?;
            let mut files = Vec::new();
            for _ in 0..r.u32()? {
                files.push(Doc {
                    path: r.string()?,
                    bytes: r.bytes()?.to_vec(),
                });
            }
            packages.push(PackageDoc { label, files });
        }
        let mut book = Vec::new();
        for _ in 0..r.u32()? {
            book.push(Doc {
                path: r.string()?,
                bytes: r.bytes()?.to_vec(),
            });
        }
        r.0.is_empty().then_some(Open {
            program,
            packages,
            book,
        })
    }
}
