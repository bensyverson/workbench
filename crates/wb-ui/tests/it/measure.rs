//! The page's text widths: one batched ask a frame, cached by face and text, the bound until they arrive.

use wb_abi::{Ask, MeasureAnswer, MeasureJob, Request};
use wb_panel::{Measure, Monospace};
use wb_ui::measure::{CACHE_LIMIT, Measurer, PANEL_FACE};

fn job_of(r: Request) -> MeasureJob {
    match r {
        Request::Measure { bytes, .. } => MeasureJob::decode(&bytes).expect("a job"),
        other => panic!("{other:?}"),
    }
}

fn answer(m: &mut Measurer, job: &MeasureJob, width: f32) -> bool {
    let a = MeasureAnswer {
        job: job.job,
        widths: vec![width; job.asks.len()],
    };
    m.answer(&a.encode()).expect("reads")
}

#[test]
fn a_string_with_no_width_is_the_bound_and_is_missed_once() {
    let m = Measurer::new();
    let p = m.probe(PANEL_FACE);
    assert_eq!(p.width("hello"), Monospace.width("hello"));
    p.width("hello");
    p.width("");
    p.width("world");
    assert_eq!(p.missed(), vec!["hello".to_owned(), "world".to_owned()]);
}

#[test]
fn one_request_carries_every_string_wanted_and_a_second_waits_for_the_answer() {
    let mut m = Measurer::new();
    assert!(m.request().is_none(), "nothing is wanted");
    m.want(PANEL_FACE, vec!["a".into(), "b".into(), "a".into()]);
    let job = job_of(m.request().expect("an ask"));
    assert_eq!(
        job.asks,
        vec![
            Ask {
                face: PANEL_FACE.into(),
                text: "a".into()
            },
            Ask {
                face: PANEL_FACE.into(),
                text: "b".into()
            }
        ]
    );
    // more wanted while the ask is out waits, and what is out is not wanted again
    m.want(PANEL_FACE, vec!["b".into(), "c".into()]);
    assert!(m.waiting());
    assert!(m.request().is_none());
    assert!(answer(&mut m, &job, 7.0));
    assert!(!m.waiting());
    let next = job_of(m.request().expect("the rest"));
    assert_eq!(
        next.asks,
        vec![Ask {
            face: PANEL_FACE.into(),
            text: "c".into()
        }]
    );
    assert_ne!(next.job, job.job);
}

#[test]
fn widths_are_cached_by_face_and_text() {
    let mut m = Measurer::new();
    m.want("f1", vec!["x".into()]);
    let job = job_of(m.request().expect("ask"));
    assert!(answer(&mut m, &job, 9.5));
    assert_eq!(m.cached("f1", "x"), Some(9.5));
    assert_eq!(m.cached("f2", "x"), None, "another face is another width");
    let p = m.probe("f1");
    assert_eq!(p.width("x"), 9.5);
    assert!(p.missed().is_empty());
    // a string with a width is not asked for again, the same string in another face is
    m.want("f1", vec!["x".into()]);
    m.want("f2", vec!["x".into()]);
    let again = job_of(m.request().expect("ask"));
    assert_eq!(again.asks.len(), 1);
    assert_eq!(again.asks[0].face, "f2");
}

#[test]
fn a_stale_or_wrong_answer_changes_nothing() {
    let mut m = Measurer::new();
    m.want(PANEL_FACE, vec!["a".into()]);
    let job = job_of(m.request().expect("ask"));
    let stale = MeasureAnswer {
        job: job.job + 1,
        widths: vec![3.0],
    };
    assert_eq!(m.answer(&stale.encode()), Ok(false));
    assert!(m.waiting(), "the ask is still out");
    let short = MeasureAnswer {
        job: job.job,
        widths: vec![],
    };
    assert!(m.answer(&short.encode()).is_err());
    assert!(m.waiting());
    assert!(m.answer(b"junk").is_err());
    assert_eq!(m.cached(PANEL_FACE, "a"), None);
    // an answer when none is asked for is dropped
    assert!(answer(&mut m, &job, 1.0));
    assert_eq!(m.answer(&stale.encode()), Ok(false));
}

#[test]
fn a_width_that_is_not_a_number_or_is_negative_is_zero() {
    let mut m = Measurer::new();
    m.want(PANEL_FACE, vec!["a".into(), "b".into(), "c".into()]);
    let job = job_of(m.request().expect("ask"));
    let a = MeasureAnswer {
        job: job.job,
        widths: vec![f32::NAN, -4.0, f32::INFINITY],
    };
    assert_eq!(m.answer(&a.encode()), Ok(true));
    for t in ["a", "b", "c"] {
        assert_eq!(m.cached(PANEL_FACE, t), Some(0.0), "{t}");
    }
}

#[test]
fn the_cache_starts_again_past_its_limit() {
    let mut m = Measurer::new();
    let many: Vec<String> = (0..CACHE_LIMIT).map(|i| format!("s{i}")).collect();
    m.want(PANEL_FACE, many);
    let job = job_of(m.request().expect("ask"));
    assert!(answer(&mut m, &job, 1.0));
    m.want(PANEL_FACE, vec!["extra".into()]);
    let job = job_of(m.request().expect("ask"));
    assert!(answer(&mut m, &job, 2.0));
    assert_eq!(m.cached(PANEL_FACE, "s0"), None);
    assert_eq!(m.cached(PANEL_FACE, "extra"), Some(2.0));
}

#[test]
fn the_cli_keeps_the_monospace_bound_and_never_asks() {
    let mut m = Measurer::monospace();
    assert!(!m.is_measured());
    let p = m.probe(PANEL_FACE);
    assert_eq!(p.width("abc"), Monospace.width("abc"));
    assert!(p.missed().is_empty());
    m.want(PANEL_FACE, vec!["abc".into()]);
    assert!(m.request().is_none());
}

#[test]
fn giving_up_on_an_ask_lets_the_next_one_go() {
    let mut m = Measurer::new();
    m.want(PANEL_FACE, vec!["a".into()]);
    m.request().expect("ask");
    m.abandon();
    assert!(!m.waiting());
    m.want(PANEL_FACE, vec!["a".into()]);
    assert!(m.request().is_some());
}
