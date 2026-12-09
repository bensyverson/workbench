//! rev72d: probes of the headless clock, audio meter and shots (commits 79d66eac, d9e13427).

use wb_core::headless::{AudioRow, Batch, Page, Row, Status, batch_text};
use wb_core::texts::Open;

/// A tone at `freq` Hz: a sine, or a square when `square`; it sounds for `loud_samples` samples, then falls silent.
fn tone(freq: f64, square: bool, loud_samples: u32) -> Open {
    let wave = if square {
        "if st.phase < 0.5 { s = 0.5 } else { s = -0.5 }".to_string()
    } else {
        "s = 0.5 * sin(2.0 * pi * st.phase)".to_string()
    };
    let source = format!(
        r#"bench 1
use view {{ Node, View, el, text }}

record State {{ out level: f64, phase: f64, n: f64 }}
pub builder Synth {{ n: f64 in 0...1 = 0.5 }}
pub language Synth {{
  fn clock(p: Synth) -> Clock {{ return .audio(rate: 44100, block: 256) }}
  fn init(p: Synth) -> State {{ return State(level: 0.0, phase: 0.0, n: 0.0) }}
  fn step(st: inout State, p: Synth, audio: inout Stereo) {{
    for i in 0 ..< audio.left.count {{
      st.phase = st.phase + {freq:?} / 44100.0 - floor(st.phase + {freq:?} / 44100.0)
      st.n = st.n + 1.0
      var s = 0.0
      {wave}
      if st.n > {loud_samples}.0 {{ s = 0.0 }}
      audio.left[i] = f32(s)
      audio.right[i] = f32(s)
    }}
  }}
}}
pub let synth = Synth().n(0.5)

pub ui Synth {{
  /// Readout
  /// The level.
  fn readout(st: State, p: Synth, v: View) -> Node {{ return el(.div, .(), [text("level")]) }}
}}
"#
    );
    Open {
        book: Vec::new(),
        program: Some(("synth.bench".into(), source)),
        packages: Vec::new(),
    }
}

fn rows(b: &Batch, block: usize) -> Vec<AudioRow> {
    b.blocks[block]
        .rows
        .iter()
        .filter_map(|r| if let Row::Audio(a) = r { Some(a.clone()) } else { None })
        .collect()
}

fn pitch_of(open: Open, wait: &str) -> f64 {
    let mut page = Page::open(open);
    let b = page.run_script(&format!("wait for={wait}\naudio\n"));
    assert!(!b.failed(), "{}", batch_text(&b));
    let r = rows(&b, 1);
    r[0].pitch
        .clone()
        .unwrap_or_else(|| panic!("no pitch: {}", batch_text(&b)))
        .hz
}

#[test]
fn pitch_of_ordinary_tones() {
    for f in [110.0, 440.0, 1000.0] {
        for wait in ["0.07", "0.5"] {
            let hz = pitch_of(tone(f, false, 4_000_000_000), wait);
            assert!((hz - f).abs() / f < 0.01, "sine {f} over {wait}s read {hz}");
            let hz = pitch_of(tone(f, true, 4_000_000_000), wait);
            assert!((hz - f).abs() / f < 0.01, "square {f} over {wait}s read {hz}");
        }
    }
}

#[test]
fn silence_after_a_sound_read_still_warns() {
    // loud for the first 0.4 seconds, then silent
    let mut page = Page::open(tone(440.0, false, 17_640));
    let b = page.run_script("wait for=0.3\naudio\nwait for=0.3\naudio\nwait for=0.5\n");
    let notes = |i: usize| -> Vec<String> {
        b.blocks[i]
            .rows
            .iter()
            .filter_map(|r| if let Row::Note(n) = r { Some(n.clone()) } else { None })
            .collect()
    };
    let said = notes(4).iter().any(|n| n.contains("only silence"));
    assert!(
        said,
        "a run gone silent after a sound read was never warned: {}",
        batch_text(&b)
    );
}

fn code(b: &Batch, i: usize) -> String {
    match &b.blocks[i].status {
        Status::Error { code, .. } => code.clone(),
        s => format!("{s:?}"),
    }
}

#[test]
fn clock_sums_small_waits_exactly() {
    let mut page = Page::open(tone(440.0, false, 4_000_000_000));
    let mut script = String::new();
    for _ in 0..1000 {
        script.push_str("wait for=0.01\n");
    }
    let b = page.run_script(&script);
    assert!(!b.failed());
    assert!((page.clock() - 10.0).abs() < 0.02, "{}", page.clock());
    assert_eq!(code(&page.run_script("wait for=3601\n"), 0), "WB025");
}

#[test]
fn a_gpu_surface_in_a_shot_is_noted_not_silently_missing() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fields-live");
    let text = std::fs::read_to_string(root.join("fields.bench")).expect("fields");
    let mut page = Page::open(Open {
        book: Vec::new(),
        program: Some(("fields.bench".into(), text)),
        packages: Vec::new(),
    });
    let b = page.run_script("wait for=0.1\nshot file=s\n");
    let text = batch_text(&b);
    assert!(!b.failed(), "{text}");
    assert!(text.contains("GPU"), "no GPU note: {text}");
}

const LENS_LIVE: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

/// The page's panel is a bordered box (`.wb-view-pane .wb-panel { border: 1px }`, border-box): its solver's cell is its
/// content box, 2 px narrower than the pane's padding box.
#[test]
fn the_layouts_cell_is_the_panels_content_box_inside_its_border() {
    let text = LENS_LIVE
        .replace(
            "col(.(gap: 2.0), [\n        field(",
            "row(.(gap: 16.0), [\n        field(",
        )
        .replace(
            "field(\"focal length\", label(if st.efl == 0 { \"none\" } else { \"{st.efl:.2}\" }, .())),",
            "label(\"focal length of the whole system\", .()),",
        )
        .replace(
            "field(\"back focus\", label(\"{st.bfl:.2}\", .())),",
            "label(\"back focus behind the last glass\", .()),",
        );
    let mut page = Page::open(Open {
        book: Vec::new(),
        program: Some(("lens.bench".into(), text)),
        packages: Vec::new(),
    });
    let b = page.run_script("layouts size=390x844\n");
    let t = batch_text(&b);
    assert!(t.contains("at 364x"), "390 - 2 * 12 pane padding - 2 * 1 border: {t}");
}

fn dev() -> Page {
    let text =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_verbs.bench"))
            .expect("the fixture");
    Page::open(Open {
        book: Vec::new(),
        program: Some(("dev.bench".into(), text)),
        packages: Vec::new(),
    })
}

#[test]
fn a_trigger_hold_cannot_move_the_clock_back_or_poison_it() {
    for hold in ["-5", "NaN", "7200"] {
        let mut page = dev();
        let _ = page.run_script("wait for=1\n");
        let before = page.clock();
        let b = page.run_script(&format!("control name=notes index=1 hold={hold}\n"));
        let after = page.clock();
        assert!(
            after.is_finite() && after >= before,
            "hold={hold}: the clock went {before} -> {after}: {}",
            batch_text(&b)
        );
        assert!(
            b.failed(),
            "hold={hold} was accepted without a word: {}",
            batch_text(&b)
        );
    }
}
