//! A destination's limit in a run that really calls out (bench/HOST.md `[host.limit]`): the count is checked and taken
//! in one act, is the file's and outlives edits, restarts, lost workers and a person's new run, its windows roll with
//! the wall clock, and the run's list lets a limit be lowered but not raised.

use crate::fetch_page::*;
use wb_abi::{Request, RunSlots};
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session_run::{MOST_OWN_ANSWERS, SessionRun, Taken, WallSource};
use wb_host::{Capability, Place};

/// 2026-01-01T12:00:00Z, in ms.
const NOON: f64 = 1_767_268_800_000.0;
const MINUTE: f64 = 60_000.0;

/// A GET at every tick, told apart by the tick.
const GETS: &str = "st.n = st.n + 1
    asks.push(api.get(\"/rate\", \"{st.n}\"))";

/// Four GETs at the first tick.
const BURST: &str = "if st.n == 0 {
      st.n = 1
      asks.push(api.get(\"/r\", \"a\"))
      asks.push(api.get(\"/r\", \"b\"))
      asks.push(api.get(\"/r\", \"c\"))
      asks.push(api.get(\"/r\", \"d\"))
    }";

const BARE: &str = "Endpoint(origin: \"https://a.example\")";

/// `text` with `limit` on its endpoint; `""` leaves it with none.
fn limit(text: &str, limit: &str) -> String {
    assert!(text.contains(BARE));
    match limit {
        "" => text.to_owned(),
        limit => text.replace(
            BARE,
            &format!("Endpoint(origin: \"https://a.example\", limit: {limit})"),
        ),
    }
}

fn limited(of: &str, ask: &str) -> String {
    limit(&app(ask), of)
}

fn refused(p: &Page) -> usize {
    count(&p.said(), "|refused limited")
}

fn at(p: &mut Page, minutes: f64) {
    p.run.set_wall_browser(NOON + minutes * MINUTE, 0);
}

fn noon_worker(denied: &[Capability]) -> SessionRun {
    let mut w = worker(denied);
    w.set_wall_browser(NOON, 0);
    w
}

/// An open page whose clock reads noon, its editor core holding the text.
fn open(text: &str) -> Page {
    let mut p = Page::new();
    p.make = noon_worker;
    at(&mut p, 0.0);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p
}

#[test]
fn several_requests_of_one_step_cannot_pass_one_limit() {
    let mut p = open(&limited(".(perHour: 2)", BURST));
    p.frames(3.0);
    assert_eq!(p.tags(), ["a", "b"], "{}", p.said());
    assert_eq!(refused(&p), 2, "{}", p.said());
}

/// Two POSTs of one step.
const TWO_POSTS: &str = "if st.n == 0 {
      st.n = 1
      st.sent = 2
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"a\"))
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"b\"))
    }";

#[test]
fn writes_released_together_cannot_pass_one_limit() {
    let mut p = open(&limited(".(perHour: 1)", TWO_POSTS));
    p.frames(2.5);
    assert!(p.performed.is_empty());
    assert_eq!(refused(&p), 0, "counted before the store confirmed: {}", p.said());
    p.confirm(Ok(()));
    p.frames(2.0);
    assert_eq!(p.tags(), ["a"], "{}", p.said());
    assert_eq!(refused(&p), 1, "{}", p.said());
}

#[test]
fn a_write_whose_store_write_fails_spends_nothing() {
    let mut p = open(&limited(
        ".(perHour: 1)",
        "st.n = st.n + 1
    if st.n == 1 || st.n == 3 {
      st.sent = st.sent + 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\"))
    }",
    ));
    p.frames(1.5);
    p.confirm(Err("quota"));
    p.frames(2.5);
    p.confirm(Ok(()));
    p.frames(1.0);
    assert_eq!(p.tags(), ["3"], "{}", p.said());
}

#[test]
fn a_write_left_waiting_by_a_persons_new_run_spends_nothing() {
    let text = limited(".(perHour: 1)", POST);
    let mut p = open(&text);
    p.frames(1.5);
    assert!(p.performed.is_empty());
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 2000.0);
    let j = settled(&mut p.core, None, 3000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p.frames(3.0);
    p.confirm(Ok(()));
    p.frames(2.0);
    assert_eq!(p.tags(), ["pay"], "{}", p.said());
}

// the write is counted when it goes, not when it was pushed: else a later count would move back to the push
#[test]
fn a_write_the_store_held_is_counted_when_it_goes() {
    let text = limited(
        ".(perHour: 2)",
        "st.n = st.n + 1
    if st.n == 1 {
      st.sent = 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\"))
    }
    if st.n == 8 || st.n == 12 { asks.push(api.get(\"/rate\", \"{st.n}\")) }",
    )
    .replace("seconds: 1.0", "seconds: 600.0");
    let store = wb_base::parse("{}").expect("an object");
    let mut s = SessionRun::new()
        .with_host(Place::Headless, Vec::new())
        .with_wall(WallSource::Simulated {
            epoch_at_zero_ms: NOON as i64,
            offset_minutes: 0,
        })
        .with_store(store);
    s.take(&job(1, &text), None);
    s.show_frame(0);
    let mut seqs = Vec::new();
    let mut sent = 0;
    let mut steps = |s: &mut SessionRun, n: usize, seqs: &mut Vec<u32>| {
        for _ in 0..n {
            s.step_once();
            for r in s.kept_frame().requests {
                if let Request::KeptSave { seq, .. } = r {
                    seqs.extend((seq != 0).then_some(seq));
                }
            }
            sent += s.take_fetches().len();
        }
    };
    // the read at 70 minutes, the write released at about 80, a read at 110 that is the third within the hour
    steps(&mut s, 9, &mut seqs);
    for seq in seqs.clone() {
        s.kept_saved(seq, Ok(()));
    }
    steps(&mut s, 6, &mut seqs);
    assert_eq!(
        sent,
        2,
        "{}",
        s.live()
            .expect("a run")
            .state_json()
            .get("said")
            .and_then(|v| v.as_str())
            .unwrap_or("")
    );
}

// a recovered run steps before its store is read, so its write is asked, waits for the read and is asked afresh
#[test]
fn a_write_that_waits_for_the_store_to_be_read_is_counted_once() {
    let text = limited(
        ".(perHour: 2)",
        "st.n = st.n + 1
    if st.n == 1 || st.n == 4 {
      st.sent = st.sent + 1
      asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"{st.n}\"))
    }",
    );
    let mut p = open(&text);
    p.frames(1.5);
    p.lose(&text);
    p.frames(4.0);
    p.loaded(Some("{}"));
    p.confirm(Ok(()));
    p.frames(2.0);
    assert_eq!(p.tags(), ["4"], "{}", p.said());
    assert_eq!(refused(&p), 0, "{}", p.said());
}

fn started(of: &str) -> String {
    limit(&STARTED.replace("method: .post", "method: .get"), of)
}

#[test]
fn an_edit_that_restarts_the_run_leaves_the_count() {
    let text = started(".(perHour: 1)");
    let mut p = opened(&text);
    assert_eq!(p.tags(), ["start"]);
    assert_eq!(
        p.edit(&text.replace("/// Board", "/// Panel"), 2000.0),
        Taken::Restarted
    );
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
    assert_eq!(refused(&p), 1, "{}", p.said());
}

#[test]
fn a_persons_new_run_leaves_the_count() {
    let text = started(".(perHour: 1)");
    let mut p = opened(&text);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 2000.0);
    let j = settled(&mut p.core, None, 3000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "{}", p.said());
    assert_eq!(refused(&p), 1, "{}", p.said());
}

fn lost(log_arrives: bool) {
    let text = limited(".(perHour: 2)", GETS);
    let mut p = Page::new();
    p.make = noon_worker;
    at(&mut p, 0.0);
    p.log_arrives = log_arrives;
    p.open(&text);
    p.frames(2.5);
    assert_eq!(p.performed.len(), 2);
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(4.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
    assert!(refused(&p) > 0, "{}", p.said());
    // and again: the count went on to the second fresh worker
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

#[test]
fn a_lost_worker_leaves_the_count() {
    lost(true);
}

#[test]
fn a_lost_worker_whose_log_never_arrived_leaves_the_count() {
    lost(false);
}

#[test]
fn a_fresh_worker_after_a_trap_has_the_count() {
    let text = limited(".(perHour: 1)", GETS);
    let mut p = opened(&text);
    p.frames(1.5);
    assert_eq!(p.performed.len(), 1);
    p.trap();
    p.make = worker;
    p.edit(&text.replace("/// Board", "/// Panel"), 2000.0);
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(p.performed.len(), 1, "{}", p.said());
}

/// `GETS` under `of`, run past its first requests at noon.
fn polling(of: &str) -> Page {
    let mut p = open(&limited(of, GETS));
    p.frames(2.5);
    p
}

#[test]
fn an_hour_lets_go_after_an_hour_and_not_before() {
    let mut p = polling(".(perHour: 1)");
    for minutes in [30.0, 59.0, 60.0] {
        at(&mut p, minutes);
        p.frames(1.0);
        assert_eq!(p.performed.len(), 1, "at {minutes}: {}", p.said());
    }
    at(&mut p, 61.0);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

#[test]
fn a_day_lets_go_after_a_day_and_an_hour_limit_does_not_shorten_it() {
    let mut p = polling(".(perHour: 5, perDay: 2)");
    for minutes in [61.0, 1440.0] {
        at(&mut p, minutes);
        p.frames(1.0);
        assert_eq!(p.performed.len(), 2, "at {minutes}: {}", p.said());
    }
    at(&mut p, 1441.0);
    p.frames(3.0);
    assert_eq!(p.performed.len(), 4, "{}", p.said());
}

#[test]
fn a_clock_set_back_frees_nothing_and_blocks_no_longer_than_the_window() {
    let mut p = polling(".(perHour: 1)");
    at(&mut p, -600.0);
    p.frames(1.0);
    assert_eq!(p.performed.len(), 1, "{}", p.said());
    at(&mut p, -600.0 + 61.0);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

#[test]
fn a_clock_set_back_before_a_lost_worker_still_lets_go() {
    let text = limited(".(perHour: 1)", GETS);
    let mut p = polling(".(perHour: 1)");
    at(&mut p, -600.0);
    p.frames(1.0);
    p.make = |d| {
        let mut w = worker(d);
        w.set_wall_browser(NOON + (-600.0 + 61.0) * MINUTE, 0);
        w
    };
    p.lose(&text);
    p.loaded(Some("{}"));
    p.frames(4.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

#[test]
fn a_clock_set_forward_past_the_window_lets_go() {
    let mut p = polling(".(perHour: 1)");
    at(&mut p, 120.0);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
    // and set back again, what was made since still counts
    at(&mut p, 0.0);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

#[test]
fn two_endpoints_that_differ_in_limit_alone_share_one_count_each_held_to_its_own() {
    let burst = "if st.n == 0 {
      st.n = 1
      asks.push(api.get(\"/r\", \"a\"))
      asks.push(wide.get(\"/r\", \"b\"))
      asks.push(api.get(\"/r\", \"c\"))
      asks.push(wide.get(\"/r\", \"d\"))
    }";
    let text = limited(".(perHour: 1)", burst).replace(
        "record State {",
        "let wide: Endpoint = Endpoint(origin: \"https://a.example\", limit: .(perHour: 3))\n\nrecord State {",
    );
    let mut p = open(&text);
    p.frames(2.0);
    assert_eq!(p.tags(), ["a", "b", "d"], "{}", p.said());
}

#[test]
fn a_request_refused_before_the_limit_does_not_count() {
    let burst = "if st.n == 0 {
      st.n = 1
      asks.push(api.get(\"//elsewhere\", \"bad\"))
      asks.push(api.get(\"/r\", \"good\"))
    }";
    let mut p = open(&limited(".(perHour: 1)", burst));
    p.frames(2.0);
    assert_eq!(p.tags(), ["good"], "{}", p.said());
    assert_eq!(refused(&p), 0, "{}", p.said());
}

#[test]
fn a_refused_request_does_not_count_so_the_limit_lets_go() {
    let mut p = polling(".(perHour: 1)");
    for minutes in [20.0, 40.0] {
        at(&mut p, minutes);
        p.frames(1.0);
    }
    at(&mut p, 61.0);
    p.frames(2.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
}

fn card(p: &Page) -> bool {
    p.run.pane_node(PaneAct::RunAnyway).is_some()
}

#[test]
fn a_limit_added_or_lowered_asks_nothing_and_counts_what_was_made_before() {
    let mut p = polling("");
    assert_eq!(p.performed.len(), 2);
    let taken = p.edit(&limited(".(perHour: 2)", GETS), 2000.0);
    assert_ne!(taken, Taken::Kept, "{}", p.run.pane_markup());
    assert!(!card(&p), "{}", p.run.pane_markup());
    p.frames(3.0);
    assert_eq!(p.performed.len(), 2, "{}", p.said());
    assert!(refused(&p) > 0, "{}", p.said());
}

#[test]
fn a_limit_raised_or_removed_is_held_on_the_card_which_names_it() {
    for (raised, words) in [
        (".(perHour: 50)", "https://a.example, at most 50 an hour"),
        ("", "https://a.example, with no limit"),
    ] {
        let mut p = polling(".(perHour: 2)");
        assert_eq!(p.edit(&limited(raised, GETS), 2000.0), Taken::Kept, "{raised}");
        assert!(card(&p), "{raised}");
        let markup = p.run.pane_markup();
        assert!(markup.contains(words), "{raised}: {markup}");
        assert!(markup.contains("at most 2 an hour"), "{raised}: {markup}");
        p.frames(2.0);
        assert_eq!(p.performed.len(), 2, "{raised}: the old text runs under the old limit");
        p.approve();
        p.frames(2.0);
        assert!(p.performed.len() > 2, "{raised}: {}", p.said());
    }
}

#[test]
fn a_limit_lowered_and_put_back_asks_nothing() {
    let mut p = polling(".(perHour: 20)");
    assert_ne!(p.edit(&limited(".(perHour: 3)", GETS), 2000.0), Taken::Kept);
    assert_ne!(p.edit(&limited(".(perHour: 20)", GETS), 20000.0), Taken::Kept);
    assert!(!card(&p), "{}", p.run.pane_markup());
}

#[test]
fn a_lowered_limit_does_not_send_a_held_write_again() {
    let text = limit(STARTED, ".(perHour: 5)");
    let mut p = opened(&text);
    assert_eq!(p.tags(), ["start"]);
    let lower = limit(STARTED, ".(perHour: 4)").replace("/// Board", "/// Panel");
    p.edit(&lower, 2000.0);
    p.frames(2.0);
    assert_eq!(p.tags(), ["start"], "sent again: {}", p.said());
    // the person is asked, told it was already sent, and this page's person says no (`[host.approval]`)
    assert_eq!(count(&p.said(), "|refused declined"), 1, "{}", p.said());
}

#[test]
fn a_limit_below_one_stops_a_run_at_its_start() {
    for bad in [".(perHour: 0)", ".(perDay: -3)"] {
        let mut s = SessionRun::new().with_host(Place::Page, Vec::new()).with_performer();
        s.take(&job(1, &limited(bad, GETS)), None);
        assert!(s.live().is_none(), "{bad}");
    }
}

#[test]
fn an_ask_is_limited_as_a_fetch_is() {
    let text = "bench 1
use host { Model, Ask, Answered }
use view { Node, View, el, text }

let ai: Model = Model(limit: .(perHour: 1))

record State { n: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, asks: inout [Ask max 4], got: [Answered max 4]) {
    st.n = st.n + 1
    if st.n < 4 { asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")], tag: \"{st.n}\")) }
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + \"|done\"
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";
    let mut p = Page::new();
    p.make = |d| {
        SessionRun::new()
            .with_host(Place::Artifact, d.to_vec())
            .with_model_performer()
    };
    p.run = (p.make)(&[]);
    p.open(text);
    p.frames(5.0);
    assert_eq!(p.performed.len(), 1, "{}", p.said());
    assert_eq!(refused(&p), 2, "{}", p.said());
    assert!(!p.calls[0].1.contains("perHour"), "{}", p.calls[0].1);
}

/// A Program that asks again whatever it is told, from one request at its start.
fn retrying(of: &str) -> String {
    let text = limit(&STARTED.replace("method: .post", "method: .get"), of);
    let arms = [
        ("st.said = st.said + \"|done\"", "st.dones"),
        ("st.said = st.said + \"|refused {why}\"", "st.refusals"),
        ("st.said = st.said + \"|failed \" + why", "st.failures"),
    ];
    let text = text.replace(
        "record State { said: String = \"\" }",
        "record State { said: String = \"\", dones: int = 0, refusals: int = 0, failures: int = 0 }",
    );
    arms.into_iter().fold(text, |text, (arm, field)| {
        assert!(text.contains(arm));
        text.replace(arm, &format!("{{ {field} += 1\n          asks.push(request) }}"))
    })
}

/// A count in the state.
fn number(p: &Page, field: &str) -> usize {
    let state = p.run.live().expect("a run").state_json();
    state.get(field).and_then(|v| v.as_f64()).expect("a number") as usize
}

/// The slices a run asks for, to the most a test waits; and the codes of the run's Diagnostics rows they sent.
fn slices(p: &mut Page) -> Vec<String> {
    let mut codes = Vec::new();
    for _ in 0..500 {
        if !p.run.has_more() {
            return codes;
        }
        let f = p.run.continue_frame();
        for r in &f.requests {
            if let Request::Slots { bytes } = r {
                let slots = RunSlots::decode(bytes).expect("slots");
                codes.extend(slots.run.into_iter().map(|d| d.code));
            }
        }
        p.carry(&f);
    }
    panic!(
        "the run never settles: {} entries",
        p.run.live().expect("a run").log_len()
    );
}

/// Opens `text` in a page whose run worker is `make`'s, without the draining that would never return.
fn started_in(make: fn(&[Capability]) -> SessionRun, text: &str) -> (Page, Vec<String>) {
    let mut p = Page::new();
    p.make = make;
    p.run = make(&[]);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.run.take(&j, None);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.loaded(Some("{}"));
    let codes = slices(&mut p);
    (p, codes)
}

#[test]
fn a_program_that_asks_again_on_limited_settles_and_says_so_once() {
    let (mut p, mut codes) = started_in(noon_worker, &retrying(".(perHour: 1)"));
    let tag = p.performed[0].0;
    let f = p.run.effect_answered(tag, done());
    p.carry(&f);
    codes.extend(slices(&mut p));
    assert_eq!(number(&p, "refusals"), MOST_OWN_ANSWERS);
    assert_eq!(codes.iter().filter(|c| *c == "WB011").count(), 1, "{codes:?}");
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn any_answer_the_run_makes_itself_is_held_to_the_same_run_of_them() {
    let bad = retrying("").replace("path: \"/pay\"", "path: \"//elsewhere\"");
    let (p, codes) = started_in(noon_worker, &bad);
    assert_eq!(number(&p, "failures"), MOST_OWN_ANSWERS);
    assert!(codes.iter().any(|c| c == "WB011"), "{codes:?}");

    // a page with nobody to perform: `.notOffered`
    let (p, _) = started_in(|d| SessionRun::new().with_host(Place::Page, d.to_vec()), &retrying(""));
    let mut p = p;
    p.approve();
    slices(&mut p);
    assert_eq!(number(&p, "refusals"), MOST_OWN_ANSWERS);
}

#[test]
fn what_waits_is_given_after_something_from_outside_and_none_is_lost_or_doubled() {
    let text = retrying(".(perHour: 1)");
    let (mut p, _) = started_in(noon_worker, &text);
    let tag = p.performed[0].0;
    let f = p.run.effect_answered(tag, done());
    p.carry(&f);
    slices(&mut p);
    let log = |p: &Page| p.run.live().expect("a run").log_len();
    for round in 2..=3 {
        let before = log(&p);
        let edited = format!("{text}// round {round}\n");
        let j = settled(&mut p.core, Some(&edited), f64::from(round) * 10_000.0);
        assert_eq!(p.run.take(&j, None).taken, Taken::InPlace);
        let f = p.run.show_frame(0);
        p.carry(&f);
        slices(&mut p);
        // the edit's entry, and one run of answers, the one that waited first
        assert_eq!(log(&p), before + 1 + MOST_OWN_ANSWERS, "round {round}");
    }
}

#[test]
fn a_ticking_program_goes_on_at_its_tick() {
    let ask = "st.n = st.n + 1
    if st.n < 200 { asks.push(api.get(\"/rate\", \"{st.n}\")) }";
    let mut p = open(&limited(".(perHour: 1)", ask));
    p.frames(150.0);
    assert!(refused(&p) > MOST_OWN_ANSWERS, "{}", refused(&p));
}

#[test]
fn a_recoverys_interrupted_answers_are_not_held() {
    let burst = "if st.n == 0 {
      st.n = 1
      for i in 0 ..< 70 { asks.push(api.get(\"/r\", \"{i}\")) }
    }";
    let text = app(burst)
        .replace(
            "asks: inout [Fetch max 4], got: [Fetched max 4]",
            "asks: inout [Fetch max 70], got: [Fetched max 70]",
        )
        .replace(".tick(seconds: 1.0)", ".demand")
        .replace(
            "fn step(st: inout State, p: App, ",
            "fn step(st: inout State, p: App, s: [Started max 1], ",
        );
    let (mut p, _) = started_in(noon_worker, &text);
    p.lose(&text);
    p.loaded(Some("{}"));
    p.drain();
    assert_eq!(count(&p.said(), "interrupted"), 70, "{}", p.said());
}

#[test]
fn a_lost_log_and_a_lowered_limit_give_one_outcome_each() {
    let of = |l: &str| limited(l, "if st.n == 0 { st.n = 1\n asks.push(api.get(\"/r\", \"a\")) }");
    let mut p = Page::new();
    p.make = noon_worker;
    p.run = noon_worker(&[]);
    p.log_arrives = false;
    p.open(&of(".(perHour: 5)"));
    p.frames(2.5);
    assert_eq!(p.performed.len(), 1);
    p.lose(&of(".(perHour: 4)"));
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(count(&p.said(), "interrupted"), 1, "{}", p.said());
}

#[test]
fn the_count_goes_with_the_text_after_the_page_gave_up() {
    let text = limited(".(perHour: 1)", GETS);
    let mut p = opened(&text);
    p.frames(1.5);
    assert_eq!(p.performed.len(), 1);
    p.core.run_gave_up();
    p.trap();
    p.edit(&text.replace("/// Board", "/// Panel"), 2000.0);
    p.approve();
    p.loaded(Some("{}"));
    p.frames(3.0);
    assert_eq!(p.performed.len(), 1, "{}", p.said());
}

#[test]
fn the_card_names_every_limit_the_run_holds_of_a_destination() {
    let two = |second: &str| {
        limited(".(perHour: 2)", GETS).replace(
            "record State {",
            &format!("let wide: Endpoint = Endpoint(origin: \"https://a.example\", limit: .(perHour: {second}))\n\nrecord State {{"),
        )
    };
    let mut p = open(&two("9"));
    p.frames(1.5);
    assert_eq!(p.edit(&two("50"), 2000.0), Taken::Kept);
    let markup = p.run.pane_markup();
    assert!(markup.contains("at most 2 an hour or at most 9 an hour"), "{markup}");
}
