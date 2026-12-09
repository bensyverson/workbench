//! A Program with one handle for each Grip kind in a framed view whose y runs up, a run that rebuilds
//! from its text (wb-run), and the host a drag needs over both: bench-eval's write-back, the checker's
//! ranges and `rebuild_now`. Not a founding example: a lens-like bench with a bounded list of
//! surfaces, a movable point, an angle and a zoom.

use bench_check::{Checked, FileId, MemorySources, check};
use bench_eval::{Budget, Literal, Outcome, Program};
use wb_abi::schema::VIEW_NODE_BASE;
use wb_run::{Run, RunOptions, Source};
use wb_ui::dom::DomNode;
use wb_ui::events::{Phase, PointerEvent};
use wb_ui::grip_math::Bounds;
use wb_ui::grip_target::{GripMove, read_move, target_bounds};
use wb_ui::grips::{Basis, FileEdit, GripHost, Refusal};
use wb_ui::lower::Options;
use wb_ui::node::Extent;
use wb_ui::read::Reader;
use wb_ui::view::View;

pub const TEXT: &str = r#"bench 1
use view { Node, Extent, el, grip }

record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record Mark { n: int = 0 }
let spare: f64 in -500...500 = 2.0
pub builder Lens {
  gap: f64 in 0...5 = 1.0,
  px: f64 in 0...100 = 20.0,
  py: f64 in 0...100 = 30.0,
  angle: f64 in -180...180 = 10.0,
  zoom: f64 in 0.5...4.0 = 1.0,
  count: int in 1...9 = 3,
  steps: int = 4,
  speed: Param<f64>,
  surface: [Surface],
}
pub language Lens {
  fn clock(p: Lens) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Lens) -> Mark { return Mark() }
  fn step(st: inout Mark, p: Lens) { st.n += 1 }
}
pub let lens = Lens().gap(1.5).px(20.0).py(30.0).angle(10.0).zoom(1.0).count(3).steps(4).speed(param(2.0, in: 0...10)).surface(radius: 40.0, thickness: 2.0).surface(radius: 60.0).surface(radius: spare)

fn handles_p(p: Lens) -> Node {
  return el(.svg, .(), [
    el(.line, .(x1: 0.0, y1: 0.0, x2: 100.0, y2: 0.0), []),
    el(.circle, .(at: vec2(40.0, 0.0), r: 6.0, on: grip(.length(to: p.surface[0].radius, axis: vec2(1.0, 0.0)))), []),
    el(.circle, .(at: vec2(60.0, 0.0), r: 6.0, on: grip(.length(to: p.surface[1].radius, axis: vec2(1.0, 0.0), step: 0.5))), []),
    el(.circle, .(at: vec2(2.0, 0.0), r: 6.0, on: grip(.length(to: p.surface[2].radius, axis: vec2(1.0, 0.0)))), []),
    el(.circle, .(at: vec2(20.0, 30.0), r: 6.0, on: grip(.translate(x: p.px, y: p.py))), []),
    el(.circle, .(at: vec2(50.0, 50.0), r: 5.0, on: grip(.rotate(to: p.angle, center: vec2(0.0, 0.0), unit: .deg))), []),
    el(.circle, .(at: vec2(20.0, 20.0), r: 5.0, on: grip(.scale(to: p.zoom, center: vec2(0.0, 0.0)))), []),
    el(.circle, .(at: vec2(5.0, 40.0), r: 5.0, on: grip(.length(to: p.speed.value, axis: vec2(1.0, 0.0)))), []),
    el(.circle, .(at: vec2(10.0, 80.0), r: 5.0, on: grip(.length(to: p.gap, axis: vec2(0.0, 1.0)))), []),
  ])
}
fn handles() -> Node { return handles_p(lens) }
fn extent() -> Extent { return Extent(min: vec2(0.0, -100.0), max: vec2(100.0, 100.0), y: .up) }
"#;

/// The box the view is drawn in: 2 pixels to a frame unit, so frame (x, y) is at pixel (2x, 200 - y).
pub const BOX: [f64; 2] = [200.0, 400.0];

/// The pixel of a frame point in `BOX`, whose frame runs y up from -100 to 100.
pub fn px(frame: [f64; 2]) -> [f64; 2] {
    [frame[0] * 2.0, (100.0 - frame[1]) * 2.0]
}

/// What a test needs of the checked text, which `Run` and `Program` borrow for the life of the test.
pub struct Cache {
    pub provider: &'static MemorySources,
    base: String,
    ck: &'static Checked,
    program: Program<'static>,
}

/// A test's checked text, leaked for the life of the test.
fn checked_for(provider: &'static MemorySources, text: &str) -> &'static Checked {
    Box::leak(Box::new(check("main.bench", text, provider)))
}

pub struct Rig {
    pub run: Run<'static>,
    pub cache: Cache,
    pub rebuilds: usize,
    pub view: View,
    pub extent: Extent,
    pub dom_ck: &'static Checked,
}

impl Rig {
    pub fn new() -> Rig {
        let provider: &'static MemorySources = Box::leak(Box::new(MemorySources::new()));
        let text: &'static str = Box::leak(TEXT.to_owned().into_boxed_str());
        let source = Source::new(provider, "main.bench", text);
        let run = Run::start_source(&source, "lens", RunOptions::default()).expect("starts");
        let ck = checked_for(provider, TEXT);
        assert!(ck.ok(), "{:?}", ck.codes());
        let program = Program::new(ck, Budget::default()).expect("builds");
        let mut rig = Rig {
            run,
            cache: Cache {
                provider,
                base: TEXT.to_owned(),
                ck,
                program,
            },
            rebuilds: 0,
            view: View::new(0, VIEW_NODE_BASE, 100_000),
            extent: Extent {
                min: [0.0, -100.0],
                max: [100.0, 100.0],
                y_up: true,
                fit: Default::default(),
            },
            dom_ck: ck,
        };
        rig.show();
        rig
    }

    /// Renders the handles from the text the run began on.
    fn show(&mut self) {
        let mut program = Program::new(self.dom_ck, Budget::default()).expect("builds");
        let Outcome::Value(v) = program.call("handles", vec![]).expect("renders") else {
            panic!("no node")
        };
        let node = Reader::new(self.dom_ck).node(&v).expect("a node");
        self.view
            .render(&node, Some(&self.extent), &Options::default())
            .expect("fits");
    }

    pub fn host(&mut self) -> RunHost<'_> {
        RunHost {
            run: &mut self.run,
            cache: &mut self.cache,
            rebuilds: &mut self.rebuilds,
        }
    }

    /// The grip handles of the view: each node's id and the move it reads as.
    pub fn handles(&self) -> Vec<(u32, GripMove)> {
        fn walk(n: &DomNode, ck: &Checked, out: &mut Vec<(u32, GripMove)>) {
            if let Some(g) = n.gestures.as_ref().and_then(|g| g.on.as_ref())
                && let Ok(m) = read_move(ck, g)
            {
                out.push((n.id, m));
            }
            for k in &n.kids {
                walk(k, ck, out);
            }
        }
        let mut out = Vec::new();
        walk(self.view.dom().expect("shown"), self.dom_ck, &mut out);
        out
    }

    /// The handle of the Grip whose first target is `address`.
    pub fn handle(&self, address: &str) -> (u32, GripMove) {
        self.handles()
            .into_iter()
            .find(|(_, m)| m.targets[0] == address)
            .unwrap_or_else(|| panic!("no handle for {address}"))
    }

    /// The run's source, to replay its log from the text it began on.
    pub fn source(&self) -> Source<'static> {
        Source::new(
            self.cache.provider,
            "main.bench",
            Box::leak(TEXT.to_owned().into_boxed_str()),
        )
    }

    pub fn rebuild_inputs(&self) -> usize {
        self.run
            .log()
            .inputs
            .iter()
            .filter(|i| i.kind == wb_run::InputKind::Rebuild)
            .count()
    }

    pub fn text(&self) -> String {
        self.run.edited().unwrap_or(TEXT).to_owned()
    }
}

pub fn event(node: u32, phase: Phase, at: [f64; 2], alt: bool) -> PointerEvent {
    PointerEvent {
        node,
        target: node,
        phase,
        pointer: 1,
        at,
        size: BOX,
        alt,
    }
}

pub struct RunHost<'r> {
    run: &'r mut Run<'static>,
    cache: &'r mut Cache,
    rebuilds: &'r mut usize,
}

impl RunHost<'_> {
    /// The checked text and built Program for `base`, kept while the drag's base stays.
    fn on(&mut self, base: &str) -> &mut Program<'static> {
        if self.cache.base != base {
            let ck = checked_for(self.cache.provider, base);
            self.cache.program = Program::new(ck, Budget::default()).expect("builds");
            self.cache.ck = ck;
            self.cache.base = base.to_owned();
        }
        &mut self.cache.program
    }
}

impl GripHost for RunHost<'_> {
    fn in_force(&self) -> Basis {
        Basis::of_text(self.run.edited().unwrap_or(TEXT))
    }

    fn write(&mut self, base: &Basis, address: &str, value: f64, whole: bool) -> Result<FileEdit, Refusal> {
        let base = base.text.as_str();
        let literal = if whole {
            Literal::Int(value as i64)
        } else {
            Literal::F64(value)
        };
        let owned = base.to_owned();
        let w = self
            .on(base)
            .write_back(address, literal, &|f: FileId| (f == FileId(0)).then(|| owned.clone()))
            .map_err(|r| Refusal {
                code: r.code(),
                message: format!("{address}: {r:?}"),
            })?;
        Ok(FileEdit {
            file: None,
            replaced: base[w.edit.range.start..w.edit.range.end].to_owned(),
            edit: w.edit,
        })
    }

    fn bounds(&mut self, base: &Basis, address: &str) -> Bounds {
        let base = base.text.as_str();
        let root = address.split(['.', '[']).next().unwrap_or("");
        let decl = match self.on(base).program_value(root) {
            Some(bench_eval::Val::Record(r)) => r.decl,
            _ => return Bounds::default(),
        };
        let own = target_bounds(self.cache.ck, decl, address);
        match self.on(base).param_range(address) {
            Ok(Some((lo, hi))) => own.within(lo, hi),
            _ => own,
        }
    }

    fn rebuild(&mut self, to: &Basis) -> Result<(), String> {
        *self.rebuilds += 1;
        self.run
            .rebuild_now(&to.text)
            .map_err(|e| format!("{} {}", e.code, e.message))
    }
}
