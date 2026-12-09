//! The FM synth gallery example in Bench (examples/fm-synth/), played by the page's own core: its patches check, the
//! views draw, the phrase and the keys make sound, the file action writes a WAV, and the sound is the JS version's
//! (examples/gallery/fm-synth/) sample for sample, with one explained exception. Each test names the COMPLETE.md item
//! it holds (examples/gallery/fm-synth/COMPLETE.md).

use std::path::{Path, PathBuf};

use bench_check::{MemorySources, SourceProvider};
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request};
use wb_commands::{Exit, Host, run_cli};
use wb_core::actions::{Gives, Step};
use wb_core::live::{AudioBlock, Live};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fm-synth")
}

/// The entry file and every module of the `fm` package, as a page opens them.
fn sources() -> (String, MemorySources) {
    let entry = std::fs::read_to_string(root().join("fm-synth.bench")).expect("the entry file");
    let dir = root().join("packages/fm");
    let mut files: Vec<(String, String)> = Vec::new();
    for e in std::fs::read_dir(&dir).expect("the package folder") {
        let path = e.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "bench") {
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((name, std::fs::read_to_string(&path).expect("a module")));
        }
    }
    let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    (entry, MemorySources::new().with_package_files("fm", &list))
}

fn ev(kind: u32, value: &str) -> Event {
    Event {
        node: 0,
        target: 0,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

/// A file in the entry's shape, whose Programs are `text` (after the header).
fn open_text(text: &str) -> Result<Live, String> {
    let (_, provider) = sources();
    let live = Live::open_in("fm-synth.bench", text, provider)?;
    let mut live = live.ok_or("the file holds no Program with views")?;
    live.show(0);
    live.event(&ev(event::GESTURE, ""));
    Ok(live)
}

/// The entry file cut to one Program: its header lines and the `pub let` block named `name`.
fn only(name: &str) -> String {
    let (entry, _) = sources();
    let mut head = String::new();
    let mut block = String::new();
    let mut in_block = false;
    for line in entry.lines() {
        if let Some(rest) = line.strip_prefix("pub let ") {
            in_block = rest.split_whitespace().next() == Some(name);
        } else if line.is_empty() && in_block {
            in_block = false;
        }
        if in_block {
            block.push_str(line);
            block.push('\n');
        } else if line.starts_with("bench ") || line.starts_with("use ") {
            head.push_str(line);
            head.push('\n');
        }
    }
    format!("{head}\n{block}")
}

fn open_preset(name: &str) -> Live {
    open_text(&only(name)).unwrap_or_else(|e| panic!("{name} opens: {e}"))
}

/// A Program of one patch the test writes: `body` is the chain after `.settings(...)`'s line.
fn patch(settings: &str, body: &str) -> String {
    format!("bench 1\nuse fm {{ Fm }}\n\npub let probe = Fm()\n  .settings({settings})\n{body}\n")
}

/// The WAV the `wav` action gives for the Program `live` holds: its name and bytes.
fn export(live: &mut Live) -> (String, Vec<u8>) {
    let (mut step, mut work) = live.action_slice("wav", None).expect("a first slice");
    while let Step::More(p) = step {
        assert!((0.0..1.0).contains(&p), "progress stays inside 0 to 1: {p}");
        (step, work) = live.action_slice("wav", work).expect("a slice");
    }
    let Step::Finished(Gives::Bytes { name, kind, bytes }) = step else {
        panic!("a file of bytes: {step:?}")
    };
    assert_eq!(kind, "audio/wav");
    (name, bytes)
}

/// The signed 16-bit samples of a mono WAV, after its checks: RIFF, PCM, mono, 16 bits, a data chunk of the right size.
fn samples16(wav: &[u8]) -> (u32, Vec<i32>) {
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    let u16_at = |i: usize| u32::from(u16::from_le_bytes([wav[i], wav[i + 1]]));
    let u32_at = |i: usize| u32::from_le_bytes([wav[i], wav[i + 1], wav[i + 2], wav[i + 3]]);
    assert_eq!((u16_at(20), u16_at(22), u16_at(34)), (1, 1, 16), "PCM, mono, 16 bits");
    assert_eq!(&wav[36..40], b"data");
    let data = u32_at(40) as usize;
    assert_eq!(u32_at(4) as usize, 36 + data, "the RIFF size");
    assert_eq!(wav.len(), 44 + data, "the data chunk holds every sample");
    let rate = u32_at(24);
    assert_eq!(u32_at(28), rate * 2, "bytes per second");
    let ints = wav[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i32::from(i16::from_le_bytes(*c)))
        .collect();
    (rate, ints)
}

/// An export of a patch the test wrote, as floats in -1 to 1.
fn rendered(text: &str) -> Vec<f64> {
    let mut live = open_text(text).unwrap_or_else(|e| panic!("opens: {e}"));
    let (_, wav) = export(&mut live);
    samples16(&wav).1.iter().map(|v| f64::from(*v) / 32767.0).collect()
}

/// FNV-1a over each sample's four little-endian bytes: the retired JS fm-synth-bench script's hash.
fn fnv(ints: &[i32]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for v in ints {
        for b in v.to_le_bytes() {
            h ^= u32::from(b);
            h = h.wrapping_mul(0x0100_0193);
        }
    }
    h
}

fn golden() -> wb_base::json::Value {
    let text = std::fs::read_to_string(root().join("golden.json")).expect("the golden file");
    wb_base::json::parse(&text).expect("JSON")
}

/// How a preset's export compares with the JS renderer's golden.
struct Compared {
    /// The export's length in samples.
    frames: usize,
    /// Every sample of the stream is the JS renderer's (the hash is equal).
    identical: bool,
    /// The strided samples that differ at all, and the largest difference in steps of the bit depth.
    differing: usize,
    worst: i32,
    /// How many of the golden's first 64 samples are the same before one is not.
    head: usize,
    /// The export's rms over the JS render's.
    rms_ratio: f64,
}

/// A preset's export against the golden: the file's name, rate and length are the JS render's; the rest is returned.
fn compare(name: &str) -> Compared {
    let g = golden();
    let g = g.get(name).unwrap_or_else(|| panic!("a golden for {name}"));
    let num = |k: &str| {
        g.get(k)
            .and_then(wb_base::json::Value::as_f64)
            .unwrap_or_else(|| panic!("{k}"))
    };
    let list = |k: &str| -> Vec<i32> {
        g.get(k)
            .and_then(wb_base::json::Value::as_array)
            .unwrap_or_else(|| panic!("{k}"))
            .iter()
            .map(|v| v.as_f64().expect("a number") as i32)
            .collect()
    };
    let mut live = open_preset(name);
    let (file, wav) = export(&mut live);
    assert_eq!(file, format!("{name}.wav"));
    let (rate, ints) = samples16(&wav);
    assert_eq!(f64::from(rate), num("rate"));
    assert_eq!(
        ints.len() as f64,
        num("frames"),
        "{name}: the same length as the JS render"
    );
    let stride = num("stride") as usize;
    let (mut differing, mut worst) = (0, 0);
    for (k, w) in list("ints").iter().enumerate() {
        let d = (ints[k * stride] - w).abs();
        differing += usize::from(d > 0);
        worst = worst.max(d);
    }
    let head = list("head").iter().zip(&ints).take_while(|(a, b)| a == b).count();
    let rms = (ints.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / ints.len() as f64).sqrt() / num("scale");
    Compared {
        frames: ints.len(),
        identical: f64::from(fnv(&ints)) == num("fnv"),
        differing,
        worst,
        head,
        rms_ratio: rms / num("rms"),
    }
}

fn loud(blocks: &[AudioBlock]) -> bool {
    blocks.iter().any(|b| b.channels[0].iter().any(|x| *x != 0.0))
}

fn peak(blocks: &[AudioBlock]) -> f32 {
    blocks
        .iter()
        .flat_map(|b| b.channels[0].iter())
        .fold(0.0, |a, x| a.max(x.abs()))
}

/// Every text a set of patches puts on the page.
fn texts(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn midi(live: &mut Live, status: u8, note: u8, velocity: u8) {
    live.event(&ev(
        event::MIDI,
        &format!(r#"{{"t":0,"bytes":[{status},{note},{velocity}]}}"#),
    ));
}

const PRESETS: [&str; 13] = [
    "epiano", "bass", "bell", "brass", "chain", "clav", "gong", "hat", "lead", "marimba", "organ", "pad", "sine",
];

// ---- the page: the Program opens, its views and Controls --------------------------------------------------------

fn the_presets_check_and_open_with_no_finding(names: &[&str]) {
    // COMPLETE 19 (presets), 20 (the text is the patch)
    for name in names {
        let live = open_preset(name);
        assert!(live.findings().is_empty(), "{name}: {:?}", live.findings());
    }
}

/// The fast suite's sample of the sweep below: a plain patch, one with self-feedback and the one that clips.
#[test]
fn a_sample_of_the_entry_files_patches_checks_and_opens_with_no_finding() {
    the_presets_check_and_open_with_no_finding(&["epiano", "hat", "organ"]);
}

#[test]
#[ignore = "prerelease"]
fn every_patch_of_the_entry_file_checks_and_opens_with_no_finding() {
    the_presets_check_and_open_with_no_finding(&PRESETS);
}

#[test]
fn each_views_tab_title_is_its_doc_title_and_the_generated_form_is_controls() {
    let live = open_preset("epiano");
    assert_eq!(
        live.view_titles(),
        [
            "Patch",
            "Sound",
            "Algorithm",
            "Envelopes",
            "Phrase",
            "Piano",
            "Controls"
        ]
    );
}

#[test]
fn the_page_offers_the_patch_panel_the_sound_the_algorithm_the_envelopes_and_the_phrase() {
    // COMPLETE 14 to 18
    let live = open_preset("epiano");
    let names: Vec<&str> = live.views().iter().map(|v| v.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "patch",
            "sound",
            "algorithm",
            "envelopes",
            "phrase",
            "piano",
            "controls"
        ]
    );
}

#[test]
fn the_page_gives_the_patch_panel_a_share_of_its_own_beside_the_editor() {
    // `[ui.page]`: a Program run alone laid its views in equal columns, and the Patch panel was 108 px wide at 1400 px
    use wb_abi::PageCell;
    let live = open_preset("epiano");
    let PageCell::Row(top) = live.page().expect("the package lays its page out") else {
        panic!("a row of the editor beside the views")
    };
    let total: u32 = top.iter().map(|(share, _)| share).sum();
    let share_of = |name: &str| {
        top.iter()
            .find(|(_, c)| matches!(c, PageCell::Pane(n) if n == name))
            .map_or(0, |(s, _)| *s)
    };
    assert!(
        f64::from(share_of("patch")) / f64::from(total) * 1400.0 >= 450.0,
        "the Patch panel's share of 1400 px: {top:?}"
    );
    assert!(share_of(".editor") > 0, "the editor is placed in the tree: {top:?}");
}

#[test]
fn the_keys_the_page_routes_are_two_piano_rows_and_the_transport() {
    // COMPLETE 11
    let live = open_preset("epiano");
    let mut codes: Vec<String> = live.key_table().entries.iter().map(|e| e.code.clone()).collect();
    codes.sort();
    codes.dedup();
    for code in [
        "KeyZ",
        "KeyM",
        "KeyQ",
        "KeyI",
        "Digit2",
        "Digit7",
        "Space",
        "Backspace",
        "KeyK",
    ] {
        assert!(codes.iter().any(|c| c == code), "{code} is a key: {codes:?}");
    }
    assert_eq!(codes.len(), 25 + 3, "25 piano keys and three transport keys");
    assert!(live.devices().is_some(), "MIDI notes are asked for");
}

// ---- sound: keys, MIDI, the phrase ----------------------------------------------------------------------------

#[test]
fn a_key_is_heard_in_the_next_block_and_dies_away_after_it_comes_up() {
    // COMPLETE 11 (a computer key plays the voice) and 7 (the release)
    let mut live = open_preset("epiano");
    assert!(!loud(&live.pull_audio(4)), "silent before a key");
    live.event(&ev(event::KEY_DOWN, "KeyQ"));
    let held = live.pull_audio(8);
    assert!(loud(&held[..1]), "heard in the very next block");
    live.event(&ev(event::KEY_UP, "KeyQ"));
    // The tail is pulled only to reach the point past the release the assertion checks: 150 blocks of 256 samples at
    // 44.1 kHz are 0.87 s, about two and a half of epiano's 0.35 s release. 400 blocks rendered a debug build's audio
    // only to sit in silence at the end.
    let tail = live.pull_audio(150);
    assert!(loud(&tail[..2]), "it rings on through its release");
    assert!(
        !loud(&tail[149..]),
        "and is silent after it: epiano's release is 0.35 s"
    );
    assert!(
        tail.iter()
            .all(|b| b.channels[0].iter().all(|x| x.is_finite() && x.abs() <= 1.0))
    );
}

/// The piano's keys: the ids of its hold elements as the page is first shown, in the order the view draws them (the white keys from the
/// lowest, then the black ones).
fn piano_keys() -> (Live, Vec<u32>) {
    let (_, provider) = sources();
    let mut live = Live::open_in("fm-synth.bench", &only("epiano"), provider)
        .expect("opens")
        .expect("has views");
    let shown = live.show(0);
    let keys: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == HOLD_ATTR => Some(*id),
            _ => None,
        })
        .take(25)
        .collect();
    assert_eq!(keys.len(), 25, "the piano has 25 keys");
    live.event(&ev(event::GESTURE, ""));
    (live, keys)
}

const HOLD_ATTR: &str = wb_abi::schema::hold_mark::ATTR;
const HELD_ATTR: &str = wb_abi::schema::hold_mark::HELD;

fn pointer(kind: u32, node: u32, pointer: u32) -> Event {
    Event {
        node,
        target: node,
        kind,
        pointer,
        under: vec![node],
        ..ev(kind, "")
    }
}

/// Whether the patches draw the element `id` held (`true`) or let go (`false`).
fn marks(patches: &[Patch], id: u32, held: bool) -> bool {
    patches.iter().any(|p| match p {
        Patch::Attr { id: i, name, .. } => held && *i == id && name == HELD_ATTR,
        Patch::RemoveAttr { id: i, name } => !held && *i == id && name == HELD_ATTR,
        _ => false,
    })
}

#[test]
fn a_piano_key_pressed_with_the_pointer_sounds_until_it_is_let_go_and_is_drawn_pressed_meanwhile() {
    // the Piano view: `on: hold(keys, <note>)` on each of the Control's 25 triggers
    let (mut live, keys) = piano_keys();
    assert!(!loud(&live.pull_audio(4)), "silent before a key");
    let down = live.event(&pointer(event::POINTER_DOWN, keys[0], 1));
    assert!(marks(&down.patches, keys[0], true), "the key is drawn held at once");
    assert!(loud(&live.pull_audio(8)[..1]), "heard in the very next block");
    let up = live.event(&pointer(event::POINTER_UP, keys[0], 1));
    assert!(marks(&up.patches, keys[0], false), "and drawn released");
    // The tail is pulled only to reach the point past the release: 150 blocks of 256 samples at 44.1 kHz are 0.87 s,
    // about two and a half of epiano's 0.35 s release (see `a_key_is_heard_in_the_next_block...`). It was 400.
    let tail = live.pull_audio(150);
    assert!(loud(&tail[..2]), "it rings on through its release");
    assert!(!loud(&tail[149..]), "and is silent after it");
}

#[test]
fn a_computer_key_draws_the_piano_key_pressed_though_the_piano_was_not_the_view_used_last() {
    let (mut live, keys) = piano_keys();
    let down = live.event(&ev(event::KEY_DOWN, "KeyZ"));
    assert!(marks(&down.patches, keys[0], true), "Z is the lowest key");
    let up = live.event(&ev(event::KEY_UP, "KeyZ"));
    assert!(marks(&up.patches, keys[0], false));
}

#[test]
fn a_midi_note_draws_its_piano_key_pressed() {
    let (mut live, keys) = piano_keys();
    let mut send = |status: u8, velocity: u8| {
        live.event(&ev(
            event::MIDI,
            &format!(r#"{{"t":0,"bytes":[{status},48,{velocity}]}}"#),
        ))
        .patches
    };
    assert!(marks(&send(144, 90), keys[0], true));
    assert!(marks(&send(128, 0), keys[0], false));
}

#[test]
fn a_midi_note_plays_and_its_velocity_sets_loudness_and_a_note_on_with_velocity_zero_is_a_note_off() {
    // COMPLETE 4 (velocity) and 11 (Web MIDI notes)
    let level = |velocity: u8| {
        let mut live = open_preset("epiano");
        midi(&mut live, 144, 60, velocity);
        peak(&live.pull_audio(40))
    };
    let (soft, hard) = (level(20), level(127));
    assert!(soft > 0.0 && hard > soft * 1.5, "soft {soft}, hard {hard}");
    let mut live = open_preset("epiano");
    midi(&mut live, 144, 60, 100);
    live.pull_audio(10);
    midi(&mut live, 144, 60, 0);
    let after = live.pull_audio(200);
    assert!(!loud(&after[199..]), "the velocity-0 note on let go");
}

#[test]
fn space_plays_the_phrase_from_its_start_and_backspace_stops_it() {
    // COMPLETE 10 and 12 (hearing the phrase)
    let mut live = open_preset("epiano");
    assert!(!loud(&live.pull_audio(4)));
    live.event(&ev(event::KEY_DOWN, "Space"));
    live.event(&ev(event::KEY_UP, "Space"));
    let first = live.pull_audio(2);
    assert!(loud(&first[..1]), "the first note starts at once");
    let a_while = live.pull_audio(100);
    assert!(loud(&a_while), "the later notes follow");
    live.event(&ev(event::KEY_DOWN, "Backspace"));
    live.event(&ev(event::KEY_UP, "Backspace"));
    let gone = live.pull_audio(200);
    assert!(!loud(&gone[199..]), "stopped: the notes are let go and die away");
}

#[test]
fn more_notes_than_voices_steal_the_oldest_and_the_voices_are_counted_on_the_page() {
    // COMPLETE 8 (polyphony, a voice limit, oldest first)
    let text = patch(
        "sampleRate: 44100, voices: 2, bits: 16, gain: 0.3, transpose: 0.0, stretch: 1.0, window: 20.0",
        "  .env(e, attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.2)\n  .op(a, ratio: 1.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.0, env: e)\n  .heard(a)\n  .phrase(note: 60.0, velocity: 0.8, start: 0.0, duration: 0.5)",
    );
    let mut live = open_text(&text).expect("opens");
    for key in ["KeyZ", "KeyX", "KeyC"] {
        live.event(&ev(event::KEY_DOWN, key));
    }
    live.pull_audio(4);
    let shown = texts(&live.frame(16.0).patches);
    assert!(
        shown.iter().any(|t| t == "2 of 2 voices"),
        "three keys, two voices: {shown:?}"
    );
    // the oldest (Z, C3) was stolen: letting go of it changes nothing, and letting go of X and C leaves silence
    live.event(&ev(event::KEY_UP, "KeyZ"));
    live.pull_audio(4);
    let still = texts(&live.frame(16.0).patches);
    assert!(
        !still.iter().any(|t| t.ends_with("voices") && t != "2 of 2 voices"),
        "{still:?}"
    );
    live.event(&ev(event::KEY_UP, "KeyX"));
    live.event(&ev(event::KEY_UP, "KeyC"));
    let gone = live.pull_audio(200);
    assert!(!loud(&gone[199..]));
}

// ---- the file action ---------------------------------------------------------------------------------------------

#[test]
fn the_wav_action_writes_a_riff_file_of_the_phrase_at_the_patch_s_rate_and_depth() {
    // COMPLETE 13 (export with the chosen bit depth and sample rate, a declared action)
    // The epiano's own file (name, 44.1 kHz, its length, a sound) is the next test's export.
    let mut live = open_preset("epiano");
    let labels: Vec<String> = live.actions().into_iter().map(|a| a.label).collect();
    assert_eq!(labels.len(), 1, "{labels:?}");
    assert!(labels[0].starts_with("Export .wav"), "{labels:?}");
    // 8 and 24 bits: the container follows the depth
    let text = patch(
        "sampleRate: 8000, voices: 2, bits: 8, gain: 0.5, transpose: 0.0, stretch: 1.0, window: 20.0",
        "  .env(e, attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1)\n  .op(a, ratio: 1.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.0, env: e)\n  .heard(a)\n  .phrase(note: 69.0, velocity: 1.0, start: 0.0, duration: 0.2)",
    );
    let mut small = open_text(&text).expect("opens");
    let (_, wav) = export(&mut small);
    assert_eq!(u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]), 8000);
    assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 8, "8-bit samples");
    assert_eq!(
        wav.len(),
        44 + (0.2_f64 + 1.4 * 0.1 + 0.05).mul_add(8000.0, 0.0).ceil() as usize
    );
    let wide = text.replace("bits: 8", "bits: 24");
    let mut live24 = open_text(&wide).expect("opens");
    let (_, wav) = export(&mut live24);
    assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 24, "24-bit samples");
}

// ---- the same sound as the JS version ------------------------------------------------------------------------------

#[test]
fn the_electric_piano_exports_the_samples_the_js_renderer_gave_bit_for_bit() {
    // COMPLETE 1 to 9: operators, cables, ADSR, detune, velocity, voices, bit depth
    let c = compare("epiano");
    assert!(c.identical, "{} strided samples differ, worst {}", c.differing, c.worst);
    // `compare` holds the name and the 44.1 kHz rate; the length is the phrase's end plus 1.4 releases plus 50 ms
    assert_eq!(c.frames, 156_114);
}

/// Two renders of the organ, each seconds of a debug build's work, so this is a prerelease test; the fast suite holds the
/// organ's clip flag (`a_clipping_patch_is_flagged_with_the_count_of_samples`).
#[test]
#[ignore = "prerelease"]
fn a_patch_that_clips_clamps_at_full_scale_as_the_js_renderer_does() {
    // COMPLETE 22 (output above full scale is clamped): the organ's sum is 1.34 of full scale, 2040 samples past it
    let c = compare("organ");
    assert!(c.identical, "{} strided samples differ, worst {}", c.differing, c.worst);
    let mut live = open_preset("organ");
    let (_, wav) = export(&mut live);
    let (_, ints) = samples16(&wav);
    assert_eq!(
        ints.iter().map(|v| v.abs()).max(),
        Some(32767),
        "full scale, never past it"
    );
}

/// Eleven presets are the JS renderer's stream exactly. `hat` (feedback 3.5) and `lead` (2.5) are not: a self-feedback
/// above 1 grows a phase error each sample, so the one-unit-in-the-last-place difference between Bench's own `sin` and
/// V8's (a 200,000-point sum of each differs at the 13th digit; the retired JS fm-synth-bench script shows a 1-ulp nudge
/// changes the JS render itself within 17 and 83 frames) shows from frame 291 and 216: the same sound by level, not
/// the same numbers.
#[test]
#[ignore = "prerelease"]
fn every_preset_exports_the_samples_the_js_renderer_gave() {
    let chaotic = ["hat", "lead"];
    for name in PRESETS.iter().filter(|n| !chaotic.contains(n)) {
        let c = compare(name);
        assert!(
            c.identical,
            "{name}: {} strided samples differ, worst {}",
            c.differing, c.worst
        );
    }
    for name in chaotic {
        let c = compare(name);
        assert!(
            !c.identical,
            "{name}: if this is identical now, move it out of the list"
        );
        assert_eq!(c.head, 64, "{name}: the first 64 frames are the JS renderer's");
        assert!(
            (0.7..1.4).contains(&c.rms_ratio),
            "{name}: the same loudness: {}",
            c.rms_ratio
        );
    }
}

// ---- the sound model, item by item ------------------------------------------------------------------------------

/// A single-operator patch (no cables) for a note of 1 kHz-ish pitch, with `op_extra` on the operator.
fn solo(settings_bits: u32, env: &str, op_extra: &str, phrase: &str) -> String {
    patch(
        &format!(
            "sampleRate: 22050, voices: 4, bits: {settings_bits}, gain: 1.0, transpose: 0.0, stretch: 1.0, window: 20.0"
        ),
        &format!(
            "  .env(e, {env})\n  .op(a, ratio: 1.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.0, env: e{op_extra})\n  .heard(a)\n{phrase}"
        ),
    )
}

#[test]
fn feedback_changes_the_spectrum_a_saw_like_tone_is_brighter_than_a_sine() {
    // COMPLETE 3
    let bright = |feedback: &str| {
        let t = solo(
            16,
            "attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1",
            "",
            "  .phrase(note: 57.0, velocity: 1.0, start: 0.0, duration: 0.4)",
        )
        .replace("feedback: 0.0", &format!("feedback: {feedback}"));
        let s = rendered(&t);
        // the mean absolute step between samples grows with the high harmonics
        s.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / s.len() as f64
    };
    let (plain, fed) = (bright("0.0"), bright("2.0"));
    assert!(fed > plain * 1.5, "a sine {plain}, feedback 2 {fed}");
}

#[test]
fn detuned_twins_beat_and_a_fixed_frequency_ignores_the_note() {
    // COMPLETE 5 (fixed Hz) and 6 (detune beats)
    let twins = |detune: f64| {
        let text = patch(
            "sampleRate: 22050, voices: 4, bits: 16, gain: 0.4, transpose: 0.0, stretch: 1.0, window: 20.0",
            &format!(
                "  .env(e, attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1)\n  .op(a, ratio: 1.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.0, env: e)\n  .op(b, ratio: 1.0, level: 1.0, feedback: 0.0, detune: {detune:.1}, vel: 0.0, env: e)\n  .heard(a)\n  .heard(b)\n  .phrase(note: 57.0, velocity: 1.0, start: 0.0, duration: 3.0)"
            ),
        );
        let s = rendered(&text);
        // the peak of each 25 ms window: a beat makes it rise and fall, two equal sines in tune hold it level
        let peaks: Vec<f64> = s
            .chunks(550)
            .take(100)
            .map(|c| c.iter().fold(0.0_f64, |a, x| a.max(x.abs())))
            .collect();
        let (lo, hi) = peaks
            .iter()
            .skip(4)
            .fold((f64::MAX, 0.0_f64), |(l, h), p| (l.min(*p), h.max(*p)));
        hi - lo
    };
    // 220 Hz and 7 cents above it: 0.9 Hz apart, a beat about every 1.1 s, which 100 windows of 25 ms (2.5 s) span
    assert!(twins(0.0) < 0.02, "in tune: level");
    assert!(twins(7.0) > 0.2, "7 cents apart: the peaks swing");
    // a fixed operator sounds the same on two notes
    let fixed = |note: &str| {
        let t = solo(
            16,
            "attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1",
            ", fixed: 440.0",
            &format!("  .phrase(note: {note}, velocity: 1.0, start: 0.0, duration: 0.2)"),
        );
        rendered(&t)
    };
    assert_eq!(
        fixed("48.0"),
        fixed("72.0"),
        "fixed 440 Hz is the pitch of neither note"
    );
}

#[test]
fn a_stage_s_time_is_the_time_to_cover_99_9_percent_of_its_distance() {
    // COMPLETE 7: a release of 0.3 s leaves a thousandth of the level after 0.3 s
    let t = solo(
        16,
        "attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.3",
        "",
        "  .phrase(note: 69.0, velocity: 1.0, start: 0.0, duration: 0.5)",
    )
    .replace("ratio: 1.0", "ratio: 4.0");
    let s = rendered(&t);
    let rate = 22050.0_f64;
    let window = |from: f64| -> f64 {
        let a = (from * rate) as usize;
        s[a..a + 220].iter().fold(0.0_f64, |m, x| m.max(x.abs()))
    };
    assert!(window(0.40) > 0.99, "held at full level: {}", window(0.40));
    let at_release = window(0.5);
    let later = window(0.5 + 0.3);
    assert!(
        (later / at_release - 0.001).abs() < 0.0003,
        "after 0.3 s: {later} of {at_release}"
    );
}

#[test]
fn zero_level_velocity_zero_stage_times_zero_duration_and_a_low_sample_rate_behave() {
    // COMPLETE 22
    let silent = solo(
        16,
        "attack: 0.01, decay: 0.1, sustain: 0.5, release: 0.1",
        "",
        "  .phrase(note: 60.0, velocity: 0.8, start: 0.0, duration: 0.3)",
    )
    .replace("level: 1.0", "level: 0.0");
    assert!(rendered(&silent).iter().all(|x| *x == 0.0), "level 0 is silence");
    let mute = solo(
        16,
        "attack: 0.01, decay: 0.1, sustain: 0.5, release: 0.1",
        "",
        "  .phrase(note: 60.0, velocity: 0.0, start: 0.0, duration: 0.3)",
    )
    .replace("vel: 0.0", "vel: 1.0");
    assert!(
        rendered(&mute).iter().all(|x| *x == 0.0),
        "velocity 0 with full velocity sensitivity is silence"
    );
    let zero = solo(
        16,
        "attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.0",
        "",
        "  .phrase(note: 60.0, velocity: 1.0, start: 0.0, duration: 0.0)",
    );
    assert!(
        rendered(&zero).iter().all(|x| x.is_finite()),
        "zero stage times and a zero duration are finite"
    );
    let low = solo(
        16,
        "attack: 0.01, decay: 0.1, sustain: 0.5, release: 0.1",
        "",
        "  .phrase(note: 60.0, velocity: 1.0, start: 0.0, duration: 0.3)",
    )
    .replace("sampleRate: 22050", "sampleRate: 8000");
    assert!(rendered(&low).iter().any(|x| x.abs() > 0.1), "8 kHz sounds");
    let ratio_zero = solo(
        16,
        "attack: 0.01, decay: 0.1, sustain: 0.5, release: 0.1",
        "",
        "  .phrase(note: 60.0, velocity: 1.0, start: 0.0, duration: 0.3)",
    )
    .replace("ratio: 1.0", "ratio: 0.0");
    assert!(
        rendered(&ratio_zero).iter().all(|x| *x == 0.0),
        "ratio 0 is a constant phase: a sine of zero"
    );
}

/// What `wb bench build` says of a text, with the package: the exit code and every row it prints. The same verb the page's
/// diagnostics come from, so the words are the ones a person reads.
fn build_report(text: &str) -> (Exit, String) {
    struct One<'a> {
        name: &'a str,
        text: &'a str,
        sources: MemorySources,
    }
    impl SourceProvider for One<'_> {
        fn file(&self, _path: &str) -> Option<String> {
            None
        }
        fn package(&self, _name: &str) -> Option<String> {
            None
        }
        fn package_paths(&self, name: &str) -> Option<Vec<String>> {
            self.sources.package_paths(name)
        }
        fn package_file(&self, name: &str, path: &str) -> Option<String> {
            self.sources.package_file(name, path)
        }
    }
    impl Host for One<'_> {
        fn read_entry(&self, path: &str) -> Result<String, String> {
            if path == self.name {
                Ok(self.text.to_owned())
            } else {
                Err("no such file".into())
            }
        }
        fn read_bytes(&self, _path: &str) -> Result<Vec<u8>, String> {
            Err("no files".into())
        }
        fn write_file(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
            Err("no files".into())
        }
    }
    let host = One {
        name: "fm-synth.bench",
        text,
        sources: sources().1,
    };
    let args: Vec<String> = ["bench", "build", "fm-synth.bench"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let out = run_cli(&args, &host);
    (out.exit, format!("{}{}", out.stdout, out.stderr))
}

#[test]
fn six_operators_build_and_render_and_nine_are_refused() {
    // COMPLETE 1 and 21 (too many operators)
    let six: String = (0..6)
        .map(|i| {
            format!(
                "  .op(o{i}, ratio: {}.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.5, env: e)\n",
                i + 1
            )
        })
        .collect();
    let body = |ops: &str, cables: &str| {
        format!(
            "  .env(e, attack: 0.01, decay: 0.2, sustain: 0.5, release: 0.2)\n{ops}{cables}  .heard(o0)\n  .phrase(note: 60.0, velocity: 0.8, start: 0.0, duration: 0.3)"
        )
    };
    let text = patch(
        "sampleRate: 22050",
        &body(
            &six,
            "  .mod(from: o5, to: o4, amount: 1.0)\n  .mod(from: o4, to: o3, amount: 1.0)\n  .mod(from: o3, to: o0, amount: 1.0)\n",
        ),
    );
    let s = rendered(&text);
    assert!(s.iter().any(|x| x.abs() > 0.01), "six operators render");
    let nine: String = (0..9)
        .map(|i| format!("  .op(o{i}, ratio: 1.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.5, env: e)\n"))
        .collect();
    let (exit, said) = build_report(&patch("sampleRate: 22050", &body(&nine, "")));
    assert_eq!(exit, Exit::No, "{said}");
    println!("{said}");
}

#[test]
fn a_cable_cycle_no_carrier_and_an_out_of_range_value_are_refused_with_the_reason() {
    // COMPLETE 2 (a cycle is refused), 21 (no carrier, a cycle, out of range), 20 (a bad edit says what and how)
    let ops = "  .env(e, attack: 0.01, decay: 0.2, sustain: 0.5, release: 0.2)\n  .op(a, ratio: 1.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.5, env: e)\n  .op(b, ratio: 2.0, level: 1.0, feedback: 0.0, detune: 0.0, vel: 0.5, env: e)\n";
    let phrase = "  .phrase(note: 60.0, velocity: 0.8, start: 0.0, duration: 0.3)";
    let cycle = patch(
        "sampleRate: 22050",
        &format!(
            "{ops}  .mod(from: a, to: b, amount: 1.0)\n  .mod(from: b, to: a, amount: 1.0)\n  .heard(a)\n{phrase}"
        ),
    );
    let (exit, said) = build_report(&cycle);
    assert_eq!(exit, Exit::No);
    assert!(
        said.contains("modulate each other in a cycle") && said.contains("remove a cable"),
        "{said}"
    );
    let own = patch(
        "sampleRate: 22050",
        &format!("{ops}  .mod(from: a, to: a, amount: 1.0)\n  .heard(a)\n{phrase}"),
    );
    let (exit, said) = build_report(&own);
    assert_eq!(exit, Exit::No);
    assert!(
        said.contains("cycle") && said.contains("feedback"),
        "an operator cabled to itself: {said}"
    );
    let none = patch("sampleRate: 22050", &format!("{ops}{phrase}"));
    let (exit, said) = build_report(&none);
    assert_eq!(exit, Exit::No);
    assert!(
        said.contains("no operator is heard") && said.contains(".heard("),
        "{said}"
    );
    let wild = patch("sampleRate: 22050", &format!("{ops}  .heard(a)\n{phrase}")).replace("ratio: 2.0", "ratio: 99.0");
    let (exit, said) = build_report(&wild);
    assert_eq!(exit, Exit::No);
    assert!(said.contains("99"), "{said}");
    // and a patch with none of these builds with no row at all
    let fine = patch("sampleRate: 22050", &format!("{ops}  .heard(a)\n{phrase}"));
    let (exit, said) = build_report(&fine);
    assert_eq!(exit, Exit::Ok, "{said}");
    assert!(said.starts_with("built "), "{said}");
}

#[test]
fn an_operator_above_nyquist_is_a_warning_that_names_it_and_the_note() {
    // COMPLETE 21 (an alias warning)
    let t = solo(
        16,
        "attack: 0.01, decay: 0.1, sustain: 0.5, release: 0.1",
        "",
        "  .phrase(note: 96.0, velocity: 1.0, start: 0.0, duration: 0.2)",
    )
    .replace("ratio: 1.0", "ratio: 12.0")
    .replace("sampleRate: 22050", "sampleRate: 8000");
    let (exit, said) = build_report(&t);
    assert_eq!(exit, Exit::Ok, "a warning still builds: {said}");
    assert!(
        said.contains("Nyquist") && said.contains("C7") && said.contains("operator a"),
        "{said}"
    );
    let silent = solo(
        16,
        "attack: 0.01, decay: 0.1, sustain: 0.5, release: 0.1",
        "",
        "  .phrase(note: 60.0, velocity: 1.0, start: 0.0, duration: 0.2)",
    )
    .replace("level: 1.0", "level: 0.0");
    let (exit, said) = build_report(&silent);
    assert_eq!(exit, Exit::Ok);
    assert!(said.contains("the patch is silent"), "{said}");
}

// ---- the views ------------------------------------------------------------------------------------------------------

#[test]
fn the_sound_view_draws_the_meter_the_voices_and_the_harmonics_of_the_latest_note() {
    // COMPLETE 14 (clip indicator and peak) and 15 (a harmonic ruler)
    let mut live = open_preset("epiano");
    live.event(&ev(event::KEY_DOWN, "KeyQ"));
    live.pull_audio(60);
    let shown = texts(&live.frame(16.0).patches);
    assert!(shown.iter().any(|t| t == "1 of 6 voices"), "{shown:?}");
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with("peak -") && t.ends_with("dBFS, no clipping")),
        "{shown:?}"
    );
    let all = texts(&live.show(1));
    assert!(
        all.iter().any(|t| t.starts_with("ticks: harmonics of 261.6 Hz (C4)")),
        "{all:?}"
    );
}

#[test]
fn a_clipping_patch_is_flagged_with_the_count_of_samples() {
    // COMPLETE 14: the organ goes past full scale
    let mut live = open_preset("organ");
    live.event(&ev(event::KEY_DOWN, "Space"));
    live.pull_audio(40);
    let shown = texts(&live.frame(16.0).patches);
    assert!(
        shown.iter().any(|t| t.contains("CLIP") && t.contains("samples")),
        "{shown:?}"
    );
}

// ---- the Patch panel: every number is a slider that writes the Program's text ----------------------------------------

/// What the page says to an ask: 5.5 px a character.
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

/// Shows the Patch panel at 360 by 600 and answers every ask until it draws; every patch that drew it.
fn drawn_panel(live: &mut Live) -> Vec<Patch> {
    let i = live
        .views()
        .iter()
        .position(|v| v.name == "patch")
        .expect("the Patch panel");
    live.show(i);
    live.resize(360.0, 600.0);
    let mut all = Vec::new();
    let mut asks = 0;
    while let Some(request) = live.take_request() {
        asks += 1;
        assert!(asks < 30, "the panel keeps waiting");
        all.extend(live.measured(&answer_of(&request)).expect("a readable answer"));
    }
    all
}

/// The nodes that are range inputs, in the order the panel made them.
fn sliders(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect()
}

fn input(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        pointer: 1,
        ..ev(kind, value)
    }
}

/// Moves slider `node` to `value` and lets go: the text after the edit it commits.
fn drag_to(live: &mut Live, node: u32, value: &str) -> String {
    let base = live.in_force();
    live.event(&input(node, event::INPUT, value));
    let done = live.event(&input(node, event::CHANGE_VALUE, value));
    let c = done.commit.expect("letting go commits one edit");
    let units: Vec<u16> = base.encode_utf16().collect();
    let mut out: Vec<u16> = units[..c.start as usize].to_vec();
    out.extend(&c.text);
    out.extend(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

#[test]
fn a_slider_of_the_patch_panel_writes_its_number_into_the_programs_text() {
    // COMPLETE 18 (every number is editable from the page, sliders writing back into the Program text) and 20 (the text
    // is the patch)
    let mut live = open_preset("epiano");
    let patches = drawn_panel(&mut live);
    let knobs = sliders(&patches);
    assert!(
        knobs.len() >= 6,
        "the first tab's six sliders at least: {}",
        knobs.len()
    );
    let before = live.in_force();
    let after = drag_to(&mut live, knobs[0], "3");
    let changed: Vec<(&str, &str)> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1, "one line changed: {changed:?}");
    assert!(
        changed[0].0.contains(".op(a, ratio: 1.0,") && changed[0].1.contains(".op(a, ratio: 3.0,"),
        "{changed:?}"
    );
    // a slider moved to a value the Program refuses is not offered: the range is the type's (ratio 0 to 24)
    let after = drag_to(&mut live, knobs[0], "99");
    assert!(
        after.contains("ratio: 24.0,") || after.contains("ratio: 1.0,"),
        "held to the range: {after}"
    );
}

/// The "auto" buttons of the panel, in the order it made them: one per operator, after the fixed Hz slider. A button is
/// the nearest ancestor of its text that listens (a value label that reads "auto" has none within two levels).
fn auto_buttons(patches: &[Patch]) -> Vec<u32> {
    let listening: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let parent_of = |id: u32| {
        patches.iter().find_map(|p| match p {
            Patch::Create { id: i, parent, .. } | Patch::CreateBefore { id: i, parent, .. } if *i == id => {
                Some(*parent)
            }
            _ => None,
        })
    };
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::TextNode { parent, text, .. } if text == "auto" => {
                let mut at = *parent;
                for _ in 0..2 {
                    if listening.contains(&at) {
                        return Some(at);
                    }
                    at = parent_of(at)?;
                }
                None
            }
            _ => None,
        })
        .collect()
}

/// Clicks `node`: the text after the edit it commits.
fn click(live: &mut Live, node: u32) -> String {
    let base = live.in_force();
    let done = live.event(&input(node, event::ACTIVATE, ""));
    let c = done.commit.expect("a click on a set commits one edit");
    let units: Vec<u16> = base.encode_utf16().collect();
    let mut out: Vec<u16> = units[..c.start as usize].to_vec();
    out.extend(&c.text);
    out.extend(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

/// The line of `text` that holds `needle`.
fn line_of<'a>(text: &'a str, needle: &str) -> &'a str {
    text.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no `{needle}` in {text}"))
}

#[test]
fn the_panels_auto_button_writes_none_over_a_fixed_hz_and_a_number_over_none() {
    // `fixed: f64 in 1...12000? = none` (leaf vbO7WN): the panel's `set(target, none)` over a `Path<f64?>` reaches
    // `Literal::None` through write-back, and a number goes back over it
    let mut live = open_preset("hat");
    let autos = auto_buttons(&drawn_panel(&mut live));
    assert!(autos.len() >= 2, "an auto button for each operator: {autos:?}");
    // the hat's first operator has a fixed 340 Hz: its auto button writes `none` over the literal
    let after = click(&mut live, autos[0]);
    assert!(line_of(&after, ".op(a,").contains("fixed: none,"), "{after}");
    assert!(
        line_of(&after, ".op(m,").contains("fixed: 570.0,"),
        "the other is unchanged"
    );
    // with the `none` in force the button is lit, and pressing it fixes the operator at the button's start
    let mut live = open_text(&after).expect("the text with none opens");
    let autos = auto_buttons(&drawn_panel(&mut live));
    let again = click(&mut live, autos[0]);
    assert!(line_of(&again, ".op(a,").contains("fixed: 440.0,"), "{again}");
}

#[test]
fn a_fixed_hz_slider_writes_over_a_literal_over_none_and_into_an_omitted_field() {
    // `bind` over a `Path<f64?>`: a literal is replaced, `none` is replaced, and an operator that leaves `fixed` out
    // follows the note and takes `fixed: <number>` when the slider moves
    let mut live = open_preset("hat");
    let knobs = sliders(&drawn_panel(&mut live));
    let after = drag_to(&mut live, knobs[4], "1000");
    assert!(line_of(&after, ".op(a,").contains("fixed: 1000.0,"), "{after}");
    let none = after.replace("fixed: 1000.0,", "fixed: none,");
    let mut live = open_text(&none).expect("opens");
    let knobs = sliders(&drawn_panel(&mut live));
    let after = drag_to(&mut live, knobs[4], "880");
    assert!(line_of(&after, ".op(a,").contains("fixed: 880.0,"), "{after}");
    let mut live = open_preset("epiano");
    assert!(
        !live.in_force().contains("fixed"),
        "the patch says nothing of a fixed Hz"
    );
    let knobs = sliders(&drawn_panel(&mut live));
    let before = live.in_force();
    let after = drag_to(&mut live, knobs[4], "880");
    assert!(line_of(&after, ".op(a,").contains("fixed: 880.0"), "{after}");
    assert_eq!(
        line_of(&after, ".op(m,"),
        line_of(&before, ".op(m,"),
        "the others are as they were"
    );
    // an operator that leaves it out takes the auto button's value the same way
    let mut live = open_preset("epiano");
    let autos = auto_buttons(&drawn_panel(&mut live));
    let after = click(&mut live, autos[0]);
    assert!(line_of(&after, ".op(a,").contains("fixed: 440.0"), "{after}");
}

#[test]
fn a_cable_s_amount_is_a_slider_and_the_cable_s_ends_are_named_in_the_panel() {
    // COMPLETE 18: the amount of each cable is editable from the page. Its ends are not (the `set` gesture takes numbers
    // alone, see the findings): the page says so and the text is where a name changes.
    let mut live = open_preset("epiano");
    let patches = drawn_panel(&mut live);
    let knobs = sliders(&patches);
    // four operators of six sliders, two envelopes of four, then the first cable's amount
    let amount = knobs[4 * 6 + 2 * 4];
    let before = live.in_force();
    let after = drag_to(&mut live, amount, "2.5");
    let changed: Vec<&str> = after.lines().filter(|l| !before.lines().any(|b| b == *l)).collect();
    assert_eq!(changed, ["  .mod(from: m, to: a, amount: 2.5)"], "{changed:?}");
    let shown = texts(&patches);
    assert!(shown.iter().any(|t| t == "cable 1: m modulates a"), "{shown:?}");
    assert!(
        shown.iter().any(|t| t.contains("edit its name in the text")),
        "{shown:?}"
    );
}

#[test]
fn the_envelope_picture_is_the_envelope_the_sound_has() {
    // COMPLETE 7: "an envelope picture matches the rendered waveform"; 17 (an envelope picture per operator)
    let text = patch(
        "sampleRate: 22050, voices: 4, bits: 16, gain: 1.0, transpose: 0.0, stretch: 1.0, window: 20.0",
        "  .env(e, attack: 0.05, decay: 0.3, sustain: 0.4, release: 0.2)\n  .op(a, ratio: 4.0, level: 1.0, feedback: 0.0, detune: 0.0, fixed: 1000.0, vel: 0.0, env: e)\n  .heard(a)\n  .phrase(note: 60.0, velocity: 1.0, start: 0.0, duration: 0.5)",
    );
    let mut live = open_text(&text).expect("opens");
    let i = live
        .views()
        .iter()
        .position(|v| v.name == "envelopes")
        .expect("the Envelopes view");
    let drawn = live.show(i);
    let points = drawn
        .iter()
        .find_map(|p| match p {
            Patch::Attr { name, value, .. } if name == "points" => Some(value.clone()),
            _ => None,
        })
        .expect("a polyline of the envelope");
    let numbers: Vec<f64> = points
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|n| n.parse().ok())
        .collect();
    assert_eq!(
        numbers.len(),
        480,
        "240 points of x and y: {}",
        &points[..points.len().min(80)]
    );
    // the picture's frame: a hold of 0.5 s then 0.22 s of tail over 240 points, level 1 at y 20 and 0 at y 250
    let (hold, tail, rate) = (0.5_f64, 0.22_f64, 22050.0_f64);
    let s = rendered(&text);
    let mut worst = 0.0_f64;
    for k in (4..240).step_by(7) {
        let t = k as f64 / 240.0 * (hold + tail);
        let drawn = (250.0 - numbers[2 * k + 1]) / 230.0;
        let from = (t * rate) as usize;
        // a millisecond of the 1 kHz sine holds a whole cycle: its peak is the envelope there
        let heard = s[from..(from + 22).min(s.len())]
            .iter()
            .fold(0.0_f64, |m, x| m.max(x.abs()));
        worst = worst.max((drawn - heard).abs());
    }
    assert!(
        worst < 0.06,
        "the picture and the sound differ by up to {worst} of full level"
    );
}
