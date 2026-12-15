//! A preview's page equals the committed text's rebuild (leaf 7ifUxY, project/2026-12-07-incremental-preview-design.md):
//! a slider, a part's Control with `to:` and a Grip each move a literal, and what the page shows while the gesture is held
//! (every pane's views and readouts, as the patches leave the page) is what a run that took the committed text as an edit
//! shows. The reference opens on the text the gesture began on and takes the committed text with `retext`, as the session
//! takes the editor's text after a commit.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use std::collections::BTreeMap;
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request, RunFile};
use wb_core::live::Commit;
use wb_core::live_bench::LiveBench;

/// The page as the patches leave it: each node's tag, attributes, properties, text and children, by id.
#[derive(Default)]
struct Page {
    nodes: BTreeMap<u32, Node>,
}

#[derive(Default, Clone)]
struct Node {
    parent: Option<u32>,
    tag: String,
    attrs: BTreeMap<String, String>,
    props: BTreeMap<String, String>,
    text: String,
    kids: Vec<u32>,
}

impl Page {
    fn node(&mut self, id: u32) -> &mut Node {
        self.nodes.entry(id).or_default()
    }

    fn detach(&mut self, id: u32) {
        if let Some(p) = self.nodes.get(&id).and_then(|n| n.parent) {
            self.node(p).kids.retain(|k| *k != id);
        }
    }

    fn drop_tree(&mut self, id: u32) {
        if let Some(n) = self.nodes.remove(&id) {
            for k in n.kids {
                self.drop_tree(k);
            }
        }
    }

    fn insert(&mut self, id: u32, parent: u32, before: u32) {
        self.detach(id);
        self.node(id).parent = Some(parent);
        let kids = &mut self.node(parent).kids;
        match kids.iter().position(|k| *k == before).filter(|_| before != 0) {
            Some(at) => kids.insert(at, id),
            None => kids.push(id),
        }
    }

    fn apply(&mut self, patches: &[Patch]) {
        for p in patches {
            match p {
                Patch::Create { id, parent, tag, .. } => {
                    self.drop_tree(*id);
                    self.node(*id).tag = tag.clone();
                    self.insert(*id, *parent, 0);
                }
                Patch::CreateBefore {
                    id,
                    parent,
                    before,
                    tag,
                    ..
                } => {
                    self.drop_tree(*id);
                    self.node(*id).tag = tag.clone();
                    self.insert(*id, *parent, *before);
                }
                Patch::TextNode {
                    id,
                    parent,
                    before,
                    text,
                } => {
                    self.drop_tree(*id);
                    self.node(*id).tag = "#text".into();
                    self.node(*id).text = text.clone();
                    self.insert(*id, *parent, *before);
                }
                Patch::Move { id, parent, before } => self.insert(*id, *parent, *before),
                Patch::Attr { id, name, value } => {
                    self.node(*id).attrs.insert(name.clone(), value.clone());
                }
                Patch::RemoveAttr { id, name } => {
                    self.node(*id).attrs.remove(name);
                }
                Patch::Prop { id, name, value } => {
                    self.node(*id).props.insert(name.clone(), value.clone());
                }
                Patch::Text { id, text } => {
                    let kids = std::mem::take(&mut self.node(*id).kids);
                    for k in kids {
                        self.drop_tree(k);
                    }
                    self.node(*id).text = text.clone();
                }
                Patch::Clear { id } => {
                    let kids = std::mem::take(&mut self.node(*id).kids);
                    for k in kids {
                        self.drop_tree(k);
                    }
                    self.node(*id).text.clear();
                }
                Patch::Remove { id } => {
                    self.detach(*id);
                    self.drop_tree(*id);
                }
                Patch::Listen { .. }
                | Patch::Editor { .. }
                | Patch::MarkBox { .. }
                | Patch::UnmarkBox { .. }
                | Patch::Pixels { .. } => {}
            }
        }
    }

    /// The page as text, without node ids (a view's diff hands out ids as it goes): each tree under a node no patch made.
    fn show(&self) -> String {
        let mut out = String::new();
        for (id, n) in &self.nodes {
            if n.parent.is_none() {
                out.push_str(&format!("host {id}\n"));
                self.show_node(*id, 1, &mut out);
            }
        }
        out
    }

    fn show_node(&self, id: u32, depth: usize, out: &mut String) {
        let Some(n) = self.nodes.get(&id) else { return };
        out.push_str(&format!(
            "{}{} {:?} {:?} {:?}\n",
            "  ".repeat(depth),
            n.tag,
            n.attrs,
            n.props,
            n.text
        ));
        for k in &n.kids {
            self.show_node(*k, depth + 1, out);
        }
    }
}

fn ev(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 500.0,
        y: 500.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: value.into(),
        under: vec![],
    }
}

fn at(kind: u32, node: u32, x: f32, y: f32) -> Event {
    Event {
        x,
        y,
        ..ev(kind, node, "")
    }
}

fn answer_of(request: &Request) -> Vec<u8> {
    let Request::Measure { bytes, .. } = request else {
        panic!("not a measure request");
    };
    let job = MeasureJob::decode(bytes).expect("a job");
    MeasureAnswer {
        job: job.job,
        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
    }
    .encode()
}

/// A workbench on the page: its run and the page its patches drew.
struct Shown {
    b: LiveBench,
    page: Page,
    /// Every patch, in order, for finding the nodes a test acts on.
    all: Vec<Patch>,
    /// The size the page gives each panel.
    size: (f32, f32),
}

impl Shown {
    fn open(name: &str, text: &str, files: &[RunFile]) -> Shown {
        let b = LiveBench::open(name, text, files)
            .expect("composes")
            .expect("holds a workbench");
        let mut s = Shown {
            b,
            page: Page::default(),
            all: Vec::new(),
            size: (400.0, 300.0),
        };
        s.draw();
        s
    }

    /// The page drawn from nothing on the run as it is: every pane shown, each panel given its size.
    fn draw(&mut self) {
        let shown = self.b.show();
        self.take(shown);
        self.size_panels();
    }

    /// The panels' boxes, by the class the page gives them.
    fn panels(&self) -> Vec<u32> {
        self.all
            .iter()
            .filter_map(|p| match p {
                Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == "wb-panel") => {
                    Some(*id)
                }
                _ => None,
            })
            .collect()
    }

    /// Gives each panel the page's size for it; how many patches that drew.
    fn size_panels(&mut self) -> usize {
        let before = self.all.len();
        for host in self.panels() {
            let sized = Event {
                box_w: self.size.0,
                box_h: self.size.1,
                ..ev(event::RESIZE, host, "")
            };
            let p = self.b.event(&sized);
            self.take(p);
        }
        self.all.len() - before
    }

    /// The page drawn afresh on the run as it is.
    fn reshown(&mut self) -> String {
        self.page = Page::default();
        self.draw();
        self.page.show()
    }

    /// Applies `patches`, then answers every measure request the page was asked.
    fn take(&mut self, patches: Vec<Patch>) {
        self.page.apply(&patches);
        self.all.extend(patches);
        for _ in 0..40 {
            let Some(request) = self.b.take_request() else { break };
            let drawn = self.b.measured(&answer_of(&request)).expect("a readable answer");
            self.page.apply(&drawn);
            self.all.extend(drawn);
        }
    }

    fn event(&mut self, e: &Event) {
        let p = self.b.event(e);
        self.take(p);
    }

    fn frame(&mut self) {
        let p = self.b.frame(0.016);
        self.take(p);
    }

    fn retext(&mut self, text: &str) {
        let p = self.b.retext(text).expect("the committed text is taken in place");
        self.take(p);
    }
}

/// `text` with the commit applied, as the editor core applies it.
fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

/// The page while the gesture is held and after its release, each against the reference: the text the gesture began on,
/// opened and shown alike, taking the committed text.
fn equals_the_commit(name: &str, base: &str, files: &[RunFile], held: String, after: String, commit: &Commit) {
    let text = apply(base, commit);
    assert_ne!(text, base, "the gesture moved a literal");
    let mut r = Shown::open(name, base, files);
    let before = r.page.show();
    r.retext(&text);
    let want = r.page.show();
    assert_ne!(before, want, "the committed text changes what the page shows");
    // the rebuild's patches leave what the page shows when it is drawn afresh on the same run, so a view the rebuild did
    // not draw again is not taken for the truth
    assert_eq!(want, r.reshown(), "the rebuild's page is the page drawn afresh");
    assert_eq!(held, want, "the page while the gesture is held is the committed text's");
    assert_eq!(after, want, "the page after the release is the committed text's");
}

/// The node of the range input labeled `label` (a slider's `aria-label`).
fn range_labeled(all: &[Patch], label: &str) -> u32 {
    let ranges: Vec<u32> = all
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect();
    all.iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "data-slider" && value == label && ranges.contains(id) => {
                Some(*id)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no range for the param `{label}`"))
}

#[test]
fn a_sliders_preview_shows_what_the_committed_text_shows() {
    let files = run_files();
    let mut a = Shown::open("lens-bench.bench", WORKBENCH, &files);
    let fnumber = range_labeled(&a.all, "fnumber");
    for v in ["2.8", "5.6"] {
        a.event(&ev(event::INPUT, fnumber, v));
    }
    a.frame();
    let held = a.page.show();
    a.event(&ev(event::CHANGE_VALUE, fnumber, "5.6"));
    let commit = a.b.take_commits().pop().expect("the release commits");
    let after = a.page.show();
    equals_the_commit("lens-bench.bench", WORKBENCH, &files, held, after, &commit);
}

const CAMERA: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/camera.bench");
const LENSBENCH: &str =
    include_str!("../../../../crates/fixtures/workbench-page/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/packages/scene/scene.bench");

/// The camera workbench's files, its lens package given a Control that plays its first surface's radius.
fn camera_files() -> Vec<RunFile> {
    let at = "  /// Slide\n  /// Moves the lens along its axis.\n";
    assert!(LENSBENCH.contains(at), "the lens package's ui block moved");
    let control = "  /// Front radius\n  control rfront = .number(to: (p) => p.surface[0].radius, step: 1.0)\n";
    let lens = LENSBENCH.replace(at, &format!("{control}{at}"));
    let file = |path: &str, text: &str| RunFile {
        path: path.into(),
        bytes: text.into(),
        pkg: 0,
    };
    vec![
        file("lensbench/lensbench.bench", &lens),
        file("scene/scene.bench", SCENE),
    ]
}

/// The input of the Control labeled `label` in the `.controls` form: the first input made after the label's text.
fn control_input(all: &[Patch], label: &str) -> u32 {
    let at = all
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == label))
        .unwrap_or_else(|| panic!("no Control labeled `{label}`"));
    all[at..]
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } if tag == "input" => Some(*id),
            _ => None,
        })
        .expect("the label has an input")
}

#[test]
fn a_to_controls_preview_shows_what_the_committed_text_shows() {
    let files = camera_files();
    let mut a = Shown::open("camera.bench", CAMERA, &files);
    let radius = control_input(&a.all, "Front radius");
    for v in ["58", "55"] {
        a.event(&ev(event::INPUT, radius, v));
    }
    a.frame();
    let held = a.page.show();
    a.event(&ev(event::CHANGE_VALUE, radius, "55"));
    let commit = a.b.take_commits().pop().expect("the release commits");
    let after = a.page.show();
    equals_the_commit("camera.bench", CAMERA, &files, held, after, &commit);
}

/// The ids of the dots that listen for a press: the cross-section's handles.
fn handles(patches: &[Patch]) -> Vec<u32> {
    let dots: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "circle" => Some(*id),
            _ => None,
        })
        .collect();
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN && dots.contains(id) => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_grips_preview_shows_what_the_committed_text_shows() {
    let files = run_files();
    let mut a = Shown::open("lens-bench.bench", WORKBENCH, &files);
    let h = *handles(&a.all).first().expect("the cross-section has a handle");
    a.event(&at(event::POINTER_DOWN, h, 500.0, 500.0));
    a.event(&at(event::POINTER_MOVE, h, 520.0, 500.0));
    a.frame();
    a.event(&at(event::POINTER_MOVE, h, 540.0, 500.0));
    a.frame();
    let held = a.page.show();
    a.event(&at(event::POINTER_UP, h, 540.0, 500.0));
    let commit = a.b.take_commits().pop().expect("the release commits");
    let after = a.page.show();
    equals_the_commit("lens-bench.bench", WORKBENCH, &files, held, after, &commit);
}

/// The reference for a page the preview moved on: the text the preview began on, given the text in force as an edit, then
/// `then`; it must equal the same run drawn afresh.
fn reference(base: &str, files: &[RunFile], preview: &str, then: impl FnOnce(&mut Shown)) -> String {
    let mut r = Shown::open("lens-bench.bench", base, files);
    r.retext(preview);
    then(&mut r);
    let want = r.page.show();
    assert_eq!(want, r.reshown(), "the reference's page is the page drawn afresh");
    want
}

#[test]
fn a_resize_after_a_preview_solves_the_panels_again() {
    let files = run_files();
    let mut a = Shown::open("lens-bench.bench", WORKBENCH, &files);
    let fnumber = range_labeled(&a.all, "fnumber");
    a.event(&ev(event::INPUT, fnumber, "5.6"));
    a.frame();
    a.size = (640.0, 260.0);
    assert!(a.size_panels() > 0, "a new size solves the panels again");
    a.frame();
    let preview = a.b.in_force().to_owned();
    let want = reference(WORKBENCH, &files, &preview, |r| {
        r.size = (640.0, 260.0);
        r.size_panels();
    });
    assert_eq!(
        a.page.show(),
        want,
        "the page after the resize is the committed text's at that size"
    );
}

#[test]
fn a_measure_answer_after_a_preview_draws_the_panels_it_waited_for() {
    let files = run_files();
    let mut a = Shown::open("lens-bench.bench", WORKBENCH, &files);
    let fnumber = range_labeled(&a.all, "fnumber");
    // the event's patches, with its measure requests left unanswered
    let p = a.b.event(&ev(event::INPUT, fnumber, "11.5"));
    a.page.apply(&p);
    a.all.extend(p);
    let mut answered = 0;
    for _ in 0..40 {
        let Some(request) = a.b.take_request() else { break };
        let drawn = a.b.measured(&answer_of(&request)).expect("a readable answer");
        answered += drawn.len();
        a.page.apply(&drawn);
        a.all.extend(drawn);
        let f = a.b.frame(0.016);
        a.page.apply(&f);
    }
    assert!(
        answered > 0,
        "the preview's new readouts wait for widths, and the answer draws them"
    );
    let preview = a.b.in_force().to_owned();
    let want = reference(WORKBENCH, &files, &preview, |_| {});
    assert_eq!(a.page.show(), want, "the answered page is the committed text's");
}

#[test]
fn a_package_edit_after_a_preview_draws_the_views_again() {
    let files = run_files();
    let edited: Vec<RunFile> = files
        .iter()
        .map(|f| {
            let mut f = f.clone();
            if f.path == "lensbench/section.bench" {
                let text = f.text().expect("a module");
                assert!(text.contains("mm diagonal"), "the section's sensor label moved");
                f.bytes = text.replace("mm diagonal", "millimeters diagonal").into_bytes();
            }
            f
        })
        .collect();
    let mut a = Shown::open("lens-bench.bench", WORKBENCH, &files);
    let fnumber = range_labeled(&a.all, "fnumber");
    a.event(&ev(event::INPUT, fnumber, "5.6"));
    a.event(&ev(event::CHANGE_VALUE, fnumber, "5.6"));
    let commit = a.b.take_commits().pop().expect("the release commits");
    let text = apply(WORKBENCH, &commit);
    let p =
        a.b.retext_files(&text, &edited)
            .expect("a package edit is taken in place");
    a.take(p);
    let held = a.page.show();
    assert!(
        held.contains("millimeters"),
        "the cross-section is drawn on the edited package"
    );
    let want = reference(WORKBENCH, &files, &text, |r| {
        let p =
            r.b.retext_files(&text, &edited)
                .expect("a package edit is taken in place");
        r.take(p);
    });
    assert_eq!(held, want, "the page after the package edit is the edited files'");
}
