//! A wasm decoder for tests only: sections, then each body's instructions, with a way back to
//! bytes so a test can check that what the encoder emitted is what the decoder read.

#![allow(dead_code)]

use bench_wasm::leb;

#[derive(Debug, PartialEq)]
pub struct Import {
    pub module: String,
    pub name: String,
    pub kind: ImportKind,
}

#[derive(Debug, PartialEq)]
pub enum ImportKind {
    Func(u32),
    Memory { min: u64, max: Option<u64> },
    Global { ty: u8, mutable: bool },
    Table,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Instr {
    /// The opcode; a 0xfc-prefixed one is `0xfc00 | sub`.
    pub op: u16,
    /// Immediates in order: a `br_table` gives its count, labels, then the default; a float
    /// constant gives its bits.
    pub imms: Vec<i64>,
}

#[derive(Debug)]
pub struct Body {
    pub locals: Vec<(u32, u8)>,
    pub code: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Module {
    /// The ids of the sections in file order.
    pub sections: Vec<u8>,
    pub types: Vec<(Vec<u8>, Vec<u8>)>,
    pub imports: Vec<Import>,
    pub funcs: Vec<u32>,
    pub exports: Vec<(String, u8, u32)>,
    pub bodies: Vec<Body>,
}

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
}

impl Rd<'_> {
    fn byte(&mut self) -> u8 {
        let v = *self.b.get(self.at).expect("read past the end");
        self.at += 1;
        v
    }
    fn u(&mut self) -> u64 {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = self.byte();
            v |= u64::from(b & 0x7f) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                return v;
            }
        }
    }
    fn s(&mut self) -> i64 {
        let (mut v, mut shift) = (0i64, 0);
        loop {
            let b = self.byte();
            v |= i64::from(b & 0x7f) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                if shift < 64 && b & 0x40 != 0 {
                    v |= -1i64 << shift;
                }
                return v;
            }
        }
    }
    fn name(&mut self) -> String {
        let n = self.u() as usize;
        let s = std::str::from_utf8(&self.b[self.at..self.at + n]).unwrap().to_string();
        self.at += n;
        s
    }
    fn done(&self) -> bool {
        self.at >= self.b.len()
    }
}

pub fn decode(bytes: &[u8]) -> Module {
    assert_eq!(&bytes[..8], b"\0asm\x01\0\0\0", "the header");
    let mut m = Module::default();
    let mut r = Rd { b: bytes, at: 8 };
    while !r.done() {
        let id = r.byte();
        let len = r.u() as usize;
        let end = r.at + len;
        let mut s = Rd {
            b: &bytes[..end],
            at: r.at,
        };
        m.sections.push(id);
        match id {
            1 => {
                for _ in 0..s.u() {
                    assert_eq!(s.byte(), 0x60);
                    let ps = (0..s.u()).map(|_| s.byte()).collect();
                    let rs = (0..s.u()).map(|_| s.byte()).collect();
                    m.types.push((ps, rs));
                }
            }
            2 => {
                for _ in 0..s.u() {
                    let (module, name) = (s.name(), s.name());
                    let kind = match s.byte() {
                        0 => ImportKind::Func(s.u() as u32),
                        1 => {
                            s.byte();
                            let flag = s.u();
                            s.u();
                            if flag & 1 != 0 {
                                s.u();
                            }
                            ImportKind::Table
                        }
                        2 => {
                            let flag = s.u();
                            let min = s.u();
                            let max = (flag & 1 != 0).then(|| s.u());
                            ImportKind::Memory { min, max }
                        }
                        3 => ImportKind::Global {
                            ty: s.byte(),
                            mutable: s.byte() == 1,
                        },
                        k => panic!("import kind {k}"),
                    };
                    m.imports.push(Import { module, name, kind });
                }
            }
            3 => m.funcs = (0..s.u()).map(|_| s.u() as u32).collect(),
            7 => {
                for _ in 0..s.u() {
                    let name = s.name();
                    let kind = s.byte();
                    m.exports.push((name, kind, s.u() as u32));
                }
            }
            10 => {
                for _ in 0..s.u() {
                    let size = s.u() as usize;
                    let body_end = s.at + size;
                    let locals = (0..s.u()).map(|_| (s.u() as u32, s.byte())).collect();
                    m.bodies.push(Body {
                        locals,
                        code: bytes[s.at..body_end].to_vec(),
                    });
                    s.at = body_end;
                }
            }
            0 => {}
            other => panic!("a section the encoder never writes: {other}"),
        }
        assert_eq!(s.at, end, "section {id} not consumed exactly");
        r.at = end;
    }
    m
}

/// A body's instructions, checking that every `block`, `loop` and `if` is closed by an `end` and
/// that the last `end` closes the function.
pub fn instrs(code: &[u8]) -> Vec<Instr> {
    let mut r = Rd { b: code, at: 0 };
    let mut out = Vec::new();
    let mut open = 1i32;
    while !r.done() {
        let op = u16::from(r.byte());
        let mut imms = Vec::new();
        let op = match op {
            0x02..=0x04 => {
                imms.push(i64::from(r.byte()));
                open += 1;
                op
            }
            0x0b => {
                open -= 1;
                assert!(open >= 0, "an end with nothing open");
                op
            }
            0x0c | 0x0d | 0x10 | 0x20..=0x24 => {
                imms.push(r.u() as i64);
                op
            }
            0x0e => {
                let n = r.u();
                imms.push(n as i64);
                for _ in 0..=n {
                    imms.push(r.u() as i64);
                }
                op
            }
            0x28..=0x3e => {
                imms.push(r.u() as i64);
                imms.push(r.u() as i64);
                op
            }
            0x41 | 0x42 => {
                imms.push(r.s());
                op
            }
            0x43 => {
                imms.push(i64::from(u32::from_le_bytes([r.byte(), r.byte(), r.byte(), r.byte()])));
                op
            }
            0x44 => {
                let bytes = [(); 8].map(|()| r.byte());
                imms.push(u64::from_le_bytes(bytes) as i64);
                op
            }
            0xfc => {
                let sub = r.u() as u16;
                match sub {
                    0..=7 => {}
                    10 => imms.extend([i64::from(r.byte()), i64::from(r.byte())]),
                    11 => imms.push(i64::from(r.byte())),
                    s => panic!("0xfc {s}"),
                }
                0xfc00 | sub
            }
            _ => op,
        };
        out.push(Instr { op, imms });
    }
    assert_eq!(open, 0, "blocks left open");
    out
}

/// The bytes an instruction list stands for: the inverse of [`instrs`].
pub fn bytes_of(is: &[Instr]) -> Vec<u8> {
    let mut o = Vec::new();
    for i in is {
        if i.op >= 0xfc00 {
            o.push(0xfc);
            leb::write_u(&mut o, u64::from(i.op & 0xff));
        } else {
            o.push(i.op as u8);
        }
        match i.op {
            0x02..=0x04 => o.push(i.imms[0] as u8),
            0x0c | 0x0d | 0x10 | 0x20..=0x24 | 0x0e | 0x28..=0x3e => {
                for v in &i.imms {
                    leb::write_u(&mut o, *v as u64);
                }
            }
            0x41 | 0x42 => leb::write_s(&mut o, i.imms[0]),
            0x43 => o.extend((i.imms[0] as u32).to_le_bytes()),
            0x44 => o.extend((i.imms[0] as u64).to_le_bytes()),
            0xfc0a | 0xfc0b => o.extend(i.imms.iter().map(|v| *v as u8)),
            _ => {}
        }
    }
    o
}
