//! A Program built into a running C child: the front end, the emitter, `cc`, and a spawned process.

use crate::child::{self, Proc};
use crate::emit::{self, Emitted};
use crate::programs::{self, Lowered, Prog};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Built {
    pub prog: Prog,
    pub lowered: Lowered,
    pub emitted: Emitted,
    pub exe: PathBuf,
    pub lower_time: Duration,
    pub emit_time: Duration,
}

/// Where scratch files go: `$C_SPIKE_DIR`, else the system temp directory.
pub fn work_dir() -> PathBuf {
    let d = std::env::var("C_SPIKE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("c-spike"));
    std::fs::create_dir_all(&d).expect("work dir");
    d
}

pub fn build(name: &str, opt: &str, defines: &[&str], tag: &str) -> Result<Built, String> {
    let prog = programs::by_name(name);
    let t = Instant::now();
    let lowered = programs::lowered(&prog)?;
    let lower_time = t.elapsed();
    let t = Instant::now();
    let emitted = emit::emit(&lowered.lir, &lowered.ir, prog.entries).map_err(|r| format!("{name}: {r}"))?;
    let emit_time = t.elapsed();
    let dir = work_dir();
    let c = dir.join(format!("{name}{tag}.c"));
    let exe = dir.join(format!("{name}{tag}"));
    // A mutation of the emitted C for proving the comparison catches a fault: `C_SPIKE_MUTATE=from=>to`.
    let mut text = emitted.c.clone();
    if let Ok(m) = std::env::var("C_SPIKE_MUTATE") {
        let (from, to) = m.split_once("=>").ok_or("C_SPIKE_MUTATE is from=>to")?;
        let n = text.matches(from).count();
        if n == 0 {
            return Err(format!("C_SPIKE_MUTATE: `{from}` is not in the C"));
        }
        eprintln!("mutating {n} place(s): `{from}` to `{to}`");
        text = text.replace(from, to);
    }
    std::fs::write(&c, &text).map_err(|e| e.to_string())?;
    let page_define = format!("-DPAGE={}u", crate::engine::page());
    let mut defs: Vec<&str> = defines.to_vec();
    defs.push(&page_define);
    child::compile(&c, &exe, opt, &defs)?;
    Ok(Built {
        prog,
        lowered,
        emitted,
        exe,
        lower_time,
        emit_time,
    })
}

pub fn spawn(exe: &Path) -> Result<Proc, String> {
    Proc::spawn(exe)
}

impl Built {
    pub fn entry_index(&self, name: &str) -> u32 {
        self.emitted
            .entries
            .iter()
            .position(|e| e.name == name)
            .unwrap_or_else(|| panic!("no entry {name}")) as u32
    }
}
