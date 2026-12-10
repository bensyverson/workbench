//! A view that traps says so in words a person reads (leaf xCyZ7k): the stopped banner in the page's patches holds the
//! trap's kind, its meaning and where, never Rust's debug text; and when a later draw succeeds, the banner goes with it.
//! Driven through the patches themselves: `print pane=` reads a drawn view's own tree, which never holds the banner.

use std::collections::HashMap;
use wb_abi::{Patch, RunJob, schema::job_kind};
use wb_core::session_run::{SessionRun, Taken};

/// One step a second; the view traps on the state after a step (`x` is a fraction then) and draws whole again after it.
const FRACTION: &str = r#"bench 1
use view { Node, View, el, text }

record State { n: int, x: f64 }
pub builder Counter { step: int in 1...5 = 1 }
pub language Counter {
  fn clock(p: Counter) -> Clock { return .tick(seconds: 1) }
  fn init(p: Counter) -> State { return State(n: 0, x: 0.0) }
  fn step(st: inout State, p: Counter) {
    st.n += p.step
    if st.n == 2 { st.x = 1.5 }
  }
}
pub let counter = Counter()

pub ui Counter {
  fn board(st: State, p: Counter, v: View) -> Node {
    if st.n == 2 { return el(.div, .(), [text("{int(st.x)}")]) }
    return el(.div, .(), [text("n {st.n}")])
  }
}
"#;

/// The page's DOM as the patches built it: enough to say whether a node's text is still shown.
#[derive(Default)]
struct Dom {
    text: HashMap<u32, String>,
    kids: HashMap<u32, Vec<u32>>,
    parent: HashMap<u32, u32>,
}

impl Dom {
    fn apply(&mut self, patches: &[Patch]) {
        for p in patches {
            match p {
                Patch::Create { id, parent, .. } | Patch::CreateBefore { id, parent, .. } => {
                    self.add(*id, *parent);
                }
                Patch::TextNode { id, parent, text, .. } => {
                    self.add(*id, *parent);
                    self.text.insert(*id, text.clone());
                }
                Patch::Text { id, text } => {
                    self.text.insert(*id, text.clone());
                }
                Patch::Clear { id } => {
                    let kids = std::mem::take(self.kids.entry(*id).or_default());
                    for k in kids {
                        self.forget(k);
                    }
                }
                Patch::Remove { id } => {
                    let id = *id;
                    self.detach(id);
                    self.forget(id);
                }
                _ => {}
            }
        }
    }

    fn add(&mut self, id: u32, parent: u32) {
        self.kids.entry(parent).or_default().push(id);
        self.parent.insert(id, parent);
    }

    fn detach(&mut self, id: u32) {
        if let Some(p) = self.parent.get(&id) {
            self.kids.entry(*p).or_default().retain(|k| *k != id);
        }
    }

    fn forget(&mut self, id: u32) {
        for k in std::mem::take(self.kids.entry(id).or_default()) {
            self.forget(k);
        }
        self.text.remove(&id);
        self.parent.remove(&id);
    }

    fn says(&self, needle: &str) -> bool {
        self.text.values().any(|t| t.contains(needle))
    }

    fn all(&self) -> String {
        self.text.values().map(String::as_str).collect::<Vec<_>>().join("\n")
    }
}

/// Opens `FRACTION` and runs display frames until `dom` says `needle` (at most 600, ~10 s of clock), or `None`.
fn until(needle: &str) -> Dom {
    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "main.bench".into(),
        text: FRACTION.into(),
        files: Vec::new(),
        step: 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    assert_eq!(s.take(&job, None).taken, Taken::Opened);
    s.show_frame(0);
    let mut dom = Dom::default();
    for i in 0..600 {
        let f = s.display_frame(1000.0 + f64::from(i) * 1000.0 / 60.0);
        dom.apply(&f.patches);
        if dom.says(needle) {
            return dom;
        }
    }
    panic!("no node ever said {needle:?}");
}

#[test]
fn a_trapped_view_says_its_trap_in_words_a_person_reads() {
    let dom = until("stopped");
    assert!(dom.says("trap conversion"), "{}", dom.all());
    assert!(dom.says("does not fit"), "{}", dom.all());
    // where it happened: the trap's file, with a line
    assert!(dom.text.values().any(|t| t.contains("main.bench:")), "{}", dom.all());
    // never Rust's debug text
    assert!(!dom.says("Trap("));
    assert!(!dom.says("FileId("));
}

#[test]
fn a_later_draw_that_succeeds_takes_the_stopped_banner_off() {
    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "main.bench".into(),
        text: FRACTION.into(),
        files: Vec::new(),
        step: 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    assert_eq!(s.take(&job, None).taken, Taken::Opened);
    s.show_frame(0);
    let mut dom = Dom::default();
    let mut seen_banner = false;
    let mut frames = 0;
    for i in 0..600 {
        let f = s.display_frame(1000.0 + f64::from(i) * 1000.0 / 60.0);
        dom.apply(&f.patches);
        frames += 1;
        if dom.says("stopped") {
            seen_banner = true;
            break;
        }
    }
    assert!(seen_banner, "the view never trapped: {}", dom.all());
    // run on: the run steps past the trapping state and the view draws whole again
    for i in frames..frames + 120 {
        let f = s.display_frame(1000.0 + f64::from(i) * 1000.0 / 60.0);
        dom.apply(&f.patches);
    }
    assert!(!dom.says("trap conversion"), "the banner stayed: {}", dom.all());
    assert!(!dom.says("Trap("));
    // the banner itself is gone, whatever word it said
    assert!(!dom.says("stopped"), "{}", dom.all());
    // and the view it draws now is shown
    assert!(dom.says("n 4") || dom.says("n 3"), "{}", dom.all());
}
