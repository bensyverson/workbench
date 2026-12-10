//! The host's blob reads (`[host.blob-read]`), `hostBlobRead` and `hostBlobText`, over the two
//! platform functions a host provides: [`RT_BLOB_SIZE`] and [`RT_BLOB_COPY`]. The window's
//! bounds, the byte-order mark, the UTF-8 check and the cells are decided here, as bench-rt's
//! `blob_call` decides them. A hash no blob has is an internal error (the run halts with no trap
//! record), as bench-rt's is.

use super::R;
use super::equal::c32;
use super::fx::Fx;
use super::own::Ev;
use super::str_fn::StrFn;
use crate::lir::{BinKind, Callee, Const, ImportId, Op, Operand, RT_BLOB_COPY, RT_BLOB_SIZE, ScalarTy, Stmt, UnKind};
use bench_ir::{ExprId, SrcSpan, TypeId};
use bench_rt::TrapKind;

const I32: ScalarTy = ScalarTy::I32;
const I64: ScalarTy = ScalarTy::I64;

fn c64(n: i64) -> Operand {
    Operand::Const(Const::I64(n))
}

impl Fx<'_, '_> {
    fn blob_import(&mut self, name: &str, params: usize, results: usize) -> ImportId {
        self.lw.platform(name, &vec![I32; params], &vec![I32; results])
    }

    /// The hash's bytes (address and length) and the blob's size; the run halts when there is no
    /// such blob.
    fn blob_size(&mut self, hash: Operand) -> (Operand, Operand, Operand) {
        let at = self.bin32(BinKind::Add, hash, c32(12));
        let len = self.load_u32(hash, 4);
        let f = self.blob_import(RT_BLOB_SIZE, 2, 1);
        let size = self.em.local(I32);
        self.em.emit(Stmt::Call {
            dsts: vec![size],
            callee: Callee::Import(f),
            args: vec![at, len],
        });
        let size = Operand::Local(size);
        let missing = self.bin32(BinKind::LtS, size, c32(0));
        self.em.open();
        self.em.emit(Stmt::Halt);
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: missing,
            then,
            els: None,
        });
        (at, len, size)
    }

    /// A `Bytes` block of `n` bytes, its bytes unwritten, and where they start.
    fn byte_block(&mut self, n: Operand) -> (Operand, Operand) {
        let size = self.bin32(BinKind::Add, n, c32(12));
        let out = self.em.local(I32);
        self.em.emit(Stmt::Alloc { dst: out, size });
        let q = Operand::Local(out);
        self.store_u32(q, 4, n);
        self.store_u32(q, 8, n);
        let items = self.bin32(BinKind::Add, q, c32(12));
        (q, items)
    }

    fn blob_copy(&mut self, at: Operand, len: Operand, from: Operand, dst: Operand, n: Operand) {
        let f = self.blob_import(RT_BLOB_COPY, 5, 0);
        self.em.emit(Stmt::Call {
            dsts: Vec::new(),
            callee: Callee::Import(f),
            args: vec![at, len, from, dst, n],
        });
    }

    /// `hostBlobRead(hash, from, count)`: guarded and charged for what the window takes of the
    /// blob from `max(from, 0)`; a negative `from` reads nothing.
    pub fn host_blob_read(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (hash, from, count) = (evs[0].vals[0], evs[1].vals[0], evs[2].vals[0]);
        let (at, len, size) = self.blob_size(hash);
        let floor = |fx: &mut Self, v: Operand| {
            let negative = fx.em.tmp(I32, Op::Bin(BinKind::LtS, I64, v, c64(0)));
            fx.em.tmp(
                I64,
                Op::Select {
                    cond: negative,
                    a: c64(0),
                    b: v,
                },
            )
        };
        let (from0, count0) = (floor(self, from), floor(self, count));
        let wide = self.ext(size, false);
        let left = self.em.tmp(I64, Op::Bin(BinKind::Sub, I64, wide, from0));
        let left = floor(self, left);
        let under = self.em.tmp(I32, Op::Bin(BinKind::LtS, I64, left, count0));
        let take = self.em.tmp(
            I64,
            Op::Select {
                cond: under,
                a: left,
                b: count0,
            },
        );
        let take = self.em.tmp(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: false,
                a: take,
            },
        );
        let cells = self.bytes_cells(take);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Reserve { n: cells, site });
        self.em.emit(Stmt::Charge { n: cells, site });
        // A negative `from` has no window, though what it would have taken was charged.
        let negative = self.em.tmp(I32, Op::Bin(BinKind::LtS, I64, from, c64(0)));
        let n = self.em.tmp(
            I32,
            Op::Select {
                cond: negative,
                a: c32(0),
                b: take,
            },
        );
        let (q, items) = self.byte_block(n);
        // `from` is inside the blob whenever there is something to copy.
        let from32 = self.em.tmp(
            I32,
            Op::Convert {
                from: I64,
                to: I32,
                signed: false,
                a: from0,
            },
        );
        self.blob_copy(at, len, from32, items, n);
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        Ok(Ev::owned(vec![q]))
    }

    /// `hostBlobText(hash)`: the blob as UTF-8 text without a leading byte-order mark, charged by
    /// its code points, or `none` when it is not UTF-8.
    pub fn host_blob_text(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let (at, len, size) = self.blob_size(evs[0].vals[0]);
        // The first three bytes, to see a byte-order mark.
        let few = self.bin32(BinKind::LtU, size, c32(3));
        let head_len = self.em.tmp(
            I32,
            Op::Select {
                cond: few,
                a: size,
                b: c32(3),
            },
        );
        let (head, head_at) = self.byte_block(c32(3));
        self.blob_copy(at, len, c32(0), head_at, head_len);
        let mut mark = self.bin32(BinKind::Eq, head_len, c32(3));
        for (i, byte) in [0xEF, 0xBB, 0xBF].into_iter().enumerate() {
            let x = self.em.tmp(
                I32,
                Op::Load {
                    mem: crate::lir::Mem::I8U,
                    addr: head_at,
                    offset: i as u32,
                },
            );
            let same = self.bin32(BinKind::Eq, x, c32(byte));
            mark = self.bin32(BinKind::And, mark, same);
        }
        // The blocks are shaped like strings, so a string's drop frees them.
        self.drop_str(head, span)?;
        let skip = self.bin32(BinKind::Mul, mark, c32(3));
        let n = self.bin32(BinKind::Sub, size, skip);
        let (body, body_at) = self.byte_block(n);
        self.blob_copy(at, len, skip, body_at, n);
        let out = self.str_call(StrFn::FromUtf8, vec![body]);
        self.drop_str(body, span)?;
        let found = self.bin32(BinKind::Ne, out, c32(0));
        self.em.open();
        let points = self.load_u32(out, 8);
        let site = self.site(&[TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n: points, site });
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: found,
            then,
            els: None,
        });
        for (ev, t) in evs.iter().zip(tys) {
            self.release(ev, *t, span)?;
        }
        let _ = UnKind::Eqz;
        Ok(Ev::owned(vec![found, out]))
    }
}
