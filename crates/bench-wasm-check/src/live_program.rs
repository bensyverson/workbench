//! A single Program's live run on the real compiled engine (`tests/run_parity.test.mjs`, leaf vQIVVL): wb-core's
//! `Live::open_on` with this crate's compiler, as the run worker opens one, must play its hooks on `EngineKind::Wasm`
//! and show, sound and commit what the tree walker does. The script is wb-core's own (`tests/live_script`, included
//! by path): the FM voice bank's views, a key's audio blocks, a param slider's preview and commit, the hashes, and a
//! Grip's drag in Lens Bench. The answer is `ok` or `DIFF <why>`.

use crate::live_script::{LENS, fm, fm_transcript, grip_transcript};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_core::live::Live;
use wb_run::{CompilerRef, EngineKind};

/// A script: what the page sees of a run, as one text.
type Script = fn(&mut Live) -> String;

/// Opens `text` on the compiled engine and on the tree walker, plays `script` on both, and compares; the compiled run
/// must not have fallen back, at its open or after the script's rebuilds.
fn same_on_both(compiler: &'static RefCell<Compiler>, name: &str, text: &str, script: Script) -> Result<(), String> {
    let open = |c: Option<CompilerRef<'static>>| match Live::open_on(name, text, Default::default(), c) {
        Ok(Some(live)) => Ok(live),
        Ok(None) => Err(format!("{name} opens no live run")),
        Err(e) => Err(format!("{name} does not open: {e}")),
    };
    let mut on = open(Some(CompilerRef(compiler)))?;
    let ran = |live: &Live, when: &str| {
        let e = live.engine();
        if e.used == EngineKind::Wasm {
            Ok(())
        } else {
            Err(format!("{name} {when} ran on {:?}, not Wasm: {:?}", e.used, e.reason))
        }
    };
    ran(&on, "at its open")?;
    let mut tree = open(None)?;
    let got = script(&mut on);
    ran(&on, "after the script")?;
    let want = script(&mut tree);
    if got != want {
        let at = got.lines().zip(want.lines()).position(|(a, b)| a != b);
        return Err(format!("{name}: the transcripts differ at line {at:?}"));
    }
    Ok(())
}

pub fn live_program(compiler: &'static RefCell<Compiler>) -> String {
    let fm_text = fm();
    let legs: [(&str, &str, Script); 2] = [
        ("fm.bench", &fm_text, fm_transcript),
        ("lens.bench", LENS, grip_transcript),
    ];
    for (name, text, script) in legs {
        if let Err(why) = same_on_both(compiler, name, text, script) {
            return format!("DIFF {why}");
        }
    }
    "ok".into()
}
