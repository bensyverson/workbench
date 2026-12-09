//! The text of a logged rebuild, held once. A rebuild input names the whole entry file, the workbench's log and each
//! part's log and plans all carry it, and a drag logs one per frame (text80, I7QMlM). A `Text` is a shared handle:
//! clones are free; a text seen before (and still held) is the same allocation; a text that differs from an earlier
//! whole one by one span (a literal dragged) holds only that span, as a patch on it (the way a package-file Version
//! does, c252de4b). Nothing here is serialized: a record writes the text out whole.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

/// Under this many bytes a text is held whole: a patch would save less than it costs.
const PATCH_FROM: usize = 1024;
/// The table is swept of dead entries when it passes this many (or twice what its last sweep left).
const SWEEP_AT: usize = 4096;

enum Repr {
    Whole(Box<str>),
    /// `base[..prefix]`, `mid`, then the last `suffix` bytes of `base`; `base` is always whole.
    Patch {
        base: Rc<Inner>,
        prefix: usize,
        suffix: usize,
        mid: Box<str>,
    },
}

struct Inner {
    hash: u64,
    len: usize,
    repr: Repr,
}

impl Inner {
    fn whole(&self) -> &str {
        match &self.repr {
            Repr::Whole(s) => s,
            Repr::Patch { .. } => unreachable!("a patch's base is whole"),
        }
    }

    /// The pieces the text is read from, in order.
    fn pieces(&self) -> [&str; 3] {
        match &self.repr {
            Repr::Whole(s) => [s, "", ""],
            Repr::Patch {
                base,
                prefix,
                suffix,
                mid,
            } => {
                let b = base.whole();
                [&b[..*prefix], mid, &b[b.len() - suffix..]]
            }
        }
    }

    fn is_str(&self, s: &str) -> bool {
        if self.len != s.len() {
            return false;
        }
        let mut rest = s;
        for p in self.pieces() {
            let Some(r) = rest.strip_prefix(p) else {
                return false;
            };
            rest = r;
        }
        true
    }
}

/// An entry text, shared. Equal texts compare by content; `get` reads it.
#[derive(Clone)]
pub struct Text(Rc<Inner>);

#[derive(Default)]
struct Table {
    by_hash: HashMap<u64, Weak<Inner>>,
    /// The latest text held whole: the one a new text is tried as a patch on.
    base: Option<Weak<Inner>>,
    /// The size the next sweep waits for: twice what the last one left, and never under `SWEEP_AT`, so a table of live
    /// texts is not swept on every new one.
    sweep_at: usize,
    #[cfg(test)]
    sweeps: usize,
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::new(Table::default());
}

fn hash_of(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// How `s` differs from `base`: the bytes they share at the start and at the end, kept to char boundaries.
fn shared_ends(base: &str, s: &str) -> (usize, usize) {
    let (a, b) = (base.as_bytes(), s.as_bytes());
    let mut prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !(base.is_char_boundary(prefix) && s.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let room = a.len().min(b.len()) - prefix;
    let mut suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(room)
        .take_while(|(x, y)| x == y)
        .count();
    while !(base.is_char_boundary(a.len() - suffix) && s.is_char_boundary(b.len() - suffix)) {
        suffix -= 1;
    }
    (prefix, suffix)
}

impl Text {
    /// The text `s`: the one already held when there is one, else a patch on the latest whole text when that is
    /// much smaller, else its own copy.
    pub fn new(s: &str) -> Text {
        let hash = hash_of(s);
        TABLE.with(|t| {
            let mut t = t.borrow_mut();
            if let Some(held) = t.by_hash.get(&hash).and_then(Weak::upgrade)
                && held.is_str(s)
            {
                return Text(held);
            }
            let base = t.base.as_ref().and_then(Weak::upgrade);
            let patch = base.filter(|_| s.len() >= PATCH_FROM).and_then(|b| {
                let (prefix, suffix) = shared_ends(b.whole(), s);
                let mid = &s[prefix..s.len() - suffix];
                (mid.len() * 2 < s.len()).then(|| Repr::Patch {
                    base: b,
                    prefix,
                    suffix,
                    mid: mid.into(),
                })
            });
            let whole = patch.is_none();
            let inner = Rc::new(Inner {
                hash,
                len: s.len(),
                repr: patch.unwrap_or_else(|| Repr::Whole(s.into())),
            });
            if whole && s.len() >= PATCH_FROM {
                t.base = Some(Rc::downgrade(&inner));
            }
            if t.by_hash.len() >= t.sweep_at.max(SWEEP_AT) {
                t.by_hash.retain(|_, w| w.strong_count() > 0);
                t.sweep_at = 2 * t.by_hash.len();
                #[cfg(test)]
                {
                    t.sweeps += 1;
                }
            }
            t.by_hash.insert(hash, Rc::downgrade(&inner));
            Text(inner)
        })
    }

    /// The text itself: borrowed when held whole, made when held as a patch.
    pub fn get(&self) -> Cow<'_, str> {
        match &self.0.repr {
            Repr::Whole(s) => Cow::Borrowed(s),
            Repr::Patch { .. } => Cow::Owned(self.0.pieces().concat()),
        }
    }

    pub fn len(&self) -> usize {
        self.0.len
    }

    pub fn is_empty(&self) -> bool {
        self.0.len == 0
    }

    /// Whether this is `s`, without making the text.
    pub fn is(&self, s: &str) -> bool {
        self.0.is_str(s)
    }

    /// The bytes this handle's own allocation holds (not its base's).
    pub fn own_bytes(&self) -> usize {
        match &self.0.repr {
            Repr::Whole(s) => s.len(),
            Repr::Patch { mid, .. } => mid.len(),
        }
    }

    /// The bytes held for `texts` together: each distinct allocation once, and the whole text a patch stands on.
    pub fn held_bytes<'t>(texts: impl IntoIterator<Item = &'t Text>) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut total = 0;
        for t in texts {
            let mut at = Some(&t.0);
            while let Some(i) = at {
                if !seen.insert(Rc::as_ptr(i)) {
                    break;
                }
                total += match &i.repr {
                    Repr::Whole(s) => s.len(),
                    Repr::Patch { mid, .. } => mid.len(),
                };
                at = match &i.repr {
                    Repr::Patch { base, .. } => Some(base),
                    Repr::Whole(_) => None,
                };
            }
        }
        total
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
            || (self.0.hash == other.0.hash && self.0.len == other.0.len && self.0.is_str(&other.get()))
    }
}

impl Eq for Text {}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.get(), f)
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Text::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(tag: &str) -> String {
        format!("{}{tag}{}", "a".repeat(2000), "z".repeat(2000))
    }

    #[test]
    fn a_text_held_is_the_same_allocation() {
        let (a, b) = (Text::new(&big("1")), Text::new(&big("1")));
        assert!(Rc::ptr_eq(&a.0, &b.0));
    }

    #[test]
    fn a_changed_span_is_a_patch_that_reads_back_whole() {
        let a = Text::new(&big("1"));
        let b = Text::new(&big("22"));
        assert_eq!(&*b.get(), big("22"));
        assert!(b.own_bytes() < 8, "{}", b.own_bytes());
        assert!(b.is(&big("22")) && !b.is(&big("2")) && !a.is(&big("22")));
        assert_ne!(a, b);
        assert_eq!(b, Text::new(&big("22")));
    }

    #[test]
    fn multibyte_edges_stay_on_char_boundaries() {
        let base = format!("{}é{}", "é".repeat(1500), "é".repeat(1500));
        let a = Text::new(&base);
        let changed = format!("{}ê{}", "é".repeat(1500), "é".repeat(1500));
        let b = Text::new(&changed);
        assert_eq!(&*a.get(), base);
        assert_eq!(&*b.get(), changed);
    }

    /// revC81: with more texts alive than `SWEEP_AT`, a sweep frees nothing, so the next sweep waits for the table to
    /// grow again; a sweep on every new text would make a long session's edits quadratic.
    #[test]
    fn a_table_of_live_texts_is_not_swept_on_every_new_text() {
        let live: Vec<Text> = (0..3 * SWEEP_AT).map(|i| Text::new(&format!("live {i}"))).collect();
        let sweeps = TABLE.with(|t| t.borrow().sweeps);
        assert!(sweeps < 8, "{sweeps} sweeps for {} live texts", live.len());
        // a dead text is still swept away in time
        drop(live);
        for i in 0..3 * SWEEP_AT {
            Text::new(&format!("next {i}"));
        }
        assert!(TABLE.with(|t| t.borrow().by_hash.len()) <= 2 * SWEEP_AT + 1);
    }

    #[test]
    fn short_and_unrelated_texts_are_held_whole() {
        let a = Text::new("short");
        assert_eq!(a.own_bytes(), 5);
        let _base = Text::new(&big("1"));
        let other = "q".repeat(5000);
        assert_eq!(Text::new(&other).own_bytes(), 5000);
    }
}
