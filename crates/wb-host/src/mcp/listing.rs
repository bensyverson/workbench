//! `tools/list` with its pages, and what it says of a tool.

use super::params::{self, Mark};
use super::result::{Hint, hint};
use crate::caller::Listing;
use crate::tool::is_tool_name;
use std::collections::{BTreeMap, BTreeSet};
use wb_base::Value;

/// The most pages of a listing.
pub const MOST_PAGES: usize = 100;

/// The most bytes of a listing's replies, together.
pub const MOST_LIST_BYTES: usize = 4 * 1024 * 1024;

pub(crate) const UNREADABLE: &str = "its listing did not read";

#[derive(Clone, Debug)]
struct Entry {
    hint: Hint,
    marks: Vec<Mark>,
}

/// The tools a server lists, those no `Tool` could name left out.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tools(BTreeMap<String, Entry>);

impl Tools {
    pub(crate) fn listing(&self, tool: &str) -> Option<Listing> {
        self.0.get(tool).map(|entry| match entry.hint {
            Hint::ReadsOnly => Listing::ReadsOnly,
            Hint::SaysOtherwise => Listing::SaysOtherwise,
            Hint::Silent => Listing::Silent,
        })
    }

    pub(crate) fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    pub(crate) fn marks(&self, tool: &str) -> &[Mark] {
        self.0.get(tool).map_or(&[], |entry| &entry.marks)
    }
}

/// The listing as its pages come.
#[derive(Default)]
pub(crate) struct Pager {
    tools: Tools,
    pages: usize,
    bytes: usize,
    cursors: BTreeSet<String>,
    /// The names that some entry, listed or not, does not say only reads.
    doubted: BTreeSet<String>,
    /// Whether `x-mcp-header` is read, as it must be over HTTP.
    marked: bool,
}

impl Pager {
    pub(crate) fn marked() -> Pager {
        Pager {
            marked: true,
            ..Pager::default()
        }
    }

    /// Takes a page of `bytes` bytes: the cursor of the next, or `None` at the end.
    pub(crate) fn take(&mut self, result: &Value, bytes: usize) -> Result<Option<String>, &'static str> {
        self.pages += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes > MOST_LIST_BYTES {
            return Err("its listing passed the most bytes this place takes");
        }
        let complete = matches!(
            result.get("resultType").map(Value::as_str),
            None | Some(Some("complete"))
        );
        let tools = result.get("tools").and_then(Value::as_array).filter(|_| complete);
        for tool in tools.ok_or(UNREADABLE)? {
            self.add(tool);
        }
        match result.get("nextCursor") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(_)) if self.pages >= MOST_PAGES => {
                Err("its listing passed the most pages this place takes")
            }
            Some(Value::String(cursor)) if self.cursors.insert(cursor.clone()) => Ok(Some(cursor.clone())),
            Some(Value::String(_)) => Err("its listing gave a cursor twice"),
            Some(_) => Err(UNREADABLE),
        }
    }

    fn add(&mut self, tool: &Value) {
        let Some(name) = tool.get("name").and_then(Value::as_str).filter(|n| is_tool_name(n)) else {
            return;
        };
        let hint = hint(tool);
        if hint != Hint::ReadsOnly {
            self.doubted.insert(name.to_string());
        }
        let marks = match self.marked {
            true => params::marks(tool.get("inputSchema")),
            false => Some(Vec::new()),
        };
        let Some(marks) = marks else { return };
        match self.tools.0.get_mut(name) {
            // listed twice: a read only where both say so
            Some(entry) if entry.hint != hint => entry.hint = Hint::Silent,
            Some(_) => {}
            None => {
                self.tools.0.insert(name.to_string(), Entry { hint, marks });
            }
        }
    }

    pub(crate) fn finish(&mut self) -> Tools {
        for name in std::mem::take(&mut self.doubted) {
            if let Some(entry) = self.tools.0.get_mut(&name).filter(|e| e.hint == Hint::ReadsOnly) {
                entry.hint = Hint::Silent;
            }
        }
        std::mem::take(&mut self.tools)
    }
}
