//! The editor's mark: the source range a run's step named (the Debugger's current step), painted as one more highlight
//! span. Spans are sorted and never overlap, so the mark takes its range from the ones it cuts instead of lying over them.

use wb_abi::Span16;
use wb_abi::schema::span_kind;

/// A mark, as the run worker asked for it: a file's UTF-16 range and the hash of the text it is against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub file: String,
    pub start: u32,
    pub end: u32,
    pub hash: u32,
}

/// `spans` (sorted, not overlapping) with `start..end` made one `MARK` span: the spans that lie inside it are gone, the
/// ones it cuts keep their outside parts.
pub fn carve(spans: Vec<Span16>, start: u32, end: u32) -> Vec<Span16> {
    let mut out = Vec::with_capacity(spans.len() + 2);
    let mut after = Vec::new();
    for s in spans {
        if s.end <= start {
            out.push(s);
        } else if s.start >= end {
            after.push(s);
        } else {
            if s.start < start {
                out.push(Span16 { end: start, ..s });
            }
            if s.end > end {
                after.push(Span16 { start: end, ..s });
            }
        }
    }
    out.push(Span16 {
        start,
        end,
        kind: span_kind::MARK,
    });
    out.extend(after);
    out
}
