//! Review probes (rev61a) for the version 9 words: every message decoder is handed every strict prefix of a valid
//! message, a message with a byte after its end, and the same message with each of its words forged to a huge count.
//! A decoder must refuse the first two and neither panic nor hang on the third.

use wb_abi::schema::{gpu_type, severity};
use wb_abi::{
    GpuAnswer, GpuOutcome, GpuTable, GpuUniform, KeyEntry, KeyTable, LogEntry, LogTail, RunDiag, RunFile, RunJob,
    RunOutcome, RunReport, RunSlots,
};

fn diag(code: &str) -> RunDiag {
    RunDiag {
        start: 1,
        end: 2,
        severity: severity::WARNING,
        code: code.into(),
        message: "m".into(),
        tip: "t".into(),
    }
}

/// Each message's valid bytes and a decoder that says only whether they were accepted.
type Case = (&'static str, Vec<u8>, fn(&[u8]) -> bool);

fn messages() -> Vec<Case> {
    let log = LogTail {
        cut_to: 2,
        entries: vec![LogEntry {
            stamp: 1 << 40,
            kind: 3,
            name: "n".into(),
            value: "{}".into(),
        }],
    };
    vec![
        ("log", log.encode(), |b| LogTail::decode(b).is_ok()),
        (
            "slots",
            RunSlots {
                run: vec![diag("a")],
                halted: vec![],
                tests: vec![diag("b"), diag("c")],
            }
            .encode(),
            |b| RunSlots::decode(b).is_ok(),
        ),
        (
            "keys",
            KeyTable {
                entries: vec![KeyEntry {
                    code: "KeyZ".into(),
                    key: "z".into(),
                    mods: 8,
                }],
            }
            .encode(),
            |b| KeyTable::decode(b).is_ok(),
        ),
        (
            "gpu table",
            GpuTable {
                uniforms: vec![GpuUniform {
                    name: "u".into(),
                    ty: gpu_type::F32,
                    size: 4,
                    len: 2,
                }],
                textures: Vec::new(),
            }
            .encode(),
            |b| GpuTable::decode(b).is_ok(),
        ),
        (
            "gpu pixels",
            GpuAnswer {
                tag: 1,
                outcome: GpuOutcome::Pixels {
                    width: 1,
                    height: 1,
                    data: vec![0.0, 1.0, 2.0, 3.0],
                },
            }
            .encode(),
            |b| GpuAnswer::decode(b).is_ok(),
        ),
        (
            "gpu failed",
            GpuAnswer {
                tag: 1,
                outcome: GpuOutcome::CompileFailed("log".into()),
            }
            .encode(),
            |b| GpuAnswer::decode(b).is_ok(),
        ),
        (
            "job",
            RunJob {
                job: 1,
                name: "n".into(),
                function: Some("main".into()),
                text: "t".into(),
                step: 2,
                base_step: 1,
                moves: 0,
                kind: 2,
                files: vec![RunFile {
                    pkg: 0,
                    path: "p".into(),
                    bytes: "x".into(),
                }],
                log,
                program: Some("p".into()),
                opens: 1,
                tally: true,
            }
            .encode(),
            |b| RunJob::decode(b).is_ok(),
        ),
        (
            "report",
            RunReport {
                job: 1,
                diags: vec![diag("d")],
                outcome: RunOutcome::Idle("ok".into()),
                step: 3,
                refusal: 0,
                views: None,
                view_titles: vec![],
                page: None,
                programs: vec!["a".into(), "b".into()],
            }
            .encode(),
            |b| RunReport::decode(b).is_ok(),
        ),
    ]
}

#[test]
fn every_prefix_and_a_trailing_byte_is_refused() {
    for (name, bytes, accepts) in messages() {
        assert!(accepts(&bytes), "{name}: the valid message is accepted");
        for n in 0..bytes.len() {
            assert!(!accepts(&bytes[..n]), "{name}: a prefix of {n} bytes is accepted");
        }
        let mut more = bytes.clone();
        more.push(0);
        assert!(!accepts(&more), "{name}: a trailing byte is accepted");
    }
}

#[test]
fn a_forged_word_never_panics_or_hangs() {
    for (_, bytes, accepts) in messages() {
        for at in (0..bytes.len().saturating_sub(3)).step_by(1) {
            for forged in [u32::MAX, 0x7fff_ffff, 0x8000_0000, 0x0100_0000, 0] {
                let mut b = bytes.clone();
                b[at..at + 4].copy_from_slice(&forged.to_le_bytes());
                let _ = accepts(&b);
            }
        }
    }
}

/// A table is a draw's layout: its words are counted in `u32`, and a forged `len` must not overflow the count.
#[test]
fn a_forged_uniform_len_is_refused_and_a_table_that_fits_is_not() {
    let one = |size, len| GpuTable {
        uniforms: vec![GpuUniform {
            name: "u".into(),
            ty: gpu_type::F32,
            size,
            len,
        }],
        textures: Vec::new(),
    };
    assert_eq!(
        GpuTable::decode(&one(4, 0x4000_0001).encode()),
        Err(wb_abi::RunDecodeError::Corrupt("uniform words"))
    );
    // two uniforms that are each small but together past what a draw's byte length can address
    let mut two = one(4, 0x1fff_ffff);
    two.uniforms.push(two.uniforms[0].clone());
    assert!(GpuTable::decode(&two.encode()).is_err());
    let fits = one(4, 0x0fff_ffff);
    assert_eq!(GpuTable::decode(&fits.encode()), Ok(fits));
}
