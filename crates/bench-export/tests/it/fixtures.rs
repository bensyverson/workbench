//! The programs the hash is tested on: a source with every type kind, the stage 2 legs, and the two
//! example workbenches a person would build first (photo-filter: `Bytes` and a `Blob`; habit-tracker:
//! maps, optionals and unions in its state).

use crate::package_common::Rig;
use bench_check::{Checked, MemorySources, TyId, check};
use bench_eval::{Budget, Program as EvalProgram};
use bench_ir::lower_program_with;
use bench_lir::LirSession;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A state with a map, a set, a recursive union (boxes), a held `Param`, a derived field, vectors, an
/// optional, a tuple, bytes, a record, a `Blob`, a char, an enum, every integer width and a ranged number.
pub const KINDS: &str = r#"
use host { Blob }
union Tree { leaf(n: int), node(l: Tree, r: Tree) }
record Osc { level: f64, xs: [int] }
enum Mode { off, low, high }
let boost = param(10, in: 0...100)
name Voice
name Key<T in f64, int, String> shared
pub builder B { x: int = 0, voice: [Voice: f64], bag: [Key<f64>: f64], ints: [Key<int>: int] }
record State {
  osc: Osc,
  n: int = 0,
  out gain = osc.level,
  held: Param<int>,
  tree: Tree = .leaf(n: 0),
  seen: Set<int> = Set<int>(),
  counts: [String: int] = [String: int](),
  pos: vec3 = vec3(0.0, 1.0, 2.0),
  posf: vec2f = vec2f(0.0, 1.0),
  pair: (int, String) = (1, "a"),
  maybe: int? = none,
  raw: Bytes = Bytes([1, 2, 3]),
  names: [String] = [String](),
  cur: Voice,
  table: [Key<T>: T],
  blob: Blob? = none,
  blobs: [Blob] = [Blob](),
  c: Char = 'x',
  mode: Mode = Mode.off,
  small: u8 = 0,
  short: i16 = 0,
  ushort: u16 = 0,
  word: u32 = 0,
  wide: i64 = 0,
  wider: u64 = 0,
  single: f32 = 0.0,
  ranged: int in 0...9 = 0,
  rf: f64 in 0.0...1.0 = 0.5,
  flag: bool = false,
  opts: [int?] = [int?](),
  grid: [[f64]] = [[f64]](),
  by: [Mode: [String]] = [Mode: [String]](),
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State {
    var t: [Key<T>: T] = []
    for (k, v) in p.bag { t[k] = v }
    for (k, v) in p.ints { t[k] = v }
    return State(osc: Osc(level: 1.5, xs: [int]()), held: boost, cur: p.voice.keys[0], table: t)
  }
  fn step(st: inout State, p: B, t: Time) {
    st.n += 1
    st.osc.level += 0.5
    st.tree = .node(l: .leaf(n: st.n), r: .leaf(n: 1))
  }
  fn text(st: State, p: B) -> String { return "n {st.n} gain {st.held.value}" }
}
pub let b = B().voice(lead, 1.0).voice(pad, 2.0).bag(gain, 0.5).ints(count, 3)
"#;

/// A checked program, built for the interpreter, with the name of its first Program.
pub struct Fixture {
    pub name: String,
    pub ck: &'static Checked,
    pub eval: EvalProgram<'static>,
    pub program: String,
}

impl Fixture {
    fn from_rig(name: &str, rig: Rig) -> Fixture {
        Fixture {
            name: name.to_string(),
            ck: rig.ck,
            eval: rig.eval,
            program: rig.name,
        }
    }

    /// The source written in this file.
    pub fn kinds() -> Fixture {
        Fixture::from_rig("kinds", Rig::source(KINDS, &[]))
    }

    /// A fixture from a source given here, with no packages beside it.
    pub fn source(name: &str, src: &str) -> Fixture {
        Fixture::from_rig(name, Rig::source(src, &[]))
    }

    /// A stage 2 leg of `scripts/bench-pkg-dogfood/legs`.
    pub fn leg(leg: &str) -> Fixture {
        Fixture::from_rig(leg, Rig::new(leg))
    }

    /// A workbench folder of `examples/`: its entry file and `packages/*/`.
    pub fn example(dir: &str, entry: &str) -> Fixture {
        Fixture::example_program(dir, entry, None)
    }

    /// A workbench folder of `examples/`, and one of its Programs by name (the first when `None`).
    pub fn example_program(dir: &str, entry: &str, program: Option<&str>) -> Fixture {
        Fixture::program_under(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            dir,
            entry,
            program,
        )
    }

    /// A workbench folder of the test fixtures (`crates/fixtures/`): the gallery's stand-ins used to live
    /// under `examples/workbench-page/`; one of its Programs by name (the first when `None`).
    pub fn fixture_program(dir: &str, entry: &str, program: Option<&str>) -> Fixture {
        Fixture::program_under(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/fixtures"),
            dir,
            entry,
            program,
        )
    }

    /// A workbench folder under `base`: its entry file and `packages/*/`, built.
    fn program_under(base: PathBuf, dir: &str, entry: &str, program: Option<&str>) -> Fixture {
        let root = base.join(dir);
        let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let mut m = MemorySources::new();
        for e in std::fs::read_dir(root.join("packages")).expect("packages") {
            let pd = e.expect("entry").path();
            let pname = pd.file_name().and_then(|n| n.to_str()).expect("name").to_string();
            let mut files: Vec<(String, String)> = Vec::new();
            for f in std::fs::read_dir(&pd).expect("package") {
                let fp = f.expect("entry").path();
                if fp.extension().is_some_and(|x| x == "bench") {
                    let fname = fp.file_name().and_then(|n| n.to_str()).expect("name").to_string();
                    files.push((fname, read(&fp)));
                }
            }
            let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            m = m.with_package_files(&pname, &refs);
            // a package's `data/` files, which its `file` declarations read
            if let Ok(rd) = std::fs::read_dir(pd.join("data")) {
                for f in rd {
                    let fp = f.expect("entry").path();
                    let fname = fp.file_name().and_then(|n| n.to_str()).expect("name").to_string();
                    m = m.with_package_data_file(&pname, &format!("data/{fname}"), &std::fs::read(&fp).expect("read"));
                }
            }
        }
        let ck = check(entry, &read(&root.join(entry)), &m);
        assert!(
            ck.ok(),
            "{dir} does not check: {:?}",
            ck.diagnostics
                .iter()
                .map(|d| d.diagnostic.message.clone())
                .collect::<Vec<_>>()
        );
        let ck: &'static Checked = Box::leak(Box::new(ck));
        let Ok(built) = EvalProgram::build(ck, Budget::default()) else {
            panic!("{dir} does not build")
        };
        let program = match program {
            Some(p) => {
                assert!(
                    built.program.programs().iter().any(|n| n == p),
                    "{dir} has no Program {p}"
                );
                p.to_string()
            }
            None => built.program.programs().remove(0),
        };
        Fixture {
            name: dir.to_string(),
            ck,
            eval: built.program,
            program,
        }
    }

    /// Every program of the hash's corpus.
    pub fn corpus() -> Vec<Fixture> {
        let mut v = vec![Fixture::kinds()];
        v.extend(["langplay-sonnet", "langplay-haiku", "data-sonnet", "data-haiku"].map(Fixture::leg));
        v.push(Fixture::example("habit-tracker", "habits.bench"));
        v.push(Fixture::example("photo-filter", "photo.bench"));
        v
    }

    fn hooks(&self) -> Vec<&'static str> {
        ["clock", "init", "step", "text"]
            .into_iter()
            .filter(|h| self.ck.languages.iter().any(|l| l.hooks.iter().any(|x| x.name == *h)))
            .collect()
    }

    /// The state's checked type: the first parameter of `step`.
    pub fn state_ty(&self) -> TyId {
        let h = self
            .ck
            .languages
            .iter()
            .find_map(|l| l.hooks.iter().find(|h| h.name == "step"))
            .expect("a step hook");
        h.sig.params[0].ty
    }

    /// A session with its `init` run, and the lowered program (its type table).
    pub fn open(&self) -> (LirSession, Rc<bench_ir::Program>) {
        let hooks = self.hooks();
        let ir = lower_program_with(self.ck, &self.program, &hooks, &self.eval).expect("the hooks lower");
        assert!(bench_ir::verify(&ir).is_empty(), "verifies");
        let ir = Rc::new(ir);
        let mut sess = LirSession::open(ir.clone(), &hooks).unwrap_or_else(|e| panic!("{}: opens: {e}", self.name));
        let done = sess.call("init", vec![], bench_rt::Budget::default(), Some(self.ck));
        assert!(done.result.is_ok(), "{}: init: {:?}", self.name, done.result.err());
        (sess, ir)
    }
}
