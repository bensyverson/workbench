//! What a build key reads off a file's text, kept by the text (leaf 7ifUxY). A key parses every
//! package file it covers three times (the packages it `use`s, its `ui` blocks taken out, then its
//! declarations hashed), for each part, at every rebuild; a slider's preview rebuilds on each move
//! while the package files stay the same. Each is a pure function of the text, so a text seen
//! before gives what it gave then.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The most texts kept of each kind; past it the memo starts again (a workbench's files are far fewer).
const KEEP: usize = 512;

/// One kind of answer, by the text it was made from.
struct Memo<T> {
    by_text: HashMap<String, Rc<T>>,
    /// How many answers were made rather than found: what a test reads to see the memo hit.
    made: u64,
}

impl<T> Default for Memo<T> {
    fn default() -> Self {
        Memo {
            by_text: HashMap::new(),
            made: 0,
        }
    }
}

impl<T> Memo<T> {
    fn get_or(&mut self, text: &str, make: impl FnOnce(&str) -> T) -> Rc<T> {
        if let Some(v) = self.by_text.get(text) {
            return v.clone();
        }
        if self.by_text.len() >= KEEP {
            self.by_text.clear();
        }
        self.made += 1;
        let v = Rc::new(make(text));
        self.by_text.insert(text.to_string(), v.clone());
        v
    }
}

thread_local! {
    static BARE: RefCell<Memo<(String, String)>> = RefCell::new(Memo::default());
    static DECLS: RefCell<Memo<Vec<(String, String)>>> = RefCell::new(Memo::default());
    static USES: RefCell<Memo<Vec<String>>> = RefCell::new(Memo::default());
}

/// `make(text)` (a text without its `ui` blocks, and that text's hash), from the memo when `text`
/// was seen before.
pub(crate) fn bare(text: &str, make: impl FnOnce(&str) -> (String, String)) -> Rc<(String, String)> {
    BARE.with(|m| m.borrow_mut().get_or(text, make))
}

/// `make(text)` (each declaration's id within its file and its hash), from the memo when `text`
/// was seen before.
pub(crate) fn decls(text: &str, make: impl FnOnce(&str) -> Vec<(String, String)>) -> Rc<Vec<(String, String)>> {
    DECLS.with(|m| m.borrow_mut().get_or(text, make))
}

/// `make(text)` (the packages `text` `use`s), from the memo when `text` was seen before.
pub(crate) fn uses(text: &str, make: impl FnOnce(&str) -> Vec<String>) -> Rc<Vec<String>> {
    USES.with(|m| m.borrow_mut().get_or(text, make))
}

/// How many answers each memo made (`bare`, `decls`, `uses`) rather than found.
#[cfg(test)]
pub(crate) fn made() -> (u64, u64, u64) {
    (
        BARE.with(|m| m.borrow().made),
        DECLS.with(|m| m.borrow().made),
        USES.with(|m| m.borrow().made),
    )
}
