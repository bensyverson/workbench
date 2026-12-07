//! The page dogfood's kept FM voice bank (leaf hWZ0LG): the real fixture opens as a live run with sound, and its keys (a
//! MIDI note) are heard in the next block pulled.

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;

const FM: &str = include_str!("../../../../web/test/fixtures/fm.bench");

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

#[test]
fn the_fm_voice_bank_opens_with_sound_and_a_midi_key_is_heard() {
    let mut live = Live::open("fm.bench", FM)
        .expect("opens")
        .expect("the file holds a Program with views and sound");
    live.show(0);
    let f = live.audio_format().expect("an audio output");
    assert_eq!((f.rate, f.block, f.channels), (48000, 256, 1));
    live.event(&ev(event::GESTURE, ""));
    let quiet = live.pull_audio(2);
    assert!(quiet.iter().all(|b| b.channels[0].iter().all(|x| *x == 0.0)));
    live.event(&ev(event::MIDI, r#"{"t":0,"bytes":[144,69,100]}"#));
    let heard = live.pull_audio(4);
    assert_eq!(heard.len(), 4);
    assert!(
        heard[0].channels[0].iter().any(|x| *x != 0.0),
        "heard in the very next block"
    );
    assert!(
        heard
            .iter()
            .all(|b| b.channels[0].iter().all(|x| x.is_finite() && x.abs() <= 1.0))
    );
}
