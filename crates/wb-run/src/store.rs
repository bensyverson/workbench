//! Where a run that rebuilds from text keeps what it checked, and what it checks against.
//!
//! A `Program` borrows its `Checked` for as long as it lives, and a rewind before a rebuild brings
//! the older Program back, so every `Checked` a run makes must outlive the run. `Store` is an
//! append-only chain the host owns beside the run: it never moves or frees a node, so a reference
//! into it lasts as long as the store, with no `unsafe`. A long editing session grows it by one
//! `Checked` per distinct text tried; a host that needs the memory back starts a new store and a new
//! run from the log.

use bench_check::{Checked, SourceProvider};
use std::cell::OnceCell;
use std::collections::BTreeMap;

struct Node {
    ck: Checked,
    next: OnceCell<Box<Node>>,
}

/// An append-only store of checked programs.
#[derive(Default)]
pub struct Store {
    head: OnceCell<Box<Node>>,
}

impl Store {
    pub fn new() -> Store {
        Store::default()
    }

    /// Keeps `ck` for the life of the store.
    pub fn keep(&self, ck: Checked) -> &Checked {
        let mut slot = &self.head;
        loop {
            match slot.get() {
                Some(node) => slot = &node.next,
                None => {
                    let node = Box::new(Node {
                        ck,
                        next: OnceCell::new(),
                    });
                    return match slot.set(node) {
                        Ok(()) => slot.get().map(|n| &n.ck).expect("a node just set"),
                        Err(_) => unreachable!("the slot was empty and the store is single-threaded"),
                    };
                }
            }
        }
    }
}

/// What a run needs to rebuild from text: where the entry file is and what it says now, where every
/// other file comes from, the store, and each package's content key (kit/package's, for the build
/// key). Cheap to copy.
#[derive(Clone)]
pub struct Source<'a> {
    pub store: &'a Store,
    pub provider: &'a dyn SourceProvider,
    pub entry_path: &'a str,
    pub entry_text: &'a str,
    pub packages: BTreeMap<String, String>,
}

impl<'a> Source<'a> {
    pub fn new(
        store: &'a Store,
        provider: &'a dyn SourceProvider,
        entry_path: &'a str,
        entry_text: &'a str,
    ) -> Source<'a> {
        Source {
            store,
            provider,
            entry_path,
            entry_text,
            packages: BTreeMap::new(),
        }
    }

    /// Adds a package's content key.
    pub fn with_package(mut self, name: &str, content_key: &str) -> Source<'a> {
        self.packages.insert(name.to_string(), content_key.to_string());
        self
    }
}
