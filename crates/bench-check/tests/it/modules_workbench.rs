//! WORKBENCH.md "The file" and "Parts and handles": a workbench file is checked like any Bench file,
//! with ports, fields and frames typed handles. The packages are the designed camera's and the survey's
//! (their frames declared) in `tests/fixtures/workbench/`, and a workbench file for each. The
//! composition (wires that fit, loops, edges that connect) is `wb-workbench`'s.

use crate::common;

use bench_check::*;
use common::*;

const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");
const CAMERA: &str = include_str!("../fixtures/workbench/camera/camera.bench");
const SITE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/site/site.bench");
const ROVER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/rover/rover.bench");
const TALLY: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/survey/packages/tally/tally.bench");
const SURVEY: &str = include_str!("../fixtures/workbench/survey/survey.bench");
const GROTESK: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/typeset/packages/grotesk/grotesk.bench");
const SETTER: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/typeset/packages/setter/setter.bench");
const TYPESET: &str = include_str!("../fixtures/workbench/typeset/typeset.bench");

fn packages() -> MemorySources {
    MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE)
        .with_package("site", SITE)
        .with_package("rover", ROVER)
        .with_package("tally", TALLY)
        .with_package("grotesk", GROTESK)
        .with_package("setter", SETTER)
}

fn check_text(text: &str) -> Checked {
    check("main.bench", text, &packages())
}

fn check_with(text: &str, sources: &MemorySources) -> Checked {
    check("main.bench", text, sources)
}

/// The designed camera's file with `steps` after its two `.part`s.
fn cam(steps: &str) -> String {
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"lensbench\" {{ LensBench }}\nuse \"scene\" {{ Scene }}\n\
         let reach = param(43.27, in: 5.0...120.0)\n\
         let design = LensBench()\n  .sensor(reach)\n  .fnumber(param(2.0, in: 0.7...22.0))\n  .objdist(param(1500.0, in: 150.0...1000000.0))\n  .surface(radius: 60, t: 6, index: 1.5)\n\
         let stage = Scene()\n  .eye(0.5)\n  .shape(x: 0.0, y: 0, z: 1.5, size: 0.3)\n\
         pub let w = Workbench()\n  .part(design)\n  .part(stage)\n{steps}\n  .show(design)\n"
    )
}

/// The survey's file with `steps` after its three `.part`s.
fn survey(steps: &str) -> String {
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"site\" {{ Site }}\nuse \"rover\" {{ Rover }}\nuse \"tally\" {{ Tally }}\n\
         let reachSlider = param(6.0, in: 2.0...20.0)\n\
         let ground = Site()\n  .reach(reachSlider)\n  .size(width: 160, height: 100)\n  .sample(x: 30, y: 40, worth: 5)\n  .probe(scout)\n\
         let scout = Rover()\n  .speed(param(30.0, in: 5.0...80.0))\n  .field(width: 160, height: 100)\n  .start(x: 20, y: 50)\n\
         let log = Tally()\n  .title(\"Survey\")\n\
         pub let w = Workbench()\n  .part(ground)\n  .part(scout)\n  .part(log)\n{steps}\n  .show(ground)\n"
    )
}

fn accepts_wb(text: impl AsRef<str>) -> Checked {
    let text = text.as_ref();
    let c = check_text(text);
    assert!(
        c.diagnostics.is_empty(),
        "expected no finding, got:\n{}\n--- source ---\n{text}",
        describe(&c)
    );
    c
}

fn refuses_wb(text: impl AsRef<str>, code: &str, needle: &str) -> Checked {
    let text = text.as_ref();
    let c = check_text(text);
    let hit = c.diagnostics.iter().any(|d| {
        d.diagnostic.code == code && (d.diagnostic.message.contains(needle) || d.diagnostic.tip.contains(needle))
    });
    assert!(
        hit,
        "expected {code} mentioning `{needle}`, got:\n{}\n--- source ---\n{text}",
        describe(&c)
    );
    c
}

/// A passing workbench file for a rule.
macro_rules! ok_pkg {
    ($name:ident, $rule:literal, $text:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            accepts_wb($text);
        }
    };
}

/// A passing workbench file for a rule, over its own packages.
macro_rules! ok_files {
    ($name:ident, $rule:literal, $text:expr, $sources:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            let c = check_with(&$text, &$sources);
            assert!(c.diagnostics.is_empty(), "{}", describe(&c));
        }
    };
}

/// A refusing workbench file for a rule, over its own packages.
macro_rules! bad_files {
    ($name:ident, $rule:literal, $code:expr, $text:expr, $sources:expr, $needle:literal) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            let c = check_with(&$text, &$sources);
            let hit = c.diagnostics.iter().any(|d| {
                d.diagnostic.code == $code
                    && (d.diagnostic.message.contains($needle) || d.diagnostic.tip.contains($needle))
            });
            assert!(
                hit,
                "expected {} mentioning `{}`, got:\n{}",
                $code,
                $needle,
                describe(&c)
            );
        }
    };
}

/// A refusing workbench file for a rule: `$code`, its message or tip mentioning `$needle`.
macro_rules! bad_pkg {
    ($name:ident, $rule:literal, $code:expr, $text:expr, $needle:literal) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            refuses_wb($text, $code, $needle);
        }
    };
}

// ---- [wb.file] a workbench file is a Program file whose root is the kit's `Workbench` builder ----
ok_pkg!(file_ok, "wb.file", CAMERA);
ok_pkg!(file_survey_ok, "wb.file", SURVEY);
// The non-game workbench: a typeface wired into two proof sheets.
ok_pkg!(file_typeset_ok, "wb.file", TYPESET);
bad_pkg!(
    file_bad,
    "wb.file",
    codes::WB_FILE,
    cam("").replace("pub let w", "builder Extra { a: int }\npub let w"),
    "no package"
);

// ---- [wb.kit-package] `use "workbench"` and `use "units"` are the kit's, found before any folder ----
ok_pkg!(kit_package_ok, "wb.kit-package", cam(""));
// A host's package of that name, with other text, is refused; the kit's own is used.
bad_files!(
    kit_package_bad,
    "wb.kit-package",
    codes::BUILTIN_PACKAGE,
    cam(""),
    MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE)
        .with_package("workbench", "bench 1\nexport record Other { a: int }\n"),
    "built in"
);

// ---- [wb.several] a file may hold several workbenches; `language`, `builder`, `name`, `frame`, `file`, `export` are refused ----
ok_pkg!(
    several_ok,
    "wb.several",
    format!(
        "{}pub let second = Workbench()\n  .part(design)\n  .show(design)\nfn helper(x: f64) -> f64 {{ return x * 2.0 }}\n",
        cam("")
    )
);
bad_pkg!(
    several_bad,
    "wb.several",
    codes::WB_FILE,
    cam("").replace("pub let w", "frame Plate: 2\npub let w"),
    "`frame`"
);
bad_pkg!(
    several_export_bad,
    "wb.several",
    codes::WB_FILE,
    cam("").replace(
        "pub let w",
        "export fn twice(x: f64) -> f64 { return x * 2.0 }\npub let w"
    ),
    "`export`"
);

// ---- [wb.every-part] a Program `let` handed to no workbench is refused ----
ok_pkg!(every_part_ok, "wb.every-part", cam(""));
bad_pkg!(
    every_part_bad,
    "wb.every-part",
    codes::PART_UNUSED,
    cam("").replace("pub let w", "let spare = Scene()\n  .eye(0.5)\npub let w"),
    "no workbench takes"
);

// ---- [wb.part-let] a part's name is its `let`, `pub` or not; two `let`s of one value are two parts ----
ok_pkg!(part_let_ok, "wb.part-let", survey(""));
bad_pkg!(
    part_let_bad,
    "wb.part-let",
    codes::NAME_DECLARED,
    "bench 1\nuse \"site\" { Site }\nlet ground = Site()\n  .reach(param(6.0, in: 2.0...20.0))\n  .size(width: 160, height: 100)\n  .probe(scout)\n",
    "workbench file"
);
ok_pkg!(
    part_let_two_lets_ok,
    "wb.part-let",
    cam("")
        .replace(
            "pub let w",
            "let second = Scene()\n  .eye(0.5)\n  .shape(x: 0.0, y: 0, z: 1.5, size: 0.3)\npub let w"
        )
        .replace(".part(stage)", ".part(stage)\n  .part(second)")
);

// ---- [wb.handle-names] a builder may not declare `in`, `out` or `frame` ----
ok_pkg!(handle_names_ok, "wb.handle-names", cam(""));
bad_pkg!(
    handle_names_bad,
    "wb.handle-names",
    codes::BUILDER_STEP,
    "bench 1\npub builder B { in: int, t: [int] }\npub language B {}\n",
    "`in`"
);
bad_pkg!(
    handle_names_out_bad,
    "wb.handle-names",
    codes::BUILDER_STEP,
    "bench 1\npub builder B { out: int, t: [int] }\npub language B {}\n",
    "`out`"
);
bad_pkg!(
    handle_names_frame_bad,
    "wb.handle-names",
    codes::BUILDER_STEP,
    "bench 1\npub builder B { frame: int, t: [int] }\npub language B {}\n",
    "`frame`"
);

// ---- [wb.part] `.part(<part>)` takes any Program value; a workbench is no part ----
ok_pkg!(part_ok, "wb.part", cam(""));
bad_pkg!(
    part_workbench_bad,
    "wb.part",
    codes::PART_IS_WORKBENCH,
    cam("")
        .replace(
            "pub let w",
            "pub let inner = Workbench()\n  .part(design)\n  .show(design)\npub let w"
        )
        .replace(".part(stage)", ".part(stage)\n  .part(inner)"),
    "no part"
);
bad_pkg!(
    part_not_a_let_bad,
    "wb.part",
    codes::HANDLE_TYPE,
    cam("").replace(".part(stage)", ".part(Scene().eye(0.5))"),
    "top-level `let`"
);
bad_pkg!(
    part_number_bad,
    "wb.part",
    codes::MISMATCH,
    cam("").replace(".part(stage)", ".part(5)"),
    "Part"
);

// ---- [wb.handles] ports, fields and frames are typed handles ----
ok_pkg!(
    handles_ok,
    "wb.handles",
    cam(
        "  .wire(from: design.out.camera, to: stage.in.lens)\n  .wire(from: stage.out.focusRequest, to: design.in.focusAt, delay: true)\n  .rename(stage.out.focusRequest.distance, design.in.focusAt.to)\n  .set(stage.in.lens.aperture, 2.0)\n  .edge(from: design.frame.ahead, to: stage.frame.depth, scale: [0.001])"
    )
);
bad_pkg!(
    handles_in_for_out_bad,
    "wb.handles",
    codes::MISMATCH,
    cam("  .wire(from: design.in.focusAt, to: stage.in.lens)"),
    "Source"
);
bad_pkg!(
    handles_out_for_in_bad,
    "wb.handles",
    codes::MISMATCH,
    cam("  .wire(from: design.out.camera, to: stage.out.focusRequest)"),
    "Sink"
);
bad_pkg!(
    handles_part_for_field_bad,
    "wb.handles",
    codes::MISMATCH,
    cam("  .rename(design, stage.in.lens.focal)"),
    "Field"
);
bad_pkg!(
    handles_union_case_bad,
    "wb.handles",
    codes::HANDLE_MISS,
    cam("  .wire(from: design.out.camera, to: stage.in.lens.nothing)"),
    "no field"
);

// ---- [wb.handle-miss] a name the part lacks is refused with the nearest and the list ----
ok_pkg!(
    handle_miss_ok,
    "wb.handle-miss",
    cam("  .wire(from: design.out.camera, to: stage.in.lens)")
);
bad_pkg!(
    handle_miss_port_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    cam("  .wire(from: design.out.camra, to: stage.in.lens)"),
    "Did you mean `camera`"
);
bad_pkg!(
    handle_miss_input_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    cam("  .wire(from: design.out.camera, to: stage.in.lenz)"),
    "Did you mean `lens`"
);
bad_pkg!(
    handle_miss_field_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    cam("  .rename(stage.out.focusRequest.distence, design.in.focusAt.to)"),
    "Did you mean `distance`"
);
bad_pkg!(
    handle_miss_frame_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    cam("  .edge(from: design.frame.ahed, to: stage.frame.depth, scale: [0.001])"),
    "Did you mean `ahead`"
);
bad_pkg!(
    handle_miss_time_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    survey("  .wire(from: scout.out.at, to: ground.in.t)"),
    "no input `t`"
);
bad_pkg!(
    handle_miss_each_name_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    survey("  .wire(from: scout.out.at, to: ground.in.probe.scoot)"),
    "Did you mean `scout`"
);
bad_pkg!(
    handle_miss_each_bare_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    survey("  .wire(from: scout.out.at, to: ground.in.probe)"),
    "an input per declared name"
);
bad_pkg!(
    handle_miss_workbench_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    cam("")
        .replace(
            "pub let w",
            "pub let inner = Workbench()\n  .part(design)\n  .part(stage)\n  .show(design)\npub let w"
        )
        .replace(
            ".part(stage)\n  .show(design)\n",
            ".part(stage)\n  .wire(from: inner.out.x, to: stage.in.lens)\n  .show(design)\n"
        ),
    "is a workbench"
);

// ---- [wb.handle-use] a handle goes only into the workbench's steps ----
ok_pkg!(
    handle_use_ok,
    "wb.handle-use",
    cam("  .wire(from: design.out.camera, to: stage.in.lens)")
);
bad_pkg!(
    handle_use_bad,
    "wb.handle-use",
    codes::HANDLE_USE,
    cam("").replace(
        "pub let w",
        "fn keep() -> int {\n  let kept = design.out.camera\n  return 1\n}\npub let w"
    ),
    "workbench's steps"
);

// ---- [wb.each-in] feeding a port per declared name ----
ok_pkg!(
    each_in_ok,
    "wb.each-in",
    survey("  .wire(from: scout.out.at, to: ground.in.probe.scout)")
);
bad_pkg!(
    each_in_bad,
    "wb.each-in",
    codes::HANDLE_MISS,
    survey("  .wire(from: scout.out.at, to: ground.in.probe.log)"),
    "declares no name `log`"
);
#[test]
fn each_in_name_is_the_parts_own_not_a_part_let() {
    // `scout` is also a part `let` and a slider-free `let`, and `log` a part: only the Program's own
    // declared name counts after `<part>.in.<port>.`.
    accepts_wb(survey("  .wire(from: scout.out.at, to: ground.in.probe.scout)"));
    let c = check_text(&survey("  .wire(from: scout.out.at, to: ground.in.probe.reachSlider)"));
    assert!(c.codes().contains(&codes::HANDLE_MISS), "{}", describe(&c));
}

// ---- [wb.bare-handles] a part, a handle or a slider written bare picks its case ----
ok_pkg!(
    bare_handles_ok,
    "wb.bare-handles",
    cam("  .wire(from: design.out.camera, to: stage.in.lens)").replace(
        ".show(design)",
        ".show(.row(items: [(2.0, design), (1.0, .controls), (1.0, stage)]))"
    )
);
ok_pkg!(
    bare_handles_slider_ok,
    "wb.bare-handles",
    survey("  .wire(from: ground.out.left, to: reachSlider)")
);
bad_pkg!(
    bare_handles_bad,
    "wb.bare-handles",
    codes::MISMATCH,
    cam("").replace(".show(design)", ".show(5)"),
    "Cell"
);
bad_pkg!(
    bare_handles_sink_bad,
    "wb.bare-handles",
    codes::MISMATCH,
    cam("  .wire(from: design.out.camera, to: 7)"),
    "Sink"
);

// ---- [wb.params] a workbench file's params are its parts' params ----
ok_pkg!(params_ok, "wb.params", cam(""));
bad_pkg!(
    params_bad,
    "wb.params",
    codes::MISMATCH,
    cam("").replace(
        "let reach = param(43.27, in: 5.0...120.0)",
        "let reach = param(43, in: 5...120)"
    ),
    "integer literals"
);

// ---- [wb.param-wire] a param wire feeds the slider itself ----
// What a param wire must carry (S201), and that a slider takes one wire (S112), never a part's own
// output (S117) and no option (S102), is the composition's: crates/wb-workbench's tests/rules.rs.
// Here, only that `to:` takes a slider as an `In`.
ok_pkg!(
    param_wire_sink_ok,
    "wb.wire",
    survey("  .wire(from: ground.out.left, to: reachSlider)")
);
bad_pkg!(
    param_wire_sink_bad,
    "wb.wire",
    codes::MISMATCH,
    survey("  .wire(from: ground.out.left, to: 3.5)"),
    "Sink"
);

// ---- [wb.wire] `.wire(from:, to:)` takes an `Out` and an `In` or a slider ----
ok_pkg!(
    wire_ok,
    "wb.wire",
    cam("  .wire(from: design.out.camera, to: stage.in.lens, delay: true)")
);
bad_pkg!(
    wire_bad,
    "wb.wire",
    codes::NO_MEMBER,
    cam("  .wire(from: design.camera, to: stage.in.lens)"),
    "no member"
);

// ---- [wb.no-compute] a wire does not compute: no lambda ----
ok_pkg!(
    no_compute_ok,
    "wb.no-compute",
    cam("  .wire(from: design.out.camera, to: stage.in.lens)")
);
bad_pkg!(
    no_compute_bad,
    "wb.no-compute",
    codes::MISMATCH,
    cam("  .wire(from: design.out.camera, to: stage.in.lens, delay: (c: bool) => true)"),
    "bool"
);

// ---- [wb.rename] `.rename(<from field>, <to field>)` takes two field handles ----
ok_pkg!(
    rename_ok,
    "wb.rename",
    cam(
        "  .wire(from: stage.out.focusRequest, to: design.in.focusAt, delay: true)\n  .rename(stage.out.focusRequest.distance, design.in.focusAt.to)"
    )
);
bad_pkg!(
    rename_bad,
    "wb.rename",
    codes::MISMATCH,
    cam("  .rename(stage.out.focusRequest, design.in.focusAt.to)"),
    "Field"
);

// ---- [wb.set] `.set(<to field>, <value>)` takes the field's own type ----
ok_pkg!(
    set_ok,
    "wb.set",
    cam("  .set(stage.in.lens.aperture, 2.0)\n  .set(stage.in.lens.focal, 50)")
);
bad_pkg!(
    set_bad,
    "wb.set",
    codes::MISMATCH,
    cam("  .set(stage.in.lens.aperture, \"wide\")"),
    "f64"
);

// ---- [wb.edge] `.edge(from:, to:, scale:, offset:)` takes two frames and lists of numbers ----
ok_pkg!(
    edge_ok,
    "wb.edge",
    cam("  .edge(from: design.frame.ahead, to: stage.frame.depth, scale: [0.001], offset: [0.0])")
);
bad_pkg!(
    edge_bad,
    "wb.edge",
    codes::MISMATCH,
    cam("  .edge(from: design.frame.ahead, to: stage.frame.depth, scale: 0.001)"),
    "[f64"
);

// ---- [wb.edge-words] `word:` and `anchor:` have the kit read both extents; the composition judges them (wb-workbench) ----
ok_pkg!(
    edge_word_ok,
    "wb.edge-words",
    cam("  .edge(from: design.frame.ahead, to: stage.frame.depth, word: .fit)")
);
ok_pkg!(
    edge_anchor_ok,
    "wb.edge-words",
    cam("  .edge(from: design.frame.ahead, to: stage.frame.depth, anchor: .(from: [.min], to: [.center, .max]))")
);
bad_pkg!(
    edge_word_bad,
    "wb.edge-words",
    "A033",
    cam("  .edge(from: design.frame.ahead, to: stage.frame.depth, word: .shrink)"),
    "shrink"
);

// ---- [wb.units] a package that imports a unit may not declare a frame of its name ----
ok_pkg!(
    units_ok,
    "wb.units",
    cam("  .edge(from: design.frame.section, to: stage.frame.map, scale: [0.001, 0.001])")
);
bad_files!(
    units_bad,
    "wb.units",
    codes::FRAME,
    cam(""),
    MemorySources::new()
        .with_package("lensbench", &LENSBENCH.replace("frame section: 2", "frame mm: 2"))
        .with_package("scene", SCENE),
    "imports from `units`"
);

// A unit imported qualified (`use "units"`, a port tagged `f64 @ units.mm`) is named by its bare
// spelling in a frame handle, as one imported by name is (leaf eELwO6).
const QUAL: &str = "bench 1\nuse \"units\"\n/// Cells, from the left; x right.\nframe a: 1\nrecord R { len: f64 @ units.mm, at: point1 @ a }\nexport builder Q { n: int = 0 }\nrecord State { out r: R }\npub language Q {\n  fn clock(p: Q) -> Clock { return .demand }\n  fn init(p: Q) -> State { return State(r: R(len: 0.0, at: 0.0)) }\n  fn step(st: inout State, p: Q) { }\n  fn text(st: State, p: Q) -> String { return \"q\" }\n}\n";
fn qual(steps: &str) -> String {
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"qual\" {{ Q }}\nlet p = Q()\nlet q = Q()\npub let w = Workbench()\n  .part(p)\n  .part(q)\n{steps}\n  .show(p)\n"
    )
}
ok_files!(
    units_qualified_ok,
    "wb.units",
    qual("  .edge(from: p.frame.mm, to: q.frame.a, scale: [0.001])"),
    MemorySources::new().with_package("qual", QUAL)
);
// A unit imported by name is the only one a brace import gives a handle: `use "units" { mm }` does not
// make `km` nameable as `<part>.frame.km` through the `units` qualifier it also gives.
const NAMED: &str = "bench 1\nuse \"units\" { mm }\n/// Cells, from the left; x right.\nframe a: 1\nrecord R { len: f64 @ mm, at: point1 @ a }\nexport builder Q { n: int = 0 }\nrecord State { out r: R }\npub language Q {\n  fn clock(p: Q) -> Clock { return .demand }\n  fn init(p: Q) -> State { return State(r: R(len: 0.0, at: 0.0)) }\n  fn step(st: inout State, p: Q) { }\n  fn text(st: State, p: Q) -> String { return \"q\" }\n}\n";
ok_files!(
    units_named_ok,
    "wb.units",
    qual("  .edge(from: p.frame.mm, to: q.frame.a, scale: [0.001])"),
    MemorySources::new().with_package("qual", NAMED)
);
bad_files!(
    units_named_only_that_unit_bad,
    "wb.units",
    codes::HANDLE_MISS,
    qual("  .edge(from: p.frame.km, to: q.frame.a, scale: [1000000.0])"),
    MemorySources::new().with_package("qual", NAMED),
    "km"
);
bad_files!(
    units_qualified_miss_bad,
    "wb.units",
    codes::HANDLE_MISS,
    qual("  .edge(from: p.frame.parsec, to: q.frame.a, scale: [1000.0])"),
    MemorySources::new().with_package("qual", QUAL),
    "parsec"
);

// ---- [wb.clock] and [wb.page]: the steps' own types ----
ok_pkg!(clock_ok, "wb.clock", cam("  .clock(.none)"));
// `.clock` is at most once: the builder's own count rule (WORKBENCH.md's B006).
bad_pkg!(
    clock_bad,
    "wb.clock",
    codes::BUILDER_COUNT,
    cam("  .clock(.none)\n  .clock(.display)"),
    "called 2 times"
);
bad_pkg!(
    clock_member_bad,
    "wb.clock",
    codes::NO_MEMBER,
    cam("  .clock(.sometimes)"),
    "sometimes"
);
ok_pkg!(
    page_ok,
    "wb.page",
    cam("").replace(
        ".show(design)",
        ".show(.column(items: [(3, design), (1, .row(items: [(1, stage), (1, .state)]))]))"
    )
);
// `.show` is required and once: the builder's own rules (WORKBENCH.md's B005 and B006).
bad_pkg!(
    page_required_bad,
    "wb.page",
    codes::BUILDER_COUNT,
    cam("").replace("\n  .show(design)", ""),
    "never called"
);
bad_pkg!(
    page_once_bad,
    "wb.page",
    codes::BUILDER_COUNT,
    cam("").replace(".show(design)", ".show(design)\n  .show(stage)"),
    "called 2 times"
);
bad_pkg!(
    page_bad,
    "wb.page",
    codes::MISMATCH,
    cam("").replace(".show(design)", ".show(.row(items: [(\"wide\", design)]))"),
    "f64"
);

// ---- [wb.package-param] a part may be another package's Program, `<package>.<program>` ----
const TINY: &str = "bench 1\nexport builder Tiny { gain: Param<f64> }\nexport union Ev { poke(n: int), reset }\nrecord State { out level: f64 = 0.0 }\npub language Tiny {\n  fn init(p: Tiny) -> State { return State() }\n  fn step(st: inout State, p: Tiny, amp: f64 = 1.0, ev: [Ev max 4]) { st.level = amp * p.gain.value }\n}\nexport let beat = Tiny()\n  .gain(param(1.0, in: 0.0...2.0))\n";

fn tiny() -> MemorySources {
    MemorySources::new().with_package("tiny", TINY)
}

fn tiny_file(steps: &str) -> String {
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"tiny\"\nlet first = tiny.beat\nlet second = tiny.beat\npub let w = Workbench()\n  .part(first)\n  .part(second)\n{steps}\n  .show(first)\n"
    )
}

ok_files!(
    package_param_ok,
    "wb.package-param",
    tiny_file("  .wire(from: first.out.level, to: second.in.amp)"),
    tiny()
);
bad_files!(
    package_param_bad,
    "wb.package-param",
    codes::HANDLE_MISS,
    tiny_file("  .wire(from: first.out.levl, to: second.in.amp)"),
    tiny(),
    "Did you mean `level`"
);

// ---- [wb.handles], [wb.handle-miss]: each case of a union input is an input of its own ----
ok_files!(
    handles_union_case_ok,
    "wb.handles",
    tiny_file(
        "  .set(first.in.poke.n, 3)\n  .wire(from: first.out.level, to: second.in.amp)\n  .wire(from: second.out.level, to: first.in.reset)"
    ),
    tiny()
);
bad_files!(
    handle_miss_union_case_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    tiny_file("  .wire(from: first.out.level, to: second.in.pokee)"),
    tiny(),
    "Did you mean `poke`"
);
bad_files!(
    handle_miss_union_param_bad,
    "wb.handle-miss",
    codes::HANDLE_MISS,
    tiny_file("  .wire(from: first.out.level, to: second.in.ev)"),
    tiny(),
    "poke, reset"
);

// ---- [wb.views] `<part>.view.<view>` is a view its package's `ui` block declares (leaf 4jWnye, stage 3) ----
const GAUGE: &str = r#"bench 1
use "view" { Node, Box, View, el, text, col }

record Nudge { by: f64 }

export builder Gauge {
  level: f64 = 0.0,
}

record State {
  out value: f64,
  n: int,
}

pub language Gauge {
  fn init(p: Gauge) -> State { return State(value: p.level, n: 0) }
  fn step(st: inout State, p: Gauge, nudge: [Nudge max 4]) { st.n += 1 }
  fn text(st: State, p: Gauge) -> String { return "gauge {st.n}" }
}

pub ui Gauge {
  /// Dial
  fn dial(st: State, p: Gauge, v: View) -> Node { return el(.div, .(), [text("{st.value}")]) }
  /// Table
  fn table(st: State, p: Gauge, v: View) -> Box { return col(.(), []) }
}
"#;

fn gauges() -> MemorySources {
    MemorySources::new().with_package("gauge", GAUGE)
}

fn gauge_file(show: &str) -> String {
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"gauge\" {{ Gauge }}\nlet a = Gauge()\nlet b = Gauge()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .show({show})\n"
    )
}

ok_files!(
    view_cell_ok,
    "wb.views",
    gauge_file(".row(items: [(1, a.view.dial), (1, b.view.table)])"),
    gauges()
);
bad_files!(
    view_cell_miss_bad,
    "wb.views",
    codes::HANDLE_MISS,
    gauge_file("a.view.dail"),
    gauges(),
    "Did you mean `dial`"
);
bad_files!(
    view_cell_none_bad,
    "wb.views",
    codes::HANDLE_MISS,
    gauge_file("a.view"),
    gauges(),
    "dial, table"
);
// a package with no `ui` block has no view to name
bad_files!(
    view_cell_no_ui_bad,
    "wb.views",
    codes::HANDLE_MISS,
    tiny_file("").replace(".show(first)", ".show(first.view.dial)"),
    tiny(),
    "no view"
);

// ---- [wb.stack] `.stack(items: [...])` lays views in one box, the first at the bottom, each with its `hits` ----
ok_files!(
    stack_ok,
    "wb.stack",
    gauge_file(".stack(items: [a.view.dial, .over(view: b.view.dial, hits: .all)])"),
    gauges()
);
bad_files!(
    stack_hits_bad,
    "wb.stack",
    "A033",
    gauge_file(".stack(items: [a.view.dial, .over(view: b.view.dial, hits: .some)])"),
    gauges(),
    "some"
);

// ---- [wb.page-controls] `page.out.<control>` shares a Control; `.hide(<part>.in.<control>)` takes one away ----
fn gauge_wired(steps: &str) -> String {
    format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"gauge\" {{ Gauge }}\nlet a = Gauge()\nlet b = Gauge()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n{steps}\n  .show(a)\n"
    )
}

ok_files!(
    page_out_ok,
    "wb.page-controls",
    gauge_wired("  .wire(from: page.out.nudge, to: a.in.nudge)\n  .wire(from: page.out.nudge, to: b.in.nudge)"),
    gauges()
);
ok_files!(
    page_out_other_name_ok,
    "wb.page-controls",
    gauge_wired("  .wire(from: page.out.both, to: a.in.nudge)"),
    gauges()
);
ok_files!(
    hide_ok,
    "wb.page-controls",
    gauge_wired("  .hide(a.in.nudge)"),
    gauges()
);
bad_files!(
    hide_an_output_bad,
    "wb.page-controls",
    codes::MISMATCH,
    gauge_wired("  .hide(a.out.value)"),
    gauges(),
    "In"
);
bad_files!(
    page_in_bad,
    "wb.page-controls",
    codes::HANDLE_MISS,
    gauge_wired("  .wire(from: page.in.nudge, to: a.in.nudge)"),
    gauges(),
    "page.out"
);
bad_files!(
    page_out_alone_bad,
    "wb.page-controls",
    codes::HANDLE_MISS,
    gauge_wired("  .wire(from: page.out, to: a.in.nudge)"),
    gauges(),
    "names no Control"
);

// `page.out["<part>.<control>"]` names a part's own Control, to feed another part from it
ok_files!(
    page_out_scoped_ok,
    "wb.page-controls",
    gauge_wired("  .wire(from: page.out[\"a.nudge\"], to: b.in.nudge)"),
    gauges()
);
bad_files!(
    page_out_scoped_not_a_name_bad,
    "wb.page-controls",
    codes::HANDLE_MISS,
    gauge_wired("  .wire(from: page.out[1], to: b.in.nudge)"),
    gauges(),
    "string"
);
