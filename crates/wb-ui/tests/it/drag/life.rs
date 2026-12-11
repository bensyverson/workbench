//! A drag's life (`[drag.record]`, `[drag.skip]`, `[gesture.release]`; the retired JS view module's drag.js's
//! `createDragger`): it begins after 3 px, previews at most once a frame, commits at the release, says
//! `outside` on leaving every target, cancels after a preview, and sends nothing it cannot complete.

use super::fixture::{FRAME, checked, controls, shown, spec_of, with_over};
use bench_check::Checked;
use wb_ui::controls::{Field, Record};
use wb_ui::drag::{DRAG_SLOP, DragSpec};
use wb_ui::dragger::{Dragger, Pointer, Scene, Sent};
use wb_ui::node::Extent;
use wb_ui::play::{Literal, Phase, Player, Seams, WriteProblem};
use wb_ui::release::{Rect, released_off_page};
use wb_ui::view::View;

struct Rig {
    c: Checked,
    view: View,
    extent: Option<Extent>,
    todo: u32,
    doing: u32,
    dragger: Dragger,
    sent: Vec<Sent>,
}

impl Rig {
    fn new(view_name: &str, extent: Option<Extent>) -> Rig {
        let c = checked();
        let view = shown(&c, view_name, extent.as_ref());
        let (todo, doing) = if view_name == "cards" {
            (
                with_over(&c, &view, &Field::Member("todo".into())),
                with_over(&c, &view, &Field::Member("doing".into())),
            )
        } else {
            (0, 0)
        };
        Rig {
            c,
            view,
            extent,
            todo,
            doing,
            dragger: Dragger::new(),
            sent: Vec::new(),
        }
    }

    fn spec(&self, n: usize) -> DragSpec {
        spec_of(&self.c, &self.view, n).1
    }

    /// The pointer at pixel `x`: column `todo` under 100, `doing` under 200, nothing past. Its frame point is `(x, y)`.
    fn at(&self, x: f64, y: f64) -> Pointer {
        let under = if x < 100.0 {
            vec![self.todo]
        } else if x < 200.0 {
            vec![self.doing]
        } else {
            vec![]
        };
        Pointer {
            px: [x, y],
            frame: Some([x, y]),
            under,
        }
    }

    fn with_scene<R>(&mut self, f: impl FnOnce(&mut Dragger, &Scene) -> R) -> R {
        let scene = Scene {
            ck: &self.c,
            view: &self.view,
            extent: self.extent.as_ref(),
        };
        f(&mut self.dragger, &scene)
    }

    fn press(&mut self, spec: usize, x: f64, y: f64) -> bool {
        let (s, p) = (self.spec(spec), self.at(x, y));
        self.dragger.press(s, p)
    }

    fn start(&mut self, x: f64) -> bool {
        self.press(0, x, 0.0)
    }

    fn go(&mut self, x: f64, y: f64) -> bool {
        let p = self.at(x, y);
        self.dragger.moved(p)
    }

    fn frame(&mut self) {
        let s = self.with_scene(|d, sc| d.flush(sc));
        self.sent.extend(s);
    }

    fn up(&mut self, x: f64, y: f64) {
        let p = self.at(x, y);
        let s = self.with_scene(|d, sc| d.release(sc, p));
        self.sent.extend(s);
    }

    fn cancel(&mut self) {
        let s = self.dragger.cancel();
        self.sent.extend(s);
    }

    fn records(&self) -> Vec<String> {
        self.sent.iter().map(|s| s.record.json()).collect()
    }

    fn phases(&self) -> Vec<Phase> {
        self.sent.iter().map(|s| s.phase).collect()
    }
}

const ROLL: Extent = FRAME;

#[test]
fn a_press_and_release_in_place_sends_nothing_it_is_a_click_and_the_click_is_not_swallowed() {
    let mut r = Rig::new("cards", None);
    r.start(10.0);
    assert!(!r.go(10.0 + DRAG_SLOP - 1.0, 0.0));
    r.up(11.0, 0.0);
    r.frame();
    assert!(r.sent.is_empty());
    assert!(!r.dragger.swallows(1));
}

#[test]
fn a_drag_begins_after_3_px_previews_at_each_change_at_most_once_a_frame_and_commits_at_the_release() {
    let mut r = Rig::new("cards", None);
    r.start(10.0);
    assert!(r.go(10.0 + DRAG_SLOP, 0.0), "the move that begins it");
    assert!(!r.go(20.0, 0.0));
    assert!(r.sent.is_empty(), "a preview waits for the frame");
    r.frame();
    r.go(30.0, 0.0);
    r.frame();
    r.go(120.0, 0.0);
    r.go(130.0, 0.0);
    r.frame();
    r.up(130.0, 0.0);
    r.frame();
    assert_eq!(
        r.records(),
        [
            r#"{"card":1,"column":"todo","stage":"preview"}"#,
            r#"{"card":1,"column":"doing","stage":"preview"}"#,
            r#"{"card":1,"column":"doing","stage":"commit"}"#,
        ]
    );
    assert_eq!(r.phases(), [Phase::Preview, Phase::Preview, Phase::Commit]);
    assert!(r.sent.iter().all(|s| s.control == "shift"));
    assert!(r.dragger.swallows(1), "no click follows a drag that began");
    assert!(!r.dragger.swallows(0), "a key's click is a click");
}

#[test]
fn leaving_every_target_sends_one_outside_with_the_last_record_returning_previews_again_and_releasing_out_there_cancels()
 {
    let mut r = Rig::new("cards", None);
    r.start(0.0);
    r.go(50.0, 0.0);
    r.frame();
    r.go(300.0, 0.0);
    r.frame();
    r.go(310.0, 0.0);
    r.frame();
    r.go(50.0, 0.0);
    r.frame();
    r.go(300.0, 0.0);
    r.frame();
    r.up(300.0, 0.0);
    let stages: Vec<&str> = ["preview", "outside", "preview", "outside", "cancel"].to_vec();
    assert_eq!(
        r.records(),
        stages
            .iter()
            .map(|s| format!(r#"{{"card":1,"column":"todo","stage":"{s}"}}"#))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        r.phases(),
        [
            Phase::Preview,
            Phase::Preview,
            Phase::Preview,
            Phase::Preview,
            Phase::Commit
        ],
        "outside is a preview and cancel is the last send"
    );
}

#[test]
fn a_drag_that_needs_a_target_and_has_seen_none_sends_nothing_however_it_ends() {
    let mut r = Rig::new("cards", None);
    r.start(300.0);
    r.go(320.0, 0.0);
    r.frame();
    r.up(330.0, 0.0);
    r.start(300.0);
    r.go(320.0, 0.0);
    r.frame();
    r.cancel();
    assert!(r.sent.is_empty());
}

#[test]
fn escape_a_lost_pointer_a_scrub_or_a_new_text_drops_the_drag_and_sends_cancel_after_a_preview_once() {
    let mut r = Rig::new("cards", None);
    r.start(0.0);
    r.go(50.0, 0.0);
    r.frame();
    r.go(150.0, 0.0);
    r.cancel();
    r.cancel();
    r.frame();
    r.up(150.0, 0.0);
    assert_eq!(
        r.records(),
        [
            r#"{"card":1,"column":"todo","stage":"preview"}"#,
            r#"{"card":1,"column":"todo","stage":"cancel"}"#
        ]
    );
    assert_eq!(r.phases(), [Phase::Preview, Phase::Commit]);
    // no click follows a cancel (leaf fS0c1F), so the next click belongs to whoever makes it
    assert!(!r.dragger.swallows(1));
    assert!(!r.dragger.is_held());
    let mut early = Rig::new("cards", None);
    early.start(0.0);
    early.go(50.0, 0.0);
    early.cancel();
    early.frame();
    assert!(early.sent.is_empty(), "before any preview nothing is sent");
}

#[test]
fn a_release_off_the_page_cancels_by_the_one_release_rule() {
    let mut r = Rig::new("cards", None);
    r.start(0.0);
    r.go(50.0, 0.0);
    r.frame();
    r.go(900.0, 0.0);
    let page = Rect {
        left: 0.0,
        top: 0.0,
        right: 800.0,
        bottom: 600.0,
    };
    assert!(released_off_page(Some(&page), [900.0, 0.0]));
    r.cancel();
    assert_eq!(
        r.records().last().unwrap(),
        r#"{"card":1,"column":"todo","stage":"cancel"}"#
    );
}

#[test]
fn without_a_phase_field_one_record_is_sent_at_the_release_cancelled_none_over_no_target_none() {
    let mut r = Rig::new("cards", None);
    r.press(3, 0.0, 0.0);
    r.go(50.0, 0.0);
    r.frame();
    r.go(150.0, 0.0);
    r.frame();
    assert!(r.sent.is_empty());
    r.up(150.0, 0.0);
    r.press(3, 0.0, 0.0);
    r.go(50.0, 0.0);
    r.cancel();
    r.press(3, 0.0, 0.0);
    r.go(50.0, 0.0);
    r.up(300.0, 0.0);
    assert_eq!(r.records(), [r#"{"card":5,"column":"doing"}"#]);
    assert_eq!(r.phases(), [Phase::Commit]);
    assert_eq!(r.sent[0].control, "plain");
}

#[test]
fn a_point_drag_follows_the_pointers_travel_from_its_at_and_commits_wherever_it_is_let_go() {
    let mut r = Rig::new("roll", Some(ROLL));
    r.press(1, 53.0, 42.0);
    r.go(63.0, 62.0);
    r.frame();
    r.up(900.0, 62.0);
    assert_eq!(
        r.records(),
        [
            r#"{"note":7,"to":[60,60],"phase":"preview"}"#,
            r#"{"note":7,"to":[200,60],"phase":"commit"}"#
        ]
    );
}

#[test]
fn with_from_the_point_is_it_moved_as_far_as_the_pointer_has_traveled_and_it_wins_over_at() {
    let mut r = Rig::new("roll", Some(ROLL));
    r.press(2, 53.0, 42.0);
    r.go(63.0, 62.0);
    r.frame();
    r.up(900.0, 0.0);
    assert_eq!(
        r.records(),
        [
            r#"{"note":8,"to":[30,50],"phase":"preview"}"#,
            r#"{"note":8,"to":[200,0],"phase":"commit"}"#
        ]
    );
}

#[test]
fn a_point_with_no_frame_to_point_in_sends_nothing() {
    let mut r = Rig::new("roll", Some(ROLL));
    r.press(1, 53.0, 42.0);
    let mut p = r.at(63.0, 62.0);
    p.frame = None;
    r.dragger.moved(p);
    r.frame();
    let mut up = r.at(70.0, 62.0);
    up.frame = None;
    let s = r.with_scene(|d, sc| d.release(sc, up));
    assert!(s.is_empty() && r.sent.is_empty());
}

#[test]
fn two_presses_do_not_make_two_drags_and_a_new_press_forgets_the_last_ones_swallow() {
    let mut r = Rig::new("cards", None);
    assert!(r.start(0.0));
    assert!(!r.start(40.0));
    r.go(50.0, 0.0);
    r.up(50.0, 0.0);
    assert!(r.dragger.swallows(1));
    r.dragger.reset();
    assert!(!r.dragger.swallows(1));
}

#[test]
fn records_the_dragger_sends_are_judged_and_delivered_through_the_player_as_any_control_record() {
    #[derive(Default)]
    struct Log(Vec<(String, String, Phase)>);
    impl Seams for Log {
        fn deliver(&mut self, control: &str, record: &Record, phase: Phase) {
            self.0.push((control.into(), record.json(), phase));
        }
        fn write_problem(&mut self, _: &str) -> Option<WriteProblem> {
            None
        }
        fn preview(&mut self, _: &str, _: Literal) {}
        fn commit(&mut self, _: &str, _: Literal) -> Result<(), WriteProblem> {
            Ok(())
        }
    }
    let mut r = Rig::new("cards", None);
    let mut player = Player::new(controls(&r.c), Log::default());
    r.start(0.0);
    r.go(50.0, 0.0);
    r.frame();
    r.up(150.0, 0.0);
    for s in &r.sent {
        player.play(&s.control, &s.record, s.phase).expect("judged and played");
    }
    assert_eq!(
        player
            .seams
            .0
            .iter()
            .map(|(c, j, p)| (c.as_str(), j.as_str(), *p))
            .collect::<Vec<_>>(),
        [
            (
                "shift",
                r#"{"card":1,"column":"todo","stage":"preview"}"#,
                Phase::Preview
            ),
            (
                "shift",
                r#"{"card":1,"column":"doing","stage":"commit"}"#,
                Phase::Commit
            )
        ]
    );
}

#[test]
fn ids_under_the_pointer_the_view_does_not_hold_are_no_target_and_never_panic() {
    let mut r = Rig::new("cards", None);
    r.start(0.0);
    r.go(50.0, 0.0);
    for under in [vec![u32::MAX, 0, 1, 2], vec![u32::MAX; 4096], Vec::new()] {
        let p = Pointer {
            px: [60.0, 0.0],
            frame: Some([60.0, 0.0]),
            under,
        };
        r.dragger.moved(p);
        r.frame();
    }
    let p = Pointer {
        px: [70.0, 0.0],
        frame: Some([70.0, 0.0]),
        under: vec![u32::MAX, 7_777_777],
    };
    r.with_scene(|d, sc| assert!(d.release(sc, p).is_empty(), "no target: nothing is committed"));
    assert!(r.sent.is_empty());
}
