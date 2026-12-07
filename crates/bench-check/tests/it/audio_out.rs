//! MODULES.md "Audio out": `.audio(rate:, block:)` is a case of `Clock`, `Mono` and `Stereo` are the kit's
//! types named as `Time` is, and an audio output is an `inout` port that comes once and with an audio clock.

use bench_check::*;

/// A module whose `clock` hook is `$clock` and whose `step` takes `$ports` after the state and the Program.
macro_rules! synth {
    ($clock:literal, $ports:literal, $body:literal) => {
        concat!(
            "record Key { index: int, on: bool }\nrecord St { n: int }\n",
            "pub builder B { rate: int = 48000 }\npub language B {\n",
            $clock,
            "fn init(p: B) -> St { return St(n: 0) }\n",
            "fn step(st: inout St, p: B, ",
            $ports,
            ") {\n",
            $body,
            "\n}\n}\n"
        )
    };
}

ok!(
    mono_write_ok,
    "audio.output",
    synth!(
        "fn clock(p: B) -> Clock { return .audio(rate: p.rate, block: 256) }\n",
        "keys: [Key max 4], out: inout Mono",
        "for i in 0 ..< out.samples.count { out.samples[i] = f32(0.25) }"
    )
);
ok!(
    stereo_write_ok,
    "audio.output",
    synth!(
        "fn clock(p: B) -> Clock { return .audio(rate: 44100, block: 128) }\n",
        "out: inout Stereo, t: Time",
        "for i in 0 ..< out.left.count { out.left[i] = f32(0.5)\nout.right[i] = f32(-0.5) }"
    )
);
ok!(
    audio_clock_value_ok,
    "audio.clock",
    "fn c(r: int) -> Clock { return .audio(rate: r, block: 64) }"
);
bad!(
    audio_clock_needs_labels,
    "audio.clock",
    codes::LABEL,
    "fn c() -> Clock { return .audio(48000, 64) }"
);
bad!(
    audio_output_needs_inout,
    "audio.output",
    codes::PORT,
    synth!(
        "fn clock(p: B) -> Clock { return .audio(rate: p.rate, block: 256) }\n",
        "out: Mono",
        "st.n += 1"
    )
);
bad!(
    second_audio_output_bad,
    "audio.pair",
    codes::PORT,
    synth!(
        "fn clock(p: B) -> Clock { return .audio(rate: p.rate, block: 256) }\n",
        "a: inout Mono, b: inout Stereo",
        "st.n += 1"
    ),
    "audio output"
);
bad!(
    audio_output_without_clock_bad,
    "audio.pair",
    codes::LANGUAGE,
    synth!("", "out: inout Mono", "st.n += 1"),
    "clock"
);
ok!(
    other_clocks_still_ok,
    "lang.clock",
    synth!(
        "fn clock(p: B) -> Clock { return .tick(seconds: 0.5) }\n",
        "keys: [Key max 4]",
        "st.n += 1"
    )
);
