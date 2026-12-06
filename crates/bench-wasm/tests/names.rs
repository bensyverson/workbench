//! The name section: a V8 profile names generated functions by it. `encode` and `encode_with` stay
//! bare (their bytes are the goldens); `encode_named` adds the section; the compiled engine uses it.

mod common;

use bench_lir::*;
use bench_wasm::engine::{Backend, Compiler, EMITTER_VERSION};
use bench_wasm::{Strip, encode, encode_named, encode_with};
use common::*;
use std::cell::RefCell;
use std::rc::Rc;

fn two() -> Program {
    let mut p = Program::default();
    let mut a = FuncBuilder::new("alpha", &[I32], &[I32], false);
    let s = a.let_(I32, Op::Bin(BinKind::Add, I32, l(0), l(0)));
    a.emit(Stmt::Return(vec![s.into()]));
    p.add_func(a.finish());
    let mut b = FuncBuilder::new("beta$list<int>", &[I32], &[I32], false);
    b.emit(Stmt::Return(vec![l(0)]));
    p.add_func(b.finish());
    p
}

fn u(b: &[u8], at: &mut usize) -> usize {
    let (mut v, mut shift) = (0usize, 0);
    loop {
        let byte = b[*at];
        *at += 1;
        v |= usize::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return v;
        }
        shift += 7;
    }
}

fn name(b: &[u8], at: &mut usize) -> String {
    let n = u(b, at);
    let s = String::from_utf8(b[*at..*at + n].to_vec()).expect("utf8");
    *at += n;
    s
}

/// The sections as (id, body), in file order.
fn sections(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut at = 8;
    let mut out = Vec::new();
    while at < bytes.len() {
        let id = bytes[at];
        at += 1;
        let n = u(bytes, &mut at);
        out.push((id, bytes[at..at + n].to_vec()));
        at += n;
    }
    out
}

/// The function names of a module's name section: (index, name).
fn function_names(bytes: &[u8]) -> Vec<(usize, String)> {
    let secs = sections(bytes);
    let (id, body) = secs.last().expect("a section");
    assert_eq!(*id, 0, "the name section is a custom section, last");
    let mut at = 0;
    assert_eq!(name(body, &mut at), "name");
    let mut out = Vec::new();
    while at < body.len() {
        let sub = body[at];
        at += 1;
        let n = u(body, &mut at);
        let end = at + n;
        if sub == 1 {
            for _ in 0..u(body, &mut at) {
                let i = u(body, &mut at);
                out.push((i, name(body, &mut at)));
            }
        }
        at = end;
    }
    out
}

#[test]
fn the_bare_encoders_write_no_custom_section() {
    let bytes = encode(&two(), &[FuncId(0)]).unwrap();
    assert!(sections(&bytes).iter().all(|(id, _)| *id != 0));
    let bytes = encode_with(&two(), &[FuncId(0)], Strip::NONE).unwrap();
    assert!(sections(&bytes).iter().all(|(id, _)| *id != 0));
}

#[test]
fn the_named_module_names_every_function_by_its_index_after_the_imports() {
    let bytes = encode_named(&two(), &[FuncId(0)], Strip::NONE).unwrap();
    // No program imports: the core's memory and block global come first, and neither is a function.
    assert_eq!(
        function_names(&bytes),
        vec![(0, "alpha".to_string()), (1, "beta$list<int>".to_string())]
    );
}

#[test]
fn imports_shift_the_indexes_and_the_rest_of_the_module_is_unchanged() {
    let mut p = two();
    p.add_import(Import {
        module: "env".into(),
        name: "host".into(),
        params: vec![],
        results: vec![],
        status: false,
    });
    let bare = encode(&p, &[FuncId(0)]).unwrap();
    let named = encode_named(&p, &[FuncId(0)], Strip::NONE).unwrap();
    assert_eq!(function_names(&named)[0], (1, "alpha".to_string()));
    assert_eq!(
        &named[..bare.len()],
        &bare[..],
        "the name section is appended, nothing moves"
    );
    let secs = sections(&named);
    assert_eq!(secs.len(), sections(&bare).len() + 1);
}

#[test]
fn a_stripped_module_is_named_too() {
    let bytes = encode_named(&two(), &[], Strip::BOTH).unwrap();
    assert_eq!(function_names(&bytes).len(), 2);
}

#[test]
fn a_program_with_no_functions_gets_no_name_section() {
    let bytes = encode_named(&Program::default(), &[], Strip::NONE).unwrap();
    assert_eq!(bytes, encode(&Program::default(), &[]).unwrap());
}

/// A backend that keeps the module's bytes and refuses to instantiate it: the run falls back to
/// the IR interpreter, which is all this test needs of it.
struct Recorder(Rc<RefCell<Vec<Vec<u8>>>>);

impl Backend for Recorder {
    fn instantiate(&mut self, bytes: &[u8], _block: u32) -> Result<u32, i32> {
        self.0.borrow_mut().push(bytes.to_vec());
        Err(-1)
    }
    fn release(&mut self, _first: u32, _n: u32) {}
    fn state_alloc(&mut self, _bytes: u32) -> Option<u32> {
        Some(16)
    }
    fn state_free(&mut self, _addr: u32) {}
    fn run_free(&mut self) {}
    fn run_chunk(&mut self, _min: u32) -> Option<u32> {
        None
    }
    fn call_entry(&mut self, _slot: u32, _args: u32, _result: u32) -> Option<i32> {
        None
    }
    fn call_alloc(&mut self, _slot: u32, _size: u32) -> u32 {
        0
    }
    fn call_drop(&mut self, _slot: u32, _address: u32, _heap: u32) {}
    fn load(&self, _mem: Mem, _addr: u32) -> Option<u64> {
        Some(0)
    }
    fn store(&mut self, _mem: Mem, _addr: u32, _bits: u64) -> Option<()> {
        Some(())
    }
    fn read_bytes(&self, _addr: u32, len: u32) -> Option<Vec<u8>> {
        Some(vec![0; len as usize])
    }
    fn write_bytes(&mut self, _addr: u32, _bytes: &[u8]) -> Option<()> {
        Some(())
    }
}

#[test]
fn the_compiled_engine_names_the_functions_it_emits_and_the_emitter_version_moved() {
    let ck = bench_check::check_source("bench 1\nfn double(x: int) -> int { return x + x }\n");
    let ir = bench_ir::lower(&ck, &["double"]).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut c = Compiler::new(Box::new(Recorder(seen.clone())));
    let _ = c.run(
        &ck,
        &ir,
        "double",
        vec![bench_rt::Val::Int(2)],
        bench_rt::Budget::default(),
    );
    let seen = seen.borrow();
    assert_eq!(seen.len(), 1, "one module was offered to the backend");
    let names: Vec<String> = function_names(&seen[0]).into_iter().map(|(_, n)| n).collect();
    assert!(names.iter().any(|n| n.starts_with("double")), "{names:?}");
    assert!(names.iter().any(|n| n.starts_with("entry$")), "{names:?}");
    assert_eq!(EMITTER_VERSION, 4, "the module changed, so a cached one is stale");
}
