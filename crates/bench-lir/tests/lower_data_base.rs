//! The constants image is addressed from a base the caller picks (`lower_at`): the LIR interpreter
//! keeps `region::DATA_BASE`, while a backend whose memory is not the interpreter's (the core's
//! linear memory, where the image sits in a chunk the core allocated) lowers at that chunk's
//! address. The image's bytes are the same either way except for the pointers inside it.

#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::codec::CodecMem;
use bench_lir::lower::{lower, lower_at};
use bench_lir::print::print_program;
use bench_lir::region::DATA_BASE;
use run_common::*;

const SRC: &str = "bench 1\nfn main() -> [String] { return [\"ab\", \"cd\", \"ab\"] }\n";

fn ir() -> bench_ir::Program {
    let c = bench_check::check_source(SRC);
    assert!(c.ok());
    lowered(&c, "main").expect("lowers")
}

#[test]
fn the_default_base_is_the_interpreters() {
    let p = ir();
    let (a, b) = (
        lower(&p, &["main"]).unwrap(),
        lower_at(&p, &["main"], DATA_BASE).unwrap(),
    );
    assert_eq!(print_program(&a), print_program(&b));
    assert_eq!(a.data, b.data);
}

#[test]
fn a_moved_image_moves_every_pointer_into_it() {
    let p = ir();
    let moved = DATA_BASE + 0x4000;
    let (a, b) = (lower(&p, &["main"]).unwrap(), lower_at(&p, &["main"], moved).unwrap());
    assert_eq!(a.data.len(), b.data.len());
    // The image's own bytes hold no pointer here (the list is built at run time from string
    // constants), so what moves is the addresses the code uses.
    assert_eq!(a.data, b.data);
    let shown = print_program(&b);
    assert!(
        shown.contains(&(moved).to_string()) || shown.contains(&format!("{:#x}", moved)),
        "{shown}"
    );
    assert!(!print_program(&a).contains(&format!("{}", moved)));
}

/// A flat byte memory as a codec's.
struct Flat(Vec<u8>);

impl bench_lir::codec::CodecMem for Flat {
    fn load(&self, _: bench_lir::Mem, _: u32) -> Option<u64> {
        None
    }
    fn store(&mut self, _: bench_lir::Mem, _: u32, _: u64) -> Option<()> {
        None
    }
    fn alloc(&mut self, _: u32) -> Option<u32> {
        None
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.0.get(addr as usize..(addr + len) as usize).map(<[u8]>::to_vec)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.0
            .get_mut(addr as usize..addr as usize + bytes.len())?
            .copy_from_slice(bytes);
        Some(())
    }
}

#[test]
fn place_data_writes_the_image_where_the_lowering_addressed_it() {
    let p = ir();
    let base = 256;
    let prog = lower_at(&p, &["main"], base).unwrap();
    let mut m = Flat(vec![0; 1024]);
    bench_lir::codec::place_data(&mut m, base, &prog.data).expect("fits");
    assert_eq!(m.read_bytes(base, prog.data.len() as u32).unwrap(), prog.data);
    assert!(
        bench_lir::codec::place_data(&mut m, 1020, &prog.data).is_none(),
        "an image past the memory is refused, not a panic"
    );
}
