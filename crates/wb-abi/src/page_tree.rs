//! A workbench file's page tree as the run worker hands it to the editor core (version 12, leaf 4jWnye): the
//! `.show(...)` cells of `[wb.page]` over the panes the report's views name. The editor core makes it the default
//! arrangement of those panes (`wb_core::page::workbench_layout`).

use crate::run::RunDecodeError;
use crate::wire::{Reader, Writer};

/// One cell of the page tree. A pane is named as the report's `views` name it, or is a fixed pane of the page
/// (`.editor`, `.diagnostics`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageCell {
    Pane(String),
    /// Left to right, each item with its share in thousandths (`10` in the file is `10_000`).
    Row(Vec<(u32, PageCell)>),
    /// Top to bottom, as a row.
    Column(Vec<(u32, PageCell)>),
    Tabs(Vec<PageCell>),
}

const PANE: u32 = 0;
const ROW: u32 = 1;
const COLUMN: u32 = 2;
const TABS: u32 = 3;

/// The deepest tree a report may carry: deeper is refused, so a forged one cannot exhaust the stack.
pub const MAX_DEPTH: usize = 32;

pub(crate) fn write_cell(w: &mut Writer, c: &PageCell) {
    match c {
        PageCell::Pane(name) => {
            w.word(PANE);
            w.str(name);
        }
        PageCell::Row(items) | PageCell::Column(items) => {
            w.word(if matches!(c, PageCell::Row(_)) { ROW } else { COLUMN });
            w.word(items.len() as u32);
            for (share, cell) in items {
                w.word(*share);
                write_cell(w, cell);
            }
        }
        PageCell::Tabs(items) => {
            w.word(TABS);
            w.word(items.len() as u32);
            for cell in items {
                write_cell(w, cell);
            }
        }
    }
}

pub(crate) fn read_cell(r: &mut Reader<'_>, depth: usize) -> Result<PageCell, RunDecodeError> {
    if depth > MAX_DEPTH {
        return Err(RunDecodeError::Corrupt("page depth"));
    }
    match r.word()? {
        PANE => Ok(PageCell::Pane(r.str()?)),
        tag @ (ROW | COLUMN) => {
            let n = r.count(12)?;
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                let share = r.word()?;
                items.push((share, read_cell(r, depth + 1)?));
            }
            Ok(if tag == ROW {
                PageCell::Row(items)
            } else {
                PageCell::Column(items)
            })
        }
        TABS => {
            let n = r.count(8)?;
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                items.push(read_cell(r, depth + 1)?);
            }
            Ok(PageCell::Tabs(items))
        }
        _ => Err(RunDecodeError::Corrupt("page cell")),
    }
}
