//! A node's place in source: a file and a byte range in that file's UTF-8 text.

use bench_check::FileId;
use std::fmt;
use wb_base::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SrcSpan {
    pub file: FileId,
    pub range: Span,
}

impl SrcSpan {
    pub fn new(file: u32, start: usize, end: usize) -> SrcSpan {
        SrcSpan {
            file: FileId(file),
            range: Span::new(start, end),
        }
    }
}

/// `@<file>:<start>..<end>`, the form the printer writes.
impl fmt::Display for SrcSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}:{}..{}", self.file.0, self.range.start, self.range.end)
    }
}
