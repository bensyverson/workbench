//! `wb run`'s `drag` on a record drag (`drag: drag(<control>, <record>)`, `[drag.record]`, leaf nXI40k): the records
//! reach `step` as the page's pointer sends them, in a single Program and in a workbench file, and the guide's own
//! pendulum swings from where its bob is let go.

use wb_core::headless::{Page, Status, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

const GUIDE: &str = include_str!("../../../../guide/topics/simulation.md");

/// The package of the guide's pendulum block, which a Program file uses.
fn guide_pendulum() -> String {
    GUIDE
        .split("```bench\n")
        .skip(1)
        .map(|b| b.split("\n```").next().unwrap_or(""))
        .find(|b| b.contains("builder Pendulum"))
        .expect("the guide's pendulum")
        .to_owned()
}

fn package(label: &str, text: &str, entry: &str) -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), entry.into())),
        packages: vec![PackageDoc {
            label: label.into(),
            files: vec![Doc {
                path: format!("{label}.bench"),
                bytes: text.as_bytes().to_vec(),
            }],
        }],
    }
}

fn run(open: Open, script: &str) {
    let mut page = Page::open(open);
    let b = page.run_script(script);
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn the_guides_pendulum_swings_from_where_its_bob_is_let_go() {
    let entry = "bench 1\nuse pendulum { Pendulum }\npub let swinging = Pendulum()\n";
    // the bob starts near angle 0.5; dragged out level with the pivot it is let go at about a quarter turn
    run(
        package("pendulum", &guide_pendulum(), entry),
        "drag el=swing/1/0/0 to=1,0 steps=3\n\
         wait for=0.05\n\
         expect state=held value=false\n\
         expect state=angle above=1.4 below=1.6\n",
    );
}

const PAD: &str = r#"bench 1
use view { Node, View, Extent, DragPhase, el, text, drag, over, send }

frame sky: 2
enum Col { todo, done }

record Aim { who: int in 0...9, to: point2 @ sky = vec2(0.0, 0.0), phase: DragPhase = .preview }
record Move { card: int in 0...9, column: Col? }
record State { got: [String max 32] = [], moved: [String max 8] = [] }

export builder Pad { size: f64 in 0.2...2 = 1.0 }

pub language Pad {
  fn clock(p: Pad) -> Clock { return .demand }
  fn init(p: Pad) -> State { return State() }
  fn step(st: inout State, p: Pad, aim: [Aim max 8], shift: [Move max 8]) {
    for a in aim {
      if st.got.count < 32 {
        st.got.push("{a.who} {a.to.x:.2} {a.to.y:.2} {a.phase}")
      }
    }
    for m in shift {
      if st.moved.count < 8 && m.column == Col.done {
        st.moved.push("{m.card} done")
      }
    }
  }
  fn text(st: State, p: Pad) -> String { return st.got.join(";") }
}

pub ui Pad {
  frame sky(st: State, p: Pad) -> Extent {
    return Extent(min: vec2(-2.0, -2.0), max: vec2(2.0, 2.0), y: .up)
  }

  /// Pad
  fn board(st: State, p: Pad, v: View) -> Node @ sky {
    return el(.svg, .(), [
      el(.rect, .(x: -2.0, y: -2.0, width: 1.0, height: 1.0, fill: .ink(of: .accent), drag: drag(aim, Aim(who: 1))), []),
      el(.circle, .(at: vec2(1.0, 0.0), r: 14.0, on: send(aim, Aim(who: 2)), drag: drag(aim, Aim(who: 3))), []),
      el(.rect, .(x: 0.0, y: 1.0, width: 1.0, height: 1.0, fill: .ink(of: .ink), over: over(Col.done)), []),
      el(.rect, .(x: -2.0, y: 1.0, width: 1.0, height: 1.0, fill: .ink(of: .accent), drag: drag(shift, Move(card: 4))), []),
    ])
  }

  control aim = .record()
  control shift = .record()

  preview rest() -> (State, Pad) {
    return (State(), Pad())
  }
}
"#;

fn pad() -> Open {
    package("pad", PAD, "bench 1\nuse pad { Pad }\npub let pad = Pad()\n")
}

#[test]
fn a_drag_previews_at_each_move_and_commits_at_the_release_from_the_start_point() {
    run(
        pad(),
        "drag el=board/1/0/0 by=0.5,0.2\n\
         expect text=pad has=\"3 1.50 0.20 preview;3 1.50 0.20 commit\"\n\
         expect text=pad lacks=\"2 \"\n",
    );
}

#[test]
fn a_press_with_no_move_on_a_sender_that_drags_sends_the_click_alone() {
    run(
        pad(),
        "press el=board/1/0/0\n\
         expect text=pad has=\"2 1.00 0.00 preview\"\n\
         expect text=pad lacks=\"3 \"\n",
    );
}

#[test]
fn a_shape_in_the_frame_drags_to_the_pointer() {
    run(
        pad(),
        "drag el=board/0/0/0 to=-1,-1 steps=2\n\
         expect text=pad has=\"1 -1.00 -1.00 commit\"\n",
    );
}

#[test]
fn a_drag_let_go_over_a_target_names_it() {
    // the card rect (board/0/0/2) goes onto the column rect: its record's `column` is what the target's `over` gives
    run(
        pad(),
        "drag el=board/0/0/2 to=0.5,1.5\n\
         expect state=moved[0] has=\"4 done\"\n",
    );
}

/// A card-sorting view, `body` its svg's children: `step` logs each move as `<card>><onto> <phase>` (9 for no column).
fn cards(body: &str) -> Open {
    let text = format!(
        r#"bench 1
use view {{ Node, View, Extent, DragPhase, el, drag, over, send }}

frame sky: 2
record Move {{ card: int in 0...9, onto: int? = none, phase: DragPhase = .preview }}
record State {{ got: [String max 32] = [] }}

export builder Pad {{ size: f64 in 0.2...2 = 1.0 }}

pub language Pad {{
  fn clock(p: Pad) -> Clock {{ return .demand }}
  fn init(p: Pad) -> State {{ return State() }}
  fn step(st: inout State, p: Pad, shift: [Move max 8]) {{
    for m in shift {{
      if st.got.count < 32 {{
        st.got.push("{{m.card}}>{{m.onto ?? 9}} {{m.phase}}")
      }}
    }}
  }}
  fn text(st: State, p: Pad) -> String {{ return st.got.join(";") }}
}}

pub ui Pad {{
  frame sky(st: State, p: Pad) -> Extent {{
    return Extent(min: vec2(-100.0, -100.0), max: vec2(100.0, 100.0), y: .up)
  }}

  /// Pad
  fn board(st: State, p: Pad, v: View) -> Node @ sky {{
    return el(.svg, .(), [
{body}
    ])
  }}

  control shift = .record()

  preview rest() -> (State, Pad) {{
    return (State(), Pad())
  }}
}}
"#
    );
    package("pad", &text, "bench 1\nuse pad { Pad }\npub let pad = Pad()\n")
}

const CARD: &str = "el(.rect, .(x: -90.0, y: -90.0, width: 20.0, height: 20.0, fill: .ink(of: .ink), drag: drag(shift, Move(card: 1))), []),";

#[test]
fn a_shape_placed_by_at_is_a_target_where_it_is_drawn() {
    run(
        cards(&format!(
            "{CARD}\nel(.circle, .(at: vec2(50.0, 50.0), r: 14.0, over: over(2)), []),"
        )),
        "drag el=board/0/0/0 to=50,50\n\
         expect text=pad has=\"1>2 commit\"\n",
    );
}

#[test]
fn a_card_placed_by_at_is_no_target_away_from_where_it_is_drawn() {
    let card = |n: i32, x: &str| {
        format!(
            "el(.rect, .(at: vec2({x}, 50.0), x: -14.0, y: -14.0, width: 28.0, height: 28.0, drag: drag(shift, Move(card: {n})), over: over({n})), []),"
        )
    };
    // card 2 is the one let go, near the frame's origin, where neither card is drawn
    run(
        cards(&format!("{}\n{}", card(1, "-50.0"), card(2, "50.0"))),
        "drag el=board/2/0/0 to=6,6\n\
         expect text=pad lacks=commit\n",
    );
}

#[test]
fn a_sender_inside_a_drags_handle_drags_over_targets() {
    run(
        cards(
            "el(.g, .(drag: drag(shift, Move(card: 1))), [
               el(.rect, .(x: -90.0, y: -90.0, width: 20.0, height: 20.0, fill: .ink(of: .ink), on: send(shift, Move(card: 3, phase: .commit))), []),
             ]),
             el(.rect, .(x: 40.0, y: 40.0, width: 20.0, height: 20.0, fill: .ink(of: .accent), over: over(2)), []),",
        ),
        "drag el=board/0/0/0/0 to=50,50\n\
         expect text=pad has=\"1>2 commit\"\n",
    );
}

#[test]
fn a_record_drag_in_a_workbench_files_part_reaches_its_step() {
    let entry = "bench 1\nuse workbench { Workbench }\nuse pad { Pad }\nlet first = Pad()\npub let w = Workbench()\n  \
                 .part(first)\n  .show(first.view.board)\n";
    run(
        package("pad", PAD, entry),
        "drag el=first.board/1/0/0 by=0.5,0.2\n\
         expect text=first has=\"3 1.50 0.20 preview;3 1.50 0.20 commit\"\n",
    );
}

#[test]
fn a_handle_placed_by_at_with_its_own_x_and_y_is_aimed_where_it_is_drawn() {
    // card 1 is drawn at -50,50 and card 2 at 50,50; dragged 53,-47 from where it is drawn, card 1 lands on a
    // column at 3,3, where neither card is. Aimed at the frame's origin, the same `by=` would land at 53,53 and
    // find nothing, and a record drag over no target commits nothing.
    let card = |n: i32, x: &str| {
        format!(
            "el(.rect, .(at: vec2({x}, 50.0), x: -14.0, y: -14.0, width: 28.0, height: 28.0, drag: drag(shift, Move(card: {n}))), []),"
        )
    };
    run(
        cards(&format!(
            "{}\n{}\nel(.rect, .(x: -7.0, y: -7.0, width: 14.0, height: 14.0, fill: .ink(of: .accent), over: over(2)), []),",
            card(1, "-50.0"),
            card(2, "50.0")
        )),
        "drag el=board/1/0/0 by=53,-47\n\
         expect text=pad has=\"1>2 commit\"\n",
    );
}

#[test]
fn a_record_drag_that_finds_no_target_says_what_wb_run_cannot_test() {
    // `wb run` hit-tests no path (leaf iX318x: and no text, a stroke-only shape, an image or an HTML box), so a
    // drag onto one finds no target: the block says so and names what it cannot test, rather than being silent
    let mut page = Page::open(cards(&format!(
        "{CARD}\nel(.path, .(d: \"M40 40 L60 40 L60 60 Z\", fill: .ink(of: .accent), over: over(2)), []),"
    )));
    let b = page.run_script(
        "drag el=board/0/0/0 to=55,45\n\
         expect text=pad lacks=commit\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    assert_eq!(b.counts(), (2, 0, 0), "{}", batch_text(&b));
    assert!(
        matches!(
            &b.blocks[0].status,
            Status::Note(n)
                if n.contains("no target") && n.contains("path") && n.contains("text") && n.contains("image")
        ),
        "the drag's block says what wb run cannot test: {:?}",
        b.blocks[0].status
    );
}

/// An HTML view (leaf YNbs0n): a card div a person drags and a drop div, neither placed by a shape, so
/// headless has no position for either.
const HTML_PAD: &str = r#"bench 1
use view { Node, View, el, text, drag, over, DragPhase }

export builder Pad { size: f64 in 0.2...2 = 1.0 }

record Move { card: int in 0...9, onto: int? = none, phase: DragPhase = .preview }
record State { got: [String max 32] = [] }

pub language Pad {
  fn clock(p: Pad) -> Clock { return .demand }
  fn init(p: Pad) -> State { return State() }
  fn step(st: inout State, p: Pad, shift: [Move max 8]) {
    for m in shift {
      if st.got.count < 32 {
        st.got.push("{m.card}>{m.onto ?? 9} {m.phase}")
      }
    }
  }
  fn text(st: State, p: Pad) -> String { return st.got.join(";") }
}

pub ui Pad {
  /// Pad
  fn board(st: State, p: Pad, v: View) -> Node {
    return el(.div, .(), [
      el(.div, .(drag: drag(shift, Move(card: 1))), [text("card")]),
      el(.div, .(over: over(2)), [text("drop here")]),
    ])
  }
  control shift = .record()
}
"#;

fn html_pad() -> Open {
    package("pad", HTML_PAD, "bench 1\nuse pad { Pad }\npub let pad = Pad()\n")
}

#[test]
fn a_drag_let_go_over_an_html_target_names_the_view_whose_targets_wb_run_cannot_find() {
    // leaf YNbs0n: an HTML box has no position headless, so the drop target (board/1) is one `wb run`
    // can never find; the drag's note names the view and its target, not only the kinds it cannot test
    let mut page = Page::open(html_pad());
    let b = page.run_script(
        "drag el=board/0 to=400,300\n\
         expect text=pad lacks=commit\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(
        matches!(
            &b.blocks[0].status,
            Status::Note(n)
                if n.contains("no target")
                    && n.contains("board")
                    && n.contains("board/1")
                    && n.contains("HTML box")
        ),
        "the drag's block names the view and its HTML target: {:?}",
        b.blocks[0].status
    );
}

#[test]
fn a_drag_let_go_over_no_hit_testable_target_names_the_view_and_its_targets() {
    // the pane's target is a filled circle, one `wb run` can hit-test, and the pointer was let go over
    // none: the note names the view and its targets without blaming kinds it cannot test
    let mut page = Page::open(cards(&format!(
        "{CARD}\nel(.circle, .(at: vec2(50.0, 50.0), r: 14.0, over: over(2)), []),"
    )));
    let b = page.run_script(
        "drag el=board/0/0/0 to=-50,-50\n\
         expect text=pad lacks=commit\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(
        matches!(
            &b.blocks[0].status,
            Status::Note(n)
                if n.contains("no target")
                    && n.contains("board/1/0/0")
                    && !n.contains("cannot hit-test")
        ),
        "the drag's block names the view and its targets, without blaming kinds: {:?}",
        b.blocks[0].status
    );
}

#[test]
fn a_drag_shorter_than_the_slop_says_it_was_a_click_and_not_a_missed_target() {
    // a record drag that never began (under DRAG_SLOP px) sends no record: the note says so with the distance,
    // and does not blame the targets the pointer was never carried to (leaf YNbs0n)
    let mut page = Page::open(cards(&format!(
        "{CARD}\nel(.circle, .(at: vec2(50.0, 50.0), r: 14.0, over: over(2)), []),"
    )));
    let b = page.run_script(
        "drag el=board/0/0/0 by=0.5,0\n\
         expect text=pad lacks=commit\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(
        matches!(
            &b.blocks[0].status,
            Status::Note(n)
                if n.contains("under the 3 px slop") && n.contains("click") && !n.contains("no target")
        ),
        "the note names the slop and the click: {:?}",
        b.blocks[0].status
    );
}

#[test]
fn a_short_drag_on_a_view_with_no_targets_says_it_was_a_click_too() {
    let mut page = Page::open(pad());
    let b = page.run_script(
        "drag el=board/1/0/0 by=0.01,0\n\
         expect text=pad lacks=\"3 \"\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(
        matches!(&b.blocks[0].status, Status::Note(n) if n.contains("under the 3 px slop")),
        "{:?}",
        b.blocks[0].status
    );
}

#[test]
fn a_drag_past_the_slop_gets_no_click_note() {
    let mut page = Page::open(pad());
    let b = page.run_script("drag el=board/1/0/0 by=0.5,0.2\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(
        !matches!(&b.blocks[0].status, Status::Note(n) if n.contains("slop")),
        "{:?}",
        b.blocks[0].status
    );
}
