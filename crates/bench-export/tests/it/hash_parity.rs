//! The C hash of a state where it lies in the interpreter's memory equals `Resident::hash` (bench-rt's
//! canonical encoder over bench-lir's layout reader). The interpreter's memory is handed to the C walker
//! as the bytes of its region: each state is dumped (the whole memory and the state's address) into a
//! file, and a small C driver, built with the generated table and `c/hash.c`, hashes every record.

use crate::cc::{compile, compilers, hash_c, scratch};
use crate::fixtures::Fixture;
use crate::rt_common::Gen;
use bench_export::desc::{Desc, describe};
use bench_lir::LirSession;
use std::path::PathBuf;
use std::process::Command;
use wb_sweep::Sweep;

const MAIN: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include "hash.h"
/* argv[1]: the dump (records of [state address][memory length][memory]); argv[2]: frames */
int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb");
  uint32_t cap = argc > 2 ? (uint32_t)atoi(argv[2]) : 65536u;
  bh_frame *frames = malloc((cap ? cap : 1) * sizeof *frames);
  for (;;) {
    uint32_t hdr[2], i;
    uint8_t *mem, out[32];
    int r;
    if (fread(hdr, 4, 2, f) != 2) break;
    mem = malloc(hdr[1]);
    if (fread(mem, 1, hdr[1], f) != hdr[1]) return 2;
    r = bh_state_hash(&st_desc, mem, hdr[1], hdr[0], frames, cap, out);
    if (r) printf("E%d\n", r);
    else { for (i = 0; i < 32; i++) printf("%02x", out[i]); printf("\n"); }
    free(mem);
  }
  return 0;
}
"#;

/// The C driver for one state type, built.
pub struct Driver {
    pub desc: Desc,
    pub bin: PathBuf,
    pub dir: PathBuf,
}

impl Driver {
    pub fn build(exe: &str, desc: Desc, flags: &[&str]) -> Driver {
        let dir = scratch("hash");
        let src = dir.join("drive.c");
        std::fs::write(
            &src,
            format!(
                "#include <stdio.h>\n#include <stdlib.h>\n#include \"hash.h\"\n{}\n{}",
                desc.to_c("st"),
                MAIN.replace("#include <stdio.h>\n#include <stdlib.h>\n#include \"hash.h\"\n", "")
            ),
        )
        .unwrap();
        let bin = dir.join("drive");
        compile(exe, &[&src, &hash_c()], &bin, flags).unwrap_or_else(|e| panic!("{e}"));
        Driver { desc, bin, dir }
    }

    /// The digests (hex) or `E<code>` the C walker answers for each record of `dump`.
    pub fn run(&self, dump: &[u8], frames: u32) -> Vec<String> {
        let file = self.dir.join("dump.bin");
        std::fs::write(&file, dump).unwrap();
        let out = Command::new(&self.bin)
            .arg(&file)
            .arg(frames.to_string())
            .output()
            .expect("run");
        assert!(out.status.success(), "the driver failed: {:?}", out.status);
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

/// One record of a dump: the memory and where the state lies.
pub fn record(dump: &mut Vec<u8>, sess: &LirSession) {
    let (mem, _, at) = sess.memory();
    dump.extend(at.to_le_bytes());
    dump.extend((mem.len() as u32).to_le_bytes());
    dump.extend(mem);
}

pub fn hex(d: [u8; 32]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// A fixture's session, descriptor and driver.
pub fn rig(exe: &str, fix: &Fixture, flags: &[&str]) -> (LirSession, Driver, std::rc::Rc<bench_ir::Program>) {
    let (sess, ir) = fix.open();
    let (_, ty, _) = sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ty).unwrap_or_else(|e| panic!("{}: {e}", fix.name));
    (sess, Driver::build(exe, desc, flags), ir)
}

/// States generated for each fixture, 5,000 in all by default: the first few seeds are fixed (the
/// generator's own edge values), the rest are drawn from the sweep's seed (`WB_SEED` replays).
const STATES: usize = 5_000;

#[test]
fn the_c_hash_equals_resident_hash_for_the_corpus_and_generated_states_of_every_kind() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let sweep = Sweep::new();
    let corpus = Fixture::corpus();
    let per = sweep.count(STATES / corpus.len(), 6 * STATES / corpus.len());
    let mut total = 0;
    for (n, fix) in corpus.iter().enumerate() {
        let (mut sess, drv, _) = rig(&exe, fix, &["-O1"]);
        let ty = fix.state_ty();
        let mut rng = sweep.rng(n as u32 + 1);
        let mut dump = Vec::new();
        let mut want = Vec::new();
        // the state `init` made, then generated ones
        record(&mut dump, &sess);
        want.push(hex(sess.hash(fix.ck, ty).expect("init hash")));
        for i in 0..per {
            let seed = if i < 8 { i as u32 } else { rng.next_u32() };
            let v = Gen::new(fix.ck, seed).value(ty, 0);
            assert!(sess.set_state(&v), "{} seed {seed}: the state is written", fix.name);
            record(&mut dump, &sess);
            want.push(hex(sess
                .hash(fix.ck, ty)
                .unwrap_or_else(|e| panic!("{} seed {seed}: {e}", fix.name))));
        }
        let got = drv.run(&dump, 1 << 16);
        assert_eq!(got.len(), want.len(), "{}: one answer per state", fix.name);
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert_eq!(g, w, "{}: state {i} (WB_SEED replays)", fix.name);
        }
        total += want.len();
    }
    assert!(total >= STATES, "{total} states");
}
