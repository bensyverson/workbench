//! The wall clock in the page's cores (bench/HOST.md `[host.date]`, `[host.headless]`): the page tells the run worker the
//! browser's clock and zone; headless defaults to 2026-01-01T12:00:00Z advancing with T, and `now at=` and `--now` move it.

use wb_abi::RunJob;
use wb_abi::schema::job_kind;
use wb_core::headless::{Page, Status};
use wb_core::session_run::{SessionRun, Taken};
use wb_core::texts::Open;
use wb_host::{Place, Settings};

const DAY: &str = "bench 1
use host { WallTime, localDay, localMs }
use view { Node, View, el, text }

record State { day: i64 = 0, ms: i64 = 0, steps: int = 0 }
pub builder Day { x: int = 0 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day, w: WallTime) {
    st.day = localDay(w)
    st.ms = localMs(w)
    st.steps += 1
  }
}
pub let day = Day()

pub ui Day {
  /// Day
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"day {st.day}\")]) }
}
";

fn job() -> RunJob {
    RunJob {
        job: 1,
        name: "day.bench".into(),
        text: DAY.into(),
        step: 1,
        base_step: 0,
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

/// A field of the run's state, as the JSON the run holds it (a 64-bit integer is a string of digits).
fn field(s: &SessionRun, name: &str) -> String {
    let state = s.live().expect("a run").state_json();
    match state.get(name) {
        Some(wb_base::Value::String(d)) => d.clone(),
        Some(other) => wb_base::canonical(other),
        None => panic!("no `{name}` in {state:?}"),
    }
}

// 2026-01-01T12:00:00Z
const NOON: i64 = 1_767_268_800_000;

// ---- the page: the browser's clock and zone ----

/// The page plays display frames (a frame moves T by at most 1/15 s) from `from_ms` to `to_ms` of its clock; before each it
/// reads the browser's clock, which stands at `epoch_at_zero + wall`, as `web/host.js` does.
fn play(s: &mut SessionRun, epoch_at_zero: i64, offset: i32, from_ms: u32, to_ms: u32) {
    let mut wall = from_ms;
    loop {
        s.set_wall_browser(epoch_at_zero as f64 + f64::from(wall), offset);
        s.display_frame(f64::from(wall));
        if wall >= to_ms {
            return;
        }
        wall = (wall + 20).min(to_ms);
    }
}

fn instant(text: &str) -> i64 {
    wb_host::parse_instant(text).expect("an instant").epoch_ms
}

#[test]
fn the_page_tells_the_run_the_browsers_clock_and_the_log_holds_one_entry_and_the_drift() {
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    // late on 2026-03-01 in New York: UTC is already the 2nd, the person's day is the 1st
    let utc = instant("2026-03-02T03:00:00Z");
    s.set_wall_browser(utc as f64, -300);
    assert_eq!(s.take(&job(), None).taken, Taken::Opened);
    play(&mut s, utc, -300, 0, 600);
    assert_eq!(field(&s, "day"), "20513", "2026-03-01, the person's day, not UTC's 2nd");
    assert_eq!(
        field(&s, "ms"),
        (utc - 300 * 60_000 + 500).to_string(),
        "the last step is at T = 0.5 s: the clock advanced with T"
    );
    // the laptop slept for a day: the browser's clock jumps, and the run logs the drift once
    play(&mut s, utc + 86_400_000, -300, 620, 1800);
    assert_eq!(field(&s, "day"), "20514");
    let record = s.live().unwrap().record();
    let walls = record
        .log
        .inputs
        .iter()
        .filter(|i| i.name == wb_run::WALL_INPUT)
        .count();
    assert_eq!(
        walls, 2,
        "once at the start, once for the drift: {:?}",
        record.log.inputs
    );
}

#[test]
fn the_pages_zone_changes_the_local_day() {
    // 2026-03-02T03:00:00Z is the 1st in New York and the 2nd in London and Tokyo
    let utc = instant("2026-03-02T03:00:00Z");
    for (offset, day) in [(-300, "20513"), (0, "20514"), (540, "20514")] {
        let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
        s.set_wall_browser(utc as f64, offset);
        s.take(&job(), None);
        play(&mut s, utc, offset, 0, 300);
        assert_eq!(field(&s, "day"), day, "offset {offset}");
    }
}

#[test]
fn a_session_told_no_clock_runs_on_the_fixed_date() {
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    s.take(&job(), None);
    s.display_frame(0.0);
    for w in (20..=300).step_by(20) {
        s.display_frame(f64::from(w));
    }
    assert_eq!(field(&s, "day"), "20454");
    assert_eq!(field(&s, "ms"), (NOON + 250).to_string());
}

// ---- headless: the default, `now at=` and `--now` ----

fn open(text: &str) -> Open {
    Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), text.into())),
        packages: Vec::new(),
    }
}

fn ok(b: &wb_core::headless::Batch) {
    for block in &b.blocks {
        assert!(!matches!(block.status, Status::Error { .. }), "{block:?}");
    }
}

#[test]
fn headless_defaults_to_the_first_of_2026_at_noon_utc_advancing_with_t() {
    let mut p = Page::open(open(DAY));
    let b = p.run_script(
        "wait for=0.5\nexpect state=day value=20454\nexpect state=ms value=1767268800500\nwait for=1\nexpect state=ms value=1767268801500\n",
    );
    ok(&b);
    assert_eq!(NOON + 500, 1_767_268_800_500);
}

#[test]
fn now_moves_the_clock_to_an_instant_in_its_zone_and_it_advances_from_there() {
    let mut p = Page::open(open(DAY));
    let b = p.run_script(
        "wait for=0.5\n\
         now at=2026-03-01T23:59:50-05:00\n\
         wait for=0.5\n\
         expect state=day value=20513\n\
         wait for=2\n\
         expect state=day value=20513\n\
         now at=2026-03-02T00:00:01-05:00\n\
         wait for=0.5\n\
         expect state=day value=20514\n",
    );
    ok(&b);
}

#[test]
fn now_prints_the_clock_it_set_and_refuses_a_text_that_is_no_instant() {
    let mut p = Page::open(open(DAY));
    let b = p.run_script("now at=2026-03-01T23:59:59-05:00\n");
    ok(&b);
    let b = p.run_script("now at=tomorrow\n");
    assert!(b.failed(), "{b:?}");
    let text = wb_core::headless::batch_text(&b);
    assert!(text.contains("yyyy-mm-ddThh:mm:ss"), "{text}");
}

#[test]
fn the_start_of_a_headless_run_is_the_now_setting() {
    let mut settings = Settings::default();
    settings.set_now("2026-03-01T23:59:59-05:00").unwrap();
    let mut p = Page::open_with(open(DAY), &settings);
    let b = p.run_script("wait for=0.25\nexpect state=day value=20513\nwait for=1.5\nexpect state=day value=20514\n");
    ok(&b);
}

#[test]
fn a_denied_clock_stays_on_the_fixed_date_whatever_now_says() {
    let mut settings = Settings::default();
    settings.deny("host.date").unwrap();
    let mut p = Page::open_with(open(DAY), &settings);
    let b = p.run_script("now at=2030-06-15T00:00:00Z\nwait for=0.5\nexpect state=day value=20454\n");
    ok(&b);
}

#[test]
fn a_record_taken_headless_replays_with_the_same_wall_time_at_every_step() {
    let mut p = Page::open(open(DAY));
    ok(&p.run_script(
        "wait for=1\nnow at=2026-03-01T23:59:59-05:00\nwait for=1\nnow at=2027-01-01T00:00:00Z\nwait for=1\n",
    ));
    let live = p.run().live().expect("a run");
    let record = live.record();
    let walls = record
        .log
        .inputs
        .iter()
        .filter(|i| i.name == wb_run::WALL_INPUT)
        .count();
    assert_eq!(walls, 3, "the start and each `now`: {:?}", record.log.inputs);
}

// ---- review probes (revclk87) ----

fn wall_count(s: &SessionRun) -> usize {
    s.live()
        .unwrap()
        .record()
        .log
        .inputs
        .iter()
        .filter(|i| i.name == wb_run::WALL_INPUT)
        .count()
}

#[test]
fn a_paused_run_does_not_log_the_clock_every_second_of_the_pause() {
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    let utc = instant("2026-03-02T03:00:00Z");
    s.set_wall_browser(utc as f64, 0);
    s.take(&job(), None);
    play(&mut s, utc, 0, 0, 600);
    s.pause();
    let before = wall_count(&s);
    // ten minutes of frames while paused (T does not move; the browser's clock does)
    play(&mut s, utc, 0, 620, 600_000);
    let after = wall_count(&s);
    assert!(
        after - before <= 2,
        "{before} entries before the pause, {after} after ten minutes of it"
    );
}

#[test]
fn a_run_slower_than_the_clock_does_not_log_a_drift_every_few_seconds() {
    // the page manages 5 frames a second; a frame moves T by at most 1/15 s, so T runs at a third of real time
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    let utc = instant("2026-03-02T03:00:00Z");
    s.set_wall_browser(utc as f64, 0);
    s.take(&job(), None);
    let mut wall = 0u32;
    while wall <= 600_000 {
        s.set_wall_browser(utc as f64 + f64::from(wall), 0);
        s.display_frame(f64::from(wall));
        wall += 200;
    }
    let n = wall_count(&s);
    assert!(n <= 5, "{n} clock entries in ten minutes at 5 frames a second");
}

/// A page that manages 5 frames a second from `from` to `to` ms of its clock, which reads `utc + ahead` plus the wall.
fn crawl(s: &mut SessionRun, utc: i64, ahead: i64, from: u32, to: u32) {
    let mut wall = from;
    while wall <= to {
        s.set_wall_browser((utc + ahead) as f64 + f64::from(wall), 0);
        s.display_frame(f64::from(wall));
        wall += 200;
    }
}

#[test]
fn a_clock_a_person_moves_on_a_slow_run_is_still_logged_once() {
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    let utc = instant("2026-03-02T03:00:00Z");
    s.set_wall_browser(utc as f64, 0);
    s.take(&job(), None);
    crawl(&mut s, utc, 0, 0, 60_000);
    let before = wall_count(&s);
    // an hour forward, then an hour back from where it was
    crawl(&mut s, utc, 3_600_000, 60_200, 70_000);
    assert_eq!(wall_count(&s), before + 1);
    crawl(&mut s, utc, 0, 70_200, 80_000);
    assert_eq!(wall_count(&s), before + 2);
}

#[test]
fn a_slow_run_that_slept_or_was_paused_logs_the_clock_again() {
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    let utc = instant("2026-03-02T03:00:00Z");
    s.set_wall_browser(utc as f64, 0);
    s.take(&job(), None);
    crawl(&mut s, utc, 0, 0, 60_000);
    let before = wall_count(&s);
    // the machine sleeps ten minutes: one long gap, then frames again
    crawl(&mut s, utc, 0, 660_000, 670_000);
    assert_eq!(wall_count(&s), before + 1);
    s.pause();
    crawl(&mut s, utc, 0, 670_200, 700_000);
    s.resume();
    crawl(&mut s, utc, 0, 700_200, 710_000);
    assert_eq!(wall_count(&s), before + 2);
    // and the step after reads the clock as it is, not as far behind as the slow run was
    let ms: i64 = field(&s, "ms").parse().unwrap();
    assert!((utc + 710_000 - ms) < 10_000, "{ms} against {}", utc + 710_000);
}

// ---- only a playing clocked run's frames measure its slowness ----

/// A run on `clock` whose step takes files and keeps the time it read.
fn given_on(clock: &str) -> SessionRun {
    let text = format!(
        "bench 1
use host {{ File, WallTime, localMs }}
use view {{ Node, View, el, text }}

record State {{ ms: i64 = 0 }}
pub builder Day {{ x: int = 0 }}
pub language Day {{
  fn clock(p: Day) -> Clock {{ return {clock} }}
  fn init(p: Day) -> State {{ return State() }}
  fn step(st: inout State, p: Day, files: [File max 4], w: WallTime) {{ st.ms = localMs(w) }}
}}
pub let day = Day()

pub ui Day {{
  control files = .file()
  /// Day
  fn count(st: State, p: Day, v: View) -> Node {{ return el(.div, .(), [text(\"{{st.ms}}\")]) }}
}}
"
    );
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    s.set_wall_browser(NOON as f64, 0);
    assert_eq!(s.take(&RunJob { text, ..job() }, None).taken, Taken::Opened);
    s.display_frame(0.0);
    s
}

/// A file given every 800 ms of the clock for ten minutes; the answer is how far the last step's time is from the clock.
fn off_after_giving(s: &mut SessionRun) -> i64 {
    let mut wall = 0;
    while wall < 600_000 {
        wall += 800;
        s.set_wall_browser((NOON + wall) as f64, 0);
        let file = wb_core::files::GivenFile {
            name: "a".into(),
            media: String::new(),
            bytes: vec![1],
        };
        assert_eq!(s.give_files(0, "files", vec![file]).1, None);
    }
    (NOON + wall - field(s, "ms").parse::<i64>().unwrap()).abs()
}

#[test]
fn a_demand_run_a_person_keeps_busy_reads_the_clock_not_a_frozen_one() {
    let off = off_after_giving(&mut given_on(".demand"));
    assert!(
        off <= 2000,
        "{off} ms from the clock after ten minutes of an input every 800 ms"
    );
}

#[test]
fn inputs_to_a_paused_run_do_not_take_the_pause_for_slowness() {
    let mut s = given_on(".tick(seconds: 0.25)");
    s.pause();
    let off = off_after_giving(&mut s);
    assert!(
        off <= 2000,
        "{off} ms from the clock after ten paused minutes of inputs"
    );
}
