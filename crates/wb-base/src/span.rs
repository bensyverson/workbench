//! Spans in UTF-8 bytes and the map from them to UTF-16 offsets and lines.

/// A half-open range of UTF-8 byte offsets into one text: `start` inclusive, `end` exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span { start, end }
    }
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
    /// True when `offset` is inside the span; the end offset is not.
    pub fn contains(&self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }
    /// The smallest span covering both.
    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

/// A line from 1 and a column from 0 in UTF-16 code units, as the JS kit's `loc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loc {
    pub start: Position,
    pub end: Position,
}

/// A character whose UTF-8 and UTF-16 widths differ (everything outside ASCII).
struct Wide {
    byte: usize,
    utf16: usize,
    byte_len: usize,
    utf16_len: usize,
}

/// Maps byte offsets of one text to UTF-16 offsets, lines and columns, and back. It keeps
/// one entry per non-ASCII character and one per line, so it is small for mostly ASCII text.
pub struct OffsetMap {
    byte_len: usize,
    utf16_len: usize,
    wide: Vec<Wide>,
    line_starts: Vec<usize>,
}

impl OffsetMap {
    pub fn new(text: &str) -> OffsetMap {
        let mut wide = Vec::new();
        let mut line_starts = vec![0];
        let mut utf16 = 0;
        for (byte, c) in text.char_indices() {
            let (byte_len, utf16_len) = (c.len_utf8(), c.len_utf16());
            if byte_len != utf16_len {
                wide.push(Wide {
                    byte,
                    utf16,
                    byte_len,
                    utf16_len,
                });
            }
            utf16 += utf16_len;
            if c == '\n' {
                line_starts.push(byte + 1);
            }
        }
        OffsetMap {
            byte_len: text.len(),
            utf16_len: utf16,
            wide,
            line_starts,
        }
    }

    /// The UTF-16 offset of a byte offset; `None` past the end or inside a character.
    pub fn utf16(&self, byte: usize) -> Option<usize> {
        if byte > self.byte_len {
            return None;
        }
        let i = self.wide.partition_point(|w| w.byte <= byte);
        let Some(w) = i.checked_sub(1).map(|i| &self.wide[i]) else {
            return Some(byte);
        };
        let after = w.byte + w.byte_len;
        if byte < after {
            return (byte == w.byte).then_some(w.utf16);
        }
        Some(w.utf16 + w.utf16_len + (byte - after))
    }

    /// The byte offset of a UTF-16 offset; `None` past the end or between a surrogate pair.
    pub fn byte(&self, utf16: usize) -> Option<usize> {
        if utf16 > self.utf16_len {
            return None;
        }
        let i = self.wide.partition_point(|w| w.utf16 <= utf16);
        let Some(w) = i.checked_sub(1).map(|i| &self.wide[i]) else {
            return Some(utf16);
        };
        let after = w.utf16 + w.utf16_len;
        if utf16 < after {
            return (utf16 == w.utf16).then_some(w.byte);
        }
        Some(w.byte + w.byte_len + (utf16 - after))
    }

    /// Line (from 1) and column (UTF-16 units from 0) of a byte offset. Only `\n` ends a line.
    pub fn position(&self, byte: usize) -> Option<Position> {
        let u = self.utf16(byte)?;
        let line = self.line_starts.partition_point(|&s| s <= byte);
        let line_start = self.utf16(self.line_starts[line - 1])?;
        Some(Position {
            line: line as u32,
            column: (u - line_start) as u32,
        })
    }

    pub fn loc(&self, span: Span) -> Option<Loc> {
        Some(Loc {
            start: self.position(span.start)?,
            end: self.position(span.end)?,
        })
    }

    /// A span as `[start, end]` UTF-16 offsets.
    pub fn range16(&self, span: Span) -> Option<[usize; 2]> {
        Some([self.utf16(span.start)?, self.utf16(span.end)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_basics() {
        let s = Span::new(2, 5);
        assert_eq!(s.len(), 3);
        assert!(!s.is_empty());
        assert!(s.contains(2) && s.contains(4) && !s.contains(5) && !s.contains(1));
        assert!(Span::new(3, 3).is_empty());
        assert_eq!(Span::new(2, 5).join(Span::new(4, 9)), Span::new(2, 9));
        assert_eq!(Span::new(6, 8).join(Span::new(1, 2)), Span::new(1, 8));
    }

    #[test]
    fn ascii_text_is_identity() {
        let m = OffsetMap::new("ab\ncd");
        assert_eq!(m.utf16(0), Some(0));
        assert_eq!(m.utf16(4), Some(4));
        assert_eq!(m.utf16(5), Some(5));
        assert_eq!(m.utf16(6), None);
        assert_eq!(m.position(0), Some(Position { line: 1, column: 0 }));
        assert_eq!(m.position(2), Some(Position { line: 1, column: 2 }));
        assert_eq!(m.position(3), Some(Position { line: 2, column: 0 }));
        assert_eq!(m.position(5), Some(Position { line: 2, column: 2 }));
    }

    #[test]
    fn multibyte_text_counts_utf16_units() {
        // "é" is 2 bytes and 1 unit; "€" 3 bytes and 1 unit; "😀" 4 bytes and 2 units.
        let text = "é€😀x";
        let m = OffsetMap::new(text);
        assert_eq!(m.utf16(0), Some(0));
        assert_eq!(m.utf16(2), Some(1));
        assert_eq!(m.utf16(5), Some(2));
        assert_eq!(m.utf16(9), Some(4));
        assert_eq!(m.utf16(10), Some(5));
        assert_eq!(m.utf16(1), None, "inside é");
        assert_eq!(m.utf16(7), None, "inside 😀");
        assert_eq!(m.byte(0), Some(0));
        assert_eq!(m.byte(1), Some(2));
        assert_eq!(m.byte(2), Some(5));
        assert_eq!(m.byte(3), None, "between the surrogates");
        assert_eq!(m.byte(4), Some(9));
        assert_eq!(m.byte(5), Some(10));
        assert_eq!(m.byte(6), None);
    }

    #[test]
    fn round_trips_every_boundary() {
        let text = "a\né€\n😀b\n\nz";
        let m = OffsetMap::new(text);
        for (b, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let u = m.utf16(b).unwrap();
            assert_eq!(m.byte(u), Some(b));
            assert_eq!(text[..b].encode_utf16().count(), u);
        }
    }

    #[test]
    fn lines_and_columns_in_utf16() {
        let m = OffsetMap::new("é€\n😀b\n\nz");
        // Bytes: é 0-1, € 2-4, \n 5, 😀 6-9, b 10, \n 11, \n 12, z 13.
        assert_eq!(m.position(5), Some(Position { line: 1, column: 2 }));
        assert_eq!(m.position(6), Some(Position { line: 2, column: 0 }));
        assert_eq!(m.position(10), Some(Position { line: 2, column: 2 }));
        assert_eq!(m.position(12), Some(Position { line: 3, column: 0 }));
        assert_eq!(m.position(13), Some(Position { line: 4, column: 0 }));
        assert_eq!(m.position(14), Some(Position { line: 4, column: 1 }));
        assert_eq!(m.position(8), None, "inside 😀");
        let loc = m.loc(Span::new(2, 10)).unwrap();
        assert_eq!(loc.start, Position { line: 1, column: 1 });
        assert_eq!(loc.end, Position { line: 2, column: 2 });
        assert_eq!(m.range16(Span::new(2, 10)), Some([1, 5]));
        assert_eq!(m.range16(Span::new(2, 99)), None);
    }

    #[test]
    fn carriage_return_is_a_column_not_a_line() {
        let m = OffsetMap::new("a\r\nb");
        assert_eq!(m.position(1), Some(Position { line: 1, column: 1 }));
        assert_eq!(m.position(3), Some(Position { line: 2, column: 0 }));
    }

    #[test]
    fn empty_text() {
        let m = OffsetMap::new("");
        assert_eq!(m.utf16(0), Some(0));
        assert_eq!(m.position(0), Some(Position { line: 1, column: 0 }));
        assert_eq!(m.byte(1), None);
    }
}
