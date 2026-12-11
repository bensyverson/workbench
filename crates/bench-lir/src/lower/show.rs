//! `show(x)` natively, as bench-ir's `print` gives it (`interp/prim.rs`): a scalar's own text, and
//! for a structure (only the `view` package's generic gestures print one) bench-rt's `Val::show`.
//! A structure is shown by a function per type, written once, that writes its parts' texts into one
//! growing buffer and makes the string once at the end (a copy of the whole text per part would be
//! quadratic in the parts); a type that holds itself calls its own function, so a value deeper than
//! the engine's frame ceiling is not shown by that engine (the compiled wasm engines rerun such a
//! run on the IR interpreter, whose show renders off a stack of pieces, and it does print). Showing
//! charges no cells.
//!
//! The two forms differ for the same value: alone, a string prints as itself and an `f32` as an
//! `f32`; inside a structure a string and a character are quoted, an `f32` prints as the `f64` it
//! widens to, and an enum member as `enum<n>`. An optional or a typed name's value alone prints its
//! payload as the interpreter's untyped value (an optional enum member prints its name, as
//! bench-eval's `print` does).

use super::emit::Emit;
use super::fx::{Fx, Vals};
use super::own::Ev;
use super::shape::{load, slots_of};
use super::str_fn::StrFn;
use super::{Lowerer, NotCompiled, R};
use crate::layout::{Layout, Shape};
use crate::lir::{BinKind, Callee, Const, FuncBuilder, FuncId, LocalId, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, FloatTy, IntTy, SrcSpan, Ty, TypeId};
use std::rc::Rc;

const I32: ScalarTy = ScalarTy::I32;
const I64: ScalarTy = ScalarTy::I64;
const F32: ScalarTy = ScalarTy::F32;
const F64: ScalarTy = ScalarTy::F64;

fn c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

/// Which text a scalar takes (bench-ir's `print` for a value alone, `Val::show` inside another).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// The whole of the value shown.
    Alone,
    /// The payload of an optional or a typed name's value, shown alone.
    Payload,
    /// A part of a structure.
    Inside,
}

/// A block's items: where they start, how far apart, their layout, and the parts each one shows
/// (a part's type, and its field of the item's layout when the item is an entry of two).
type Items = (u32, u32, Rc<Layout>, Vec<(TypeId, Option<usize>)>);

/// A text being built: one growing buffer holding the parts' bytes so far, and the code point
/// count a concatenation of the same pieces would have given (`str_cat` sums each piece's count).
/// `seal` makes the one string. The buffer is a counted block shaped like a string (its byte
/// length field holds its size less 12, as `dec`'s scratch blocks are), so the string heap's drop
/// frees it at the size it was made; its bytes sit at 12, and `cap` is its whole size.
struct Text {
    buf: LocalId,
    len: LocalId,
    cap: LocalId,
    cps: LocalId,
}

fn op(o: LocalId) -> Operand {
    Operand::Local(o)
}

impl Lowerer<'_> {
    /// The address of the constant string `s`, as an operand.
    fn lit(&mut self, s: &str, at: SrcSpan) -> R<Operand> {
        let addr = self
            .str_data(s)
            .ok_or_else(|| NotCompiled::new("constants image full", at))?;
        Ok(c(addr as i32))
    }

    fn call_str(&mut self, em: &mut Emit, f: FuncId, args: Vec<Operand>) -> Operand {
        let out = em.local(I32);
        em.emit(Stmt::Call {
            dsts: vec![out],
            callee: Callee::Func(f),
            args,
        });
        Operand::Local(out)
    }

    fn drop_text(&mut self, em: &mut Emit, s: Operand, at: SrcSpan) -> R<()> {
        let ty = self.str_type(at)?;
        let heap = self.heap_id(ty, at)?;
        em.emit(Stmt::Drop { value: s, heap });
        Ok(())
    }

    fn text(&mut self, em: &mut Emit, head: &str, at: SrcSpan) -> R<Text> {
        let t = Text {
            buf: em.local(I32),
            len: em.local(I32),
            cap: em.local(I32),
            cps: em.local(I32),
        };
        // A local starts at zero only at the function's entry, and a text made in a loop runs
        // again with the last one's leftovers (a freed buffer in `buf`), so each starts over.
        for l in [t.buf, t.len, t.cap, t.cps] {
            em.set(l, Op::Move(c(0)));
        }
        let first = self.lit(head, at)?;
        self.append(em, &t, first, at)?;
        Ok(t)
    }

    /// Adds the owned string `piece` (a literal is immortal, so its drop does nothing): its bytes
    /// into the buffer, growing it (doubling, never below what is needed plus the header) when
    /// they do not fit.
    fn append(&mut self, em: &mut Emit, t: &Text, piece: Operand, at: SrcSpan) -> R<()> {
        let plen = em.tmp(
            I32,
            Op::Load {
                mem: crate::lir::Mem::I32,
                addr: piece,
                offset: 4,
            },
        );
        let pcps = em.tmp(
            I32,
            Op::Load {
                mem: crate::lir::Mem::I32,
                addr: piece,
                offset: 8,
            },
        );
        let need = em.tmp(I32, Op::Bin(BinKind::Add, I32, op(t.len), plen));
        let want = em.tmp(I32, Op::Bin(BinKind::Add, I32, need, c(12)));
        let over = em.tmp(I32, Op::Bin(BinKind::GtU, I32, want, op(t.cap)));
        em.open();
        let doubled = em.tmp(I32, Op::Bin(BinKind::Mul, I32, op(t.cap), c(2)));
        let more = em.tmp(I32, Op::Bin(BinKind::GtU, I32, want, doubled));
        let newcap = em.tmp(
            I32,
            Op::Select {
                cond: more,
                a: want,
                b: doubled,
            },
        );
        let nb = em.local(I32);
        em.emit(Stmt::Alloc { dst: nb, size: newcap });
        // The header says the block is `newcap - 12` bytes long, so the string heap's drop frees
        // it at the size it was made.
        let hlen = em.tmp(I32, Op::Bin(BinKind::Sub, I32, newcap, c(12)));
        em.emit(Stmt::Store {
            mem: crate::lir::Mem::I32,
            addr: nb.into(),
            offset: 4,
            value: hlen,
        });
        // The copy is guarded: at the first grow the buffer is still null, and a `Copy` at a null
        // address is out of bounds even of no bytes.
        let has = em.tmp(I32, Op::Bin(BinKind::Ne, I32, op(t.len), c(0)));
        em.open();
        let to = em.tmp(I32, Op::Bin(BinKind::Add, I32, nb.into(), c(12)));
        let from = em.tmp(I32, Op::Bin(BinKind::Add, I32, op(t.buf), c(12)));
        em.emit(Stmt::Copy {
            dst: to,
            src: from,
            len: op(t.len),
        });
        let moved = em.close();
        em.emit(Stmt::If {
            cond: has,
            then: moved,
            els: None,
        });
        self.drop_text(em, op(t.buf), at)?;
        em.set(t.buf, Op::Move(op(nb)));
        em.set(t.cap, Op::Move(newcap));
        let then = em.close();
        em.emit(Stmt::If {
            cond: over,
            then,
            els: None,
        });
        let at12 = em.tmp(I32, Op::Bin(BinKind::Add, I32, op(t.buf), c(12)));
        let to = em.tmp(I32, Op::Bin(BinKind::Add, I32, at12, op(t.len)));
        let from = em.tmp(I32, Op::Bin(BinKind::Add, I32, piece, c(12)));
        em.emit(Stmt::Copy {
            dst: to,
            src: from,
            len: plen,
        });
        em.set(t.len, Op::Move(need));
        em.set(t.cps, Op::Bin(BinKind::Add, I32, op(t.cps), pcps));
        self.drop_text(em, piece, at)?;
        Ok(())
    }

    /// The text so far as one owned string: a block of `len + 12` with the pieces' bytes at 12
    /// and, as `str_cat` would have left them, the summed code point counts.
    fn seal(&mut self, em: &mut Emit, t: &Text, at: SrcSpan) -> R<Operand> {
        let size = em.tmp(I32, Op::Bin(BinKind::Add, I32, op(t.len), c(12)));
        let out = em.local(I32);
        em.emit(Stmt::Alloc { dst: out, size });
        em.emit(Stmt::Store {
            mem: crate::lir::Mem::I32,
            addr: out.into(),
            offset: 4,
            value: op(t.len),
        });
        em.emit(Stmt::Store {
            mem: crate::lir::Mem::I32,
            addr: out.into(),
            offset: 8,
            value: op(t.cps),
        });
        let to = em.tmp(I32, Op::Bin(BinKind::Add, I32, out.into(), c(12)));
        let from = em.tmp(I32, Op::Bin(BinKind::Add, I32, op(t.buf), c(12)));
        em.emit(Stmt::Copy {
            dst: to,
            src: from,
            len: op(t.len),
        });
        self.drop_text(em, op(t.buf), at)?;
        Ok(Operand::Local(out))
    }

    fn append_lit(&mut self, em: &mut Emit, t: &Text, s: &str, at: SrcSpan) -> R<()> {
        let piece = self.lit(s, at)?;
        self.append(em, t, piece, at)
    }

    /// The shortest text of the float `v`.
    fn float_piece(&mut self, em: &mut Emit, v: Operand, single: bool, at: SrcSpan) -> R<Operand> {
        let from = if single { F32 } else { F64 };
        let raw = em.tmp(if single { I32 } else { I64 }, Op::Reinterpret { from, a: v });
        let bits = if single {
            em.tmp(
                I64,
                Op::Convert {
                    from: I32,
                    to: I64,
                    signed: false,
                    a: raw,
                },
            )
        } else {
            raw
        };
        let size = super::dec::SCRATCH_BYTES as i32 * 3;
        let sc = em.local(I32);
        em.emit(Stmt::Alloc { dst: sc, size: c(size) });
        let sc = Operand::Local(sc);
        for (offset, value) in [(4, size - 12), (8, 0)] {
            em.emit(Stmt::Store {
                mem: crate::lir::Mem::I32,
                addr: sc,
                offset,
                value: c(value),
            });
        }
        let f = self.str_fn(StrFn::ShowFloat);
        let out = self.call_str(em, f, vec![bits, c(i32::from(single)), sc]);
        self.drop_text(em, sc, at)?;
        Ok(out)
    }

    fn int_piece(&mut self, em: &mut Emit, v: Operand, wide: bool, signed: bool) -> Operand {
        let f = self.str_fn(if wide { StrFn::IntShow64 } else { StrFn::IntShow });
        self.call_str(em, f, vec![v, c(i32::from(signed))])
    }

    fn name_piece(&mut self, em: &mut Emit, v: Operand, names: &[String], at: SrcSpan) -> R<Operand> {
        let out = em.local(I32);
        for (i, name) in names.iter().enumerate() {
            let s = self.lit(name, at)?;
            let hit = em.tmp(I32, Op::Bin(BinKind::Eq, I32, v, c(i as i32)));
            em.open();
            em.set(out, Op::Move(s));
            let then = em.close();
            em.emit(Stmt::If {
                cond: hit,
                then,
                els: None,
            });
        }
        Ok(Operand::Local(out))
    }

    /// The text of the value `vals` of type `ty` at `place`, owned.
    fn shown(&mut self, em: &mut Emit, ty: TypeId, vals: &[Operand], place: Place, at: SrcSpan) -> R<Operand> {
        let ir = self.ir;
        let Some(t) = ir.types.get(ty) else {
            return Err(NotCompiled::new("show of a missing type", at));
        };
        let inside = place == Place::Inside;
        Ok(match t {
            Ty::Int(k) => {
                // Alone, a `u32` and a `u64` read unsigned; elsewhere the stored `i64` prints.
                let signed = match place {
                    Place::Alone => !matches!(k, IntTy::U32 | IntTy::U64),
                    _ => !matches!(k, IntTy::U32),
                };
                self.int_piece(em, vals[0], k.bits() == 64, signed)
            }
            Ty::Float(f) => {
                let single = matches!(f, FloatTy::F32);
                if single && place != Place::Alone {
                    let wide = em.tmp(
                        F64,
                        Op::Convert {
                            from: F32,
                            to: F64,
                            signed: false,
                            a: vals[0],
                        },
                    );
                    self.float_piece(em, wide, false, at)?
                } else {
                    self.float_piece(em, vals[0], single, at)?
                }
            }
            Ty::Bool => self.name_piece(em, vals[0], &["false".to_string(), "true".to_string()], at)?,
            Ty::Str if inside => self.quoted(em, "\"", vals[0], at)?,
            Ty::Str => {
                em.emit(Stmt::Dup(vals[0]));
                vals[0]
            }
            Ty::Char => {
                let f = self.str_fn(StrFn::CharStr);
                let s = self.call_str(em, f, vec![vals[0]]);
                if !inside {
                    return Ok(s);
                }
                let q = self.quoted(em, "'", s, at)?;
                self.drop_text(em, s, at)?;
                q
            }
            Ty::Enum { members, .. } => match place {
                Place::Alone => self.name_piece(em, vals[0], members, at)?,
                Place::Payload => self.lit("", at)?,
                Place::Inside => {
                    let text = self.text(em, "enum", at)?;
                    let n = self.int_piece(em, vals[0], false, false);
                    self.append(em, &text, n, at)?;
                    self.seal(em, &text, at)?
                }
            },
            Ty::Opt(inner) => {
                let inner = *inner;
                // An optional enum shown alone prints its member, as bench-eval's `print` does;
                // the payload's "" is for nothing else to land on.
                let place = match (inside, ir.types.get(inner)) {
                    (true, _) => Place::Inside,
                    (false, Some(Ty::Enum { .. })) => Place::Alone,
                    (false, _) => Place::Payload,
                };
                let out = em.local(I32);
                em.open();
                let some = self.shown(em, inner, &vals[1..], place, at)?;
                em.set(out, Op::Move(some));
                let then = em.close();
                let word = self.lit("none", at)?;
                em.open();
                em.set(out, Op::Move(word));
                let els = em.close();
                em.emit(Stmt::If {
                    cond: vals[0],
                    then,
                    els: Some(els),
                });
                Operand::Local(out)
            }
            t if t.is_name_value() => {
                let lay = self.lay(ty, at)?;
                let (Shape::Union { cases, .. }, Ty::Union { cases: tys, .. }) = (&lay.shape, t) else {
                    return Err(NotCompiled::new("show of a name value", at));
                };
                let place = if inside { Place::Inside } else { Place::Payload };
                let out = em.local(I32);
                for (k, (shapes, case)) in cases.iter().zip(tys).enumerate() {
                    let (Some(shape), Some(field)) = (shapes.first(), case.fields.first()) else {
                        continue;
                    };
                    let part: Vals = slots_of(shape).into_iter().map(|s| vals[s as usize]).collect();
                    let hit = em.tmp(I32, Op::Bin(BinKind::Eq, I32, vals[0], c(k as i32)));
                    em.open();
                    let text = self.shown(em, field.ty, &part, place, at)?;
                    em.set(out, Op::Move(text));
                    let then = em.close();
                    em.emit(Stmt::If {
                        cond: hit,
                        then,
                        els: None,
                    });
                }
                Operand::Local(out)
            }
            _ => {
                let f = self.show_fn(ty, at)?;
                self.call_str(em, f, vals.to_vec())
            }
        })
    }

    fn quoted(&mut self, em: &mut Emit, q: &str, s: Operand, at: SrcSpan) -> R<Operand> {
        let text = self.text(em, q, at)?;
        // `append` drops what it is given, and `s` is its owner's.
        em.emit(Stmt::Dup(s));
        self.append(em, &text, s, at)?;
        self.append_lit(em, &text, q, at)?;
        self.seal(em, &text, at)
    }

    /// `open`, each part's text inside a structure with `, ` between, then `close`.
    fn show_parts(
        &mut self,
        em: &mut Emit,
        open: &str,
        close: &str,
        parts: &[(TypeId, Vals)],
        at: SrcSpan,
    ) -> R<Operand> {
        let text = self.text(em, open, at)?;
        for (i, (ty, vals)) in parts.iter().enumerate() {
            if i > 0 {
                self.append_lit(em, &text, ", ", at)?;
            }
            let piece = self.shown(em, *ty, vals, Place::Inside, at)?;
            self.append(em, &text, piece, at)?;
        }
        self.append_lit(em, &text, close, at)?;
        self.seal(em, &text, at)
    }

    /// `show$<ty>(slots) -> s`: the text of a structure, written once per type.
    fn show_fn(&mut self, ty: TypeId, at: SrcSpan) -> R<FuncId> {
        if let Some(f) = self.show_fns.get(&ty) {
            return Ok(*f);
        }
        let lay = self.lay(ty, at)?;
        // The id is taken first, so a type that holds itself calls this function.
        let id = self
            .out
            .add_func(FuncBuilder::new("show", &lay.flat, &[I32], false).finish());
        self.show_fns.insert(ty, id);
        let mut em = Emit::new(&format!("show#{}", ty.0), &lay.flat, &[I32]);
        let params: Vals = (0..lay.flat.len() as u32).map(|i| Operand::Local(LocalId(i))).collect();
        let out = self.show_body(&mut em, ty, &lay, &params, at)?;
        em.emit(Stmt::Return(vec![out]));
        let mut f = em.finish();
        f.status = false;
        self.out.funcs[id.0 as usize] = f;
        Ok(id)
    }

    fn show_body(
        &mut self,
        em: &mut Emit,
        ty: TypeId,
        lay: &Rc<Layout>,
        params: &[Operand],
        at: SrcSpan,
    ) -> R<Operand> {
        let ir = self.ir;
        let Some(t) = ir.types.get(ty) else {
            return Err(NotCompiled::new("show of a missing type", at));
        };
        // A boxed value's contents are loaded from its box; any other's slots are the parameters.
        let (lay, vals): (Rc<Layout>, Vals) = if self.is_boxed_ty(ty) {
            let cl = self.box_layout(ty, at)?;
            let dst = em.locals_of(&cl.flat);
            load(em, &cl.shape, &dst, params[0], super::boxed::contents_at(&cl));
            (cl, dst.into_iter().map(Operand::Local).collect())
        } else {
            (lay.clone(), params.to_vec())
        };
        let part = |shape: &Shape| -> Vals { slots_of(shape).into_iter().map(|s| vals[s as usize]).collect() };
        Ok(match (t, &lay.shape) {
            (Ty::Unit, _) => self.lit("()", at)?,
            (Ty::Vec(v), Shape::Fields(shapes)) => {
                let single = matches!(v.of, FloatTy::F32);
                let head = format!("vec{}{}(", v.n, if single { "f" } else { "" });
                let text = self.text(em, &head, at)?;
                for (i, s) in shapes.iter().take(v.n as usize).enumerate() {
                    if i > 0 {
                        self.append_lit(em, &text, ", ", at)?;
                    }
                    let x = part(s)[0];
                    let piece = self.float_piece(em, x, single, at)?;
                    self.append(em, &text, piece, at)?;
                }
                self.append_lit(em, &text, ")", at)?;
                self.seal(em, &text, at)?
            }
            (Ty::Tuple(tys), Shape::Fields(shapes)) => {
                let parts: Vec<(TypeId, Vals)> = tys.iter().zip(shapes).map(|(t, s)| (*t, part(s))).collect();
                self.show_parts(em, "(", ")", &parts, at)?
            }
            // A `Param` record's reference slot comes after its fields, so the zip leaves it out.
            (Ty::Record { fields, .. }, Shape::Fields(shapes)) => {
                let parts: Vec<(TypeId, Vals)> = fields.iter().zip(shapes).map(|(f, s)| (f.ty, part(s))).collect();
                self.show_parts(em, "{", "}", &parts, at)?
            }
            (Ty::Union { cases, .. }, Shape::Union { cases: shapes, .. }) => {
                let out = em.local(I32);
                for (k, (case, ps)) in cases.iter().zip(shapes).enumerate() {
                    let parts: Vec<(TypeId, Vals)> = case.fields.iter().zip(ps).map(|(f, s)| (f.ty, part(s))).collect();
                    let hit = em.tmp(I32, Op::Bin(BinKind::Eq, I32, vals[0], c(k as i32)));
                    em.open();
                    let text = self.show_parts(em, &format!("case{k}("), ")", &parts, at)?;
                    em.set(out, Op::Move(text));
                    let then = em.close();
                    em.emit(Stmt::If {
                        cond: hit,
                        then,
                        els: None,
                    });
                }
                Operand::Local(out)
            }
            (Ty::List { .. } | Ty::Bytes | Ty::Map { .. } | Ty::Set { .. }, _) => {
                self.show_items(em, ty, vals[0], at)?
            }
            _ => return Err(NotCompiled::new("show of a value with no text", at)),
        })
    }

    /// A list, `Bytes`, map or set: its items (a map's entries as `k: v`) with `, ` between.
    fn show_items(&mut self, em: &mut Emit, ty: TypeId, block: Operand, at: SrcSpan) -> R<Operand> {
        let ir = self.ir;
        let (open, close) = match ir.types.get(ty) {
            Some(Ty::Set { .. }) => ("Set(", ")"),
            _ => ("[", "]"),
        };
        let (items_at, stride, item, parts): Items = match ir.types.get(ty) {
            Some(Ty::List { elem, .. }) => {
                let l = self.lay(*elem, at)?;
                (crate::layout::align_up(12, l.align), l.size, l, vec![(*elem, None)])
            }
            Some(Ty::Map { key, val, .. }) => {
                let (key, value) = (*key, *val);
                let m = self.map_info(ty, at)?;
                (
                    m.items_at,
                    m.stride,
                    m.entry.clone(),
                    vec![(key, Some(0)), (value, Some(1))],
                )
            }
            Some(Ty::Set { elem }) => {
                let elem = *elem;
                let m = self.map_info(ty, at)?;
                (m.items_at, m.stride, m.entry.clone(), vec![(elem, None)])
            }
            _ => {
                let l = Rc::new(crate::layout::byte_layout());
                // A `Bytes`' item is a `u8`: its number, which no type table entry is needed for.
                (12, 1, l, Vec::new())
            }
        };
        let len = em.tmp(
            I32,
            Op::Load {
                mem: crate::lir::Mem::I32,
                addr: block,
                offset: 4,
            },
        );
        let text = self.text(em, open, at)?;
        let i = em.local(I32);
        em.set(i, Op::Move(c(0)));
        let iv = Operand::Local(i);
        let (brk, top) = (em.label(), em.label());
        em.open();
        em.open();
        let done = em.tmp(I32, Op::Bin(BinKind::GeU, I32, iv, len));
        em.emit(Stmt::BrIf { cond: done, label: brk });
        let later = em.tmp(I32, Op::Bin(BinKind::Ne, I32, iv, c(0)));
        em.open();
        self.append_lit(em, &text, ", ", at)?;
        let then = em.close();
        em.emit(Stmt::If {
            cond: later,
            then,
            els: None,
        });
        let off = em.tmp(I32, Op::Bin(BinKind::Mul, I32, iv, c(stride as i32)));
        let addr = em.tmp(I32, Op::Bin(BinKind::Add, I32, block, off));
        let dst = em.locals_of(&item.flat);
        load(em, &item.shape, &dst, addr, items_at);
        let vals: Vals = dst.into_iter().map(Operand::Local).collect();
        if parts.is_empty() {
            let piece = self.int_piece(em, vals[0], false, false);
            self.append(em, &text, piece, at)?;
        }
        for (n, (pty, field)) in parts.iter().enumerate() {
            let mine: Vals = match (field, &item.shape) {
                (Some(k), Shape::Fields(shapes)) => {
                    slots_of(&shapes[*k]).into_iter().map(|s| vals[s as usize]).collect()
                }
                _ => vals.clone(),
            };
            if n > 0 {
                self.append_lit(em, &text, ": ", at)?;
            }
            let piece = self.shown(em, *pty, &mine, Place::Inside, at)?;
            self.append(em, &text, piece, at)?;
        }
        em.set(i, Op::Bin(BinKind::Add, I32, iv, c(1)));
        em.emit(Stmt::Br(top));
        let body = em.close();
        em.emit(Stmt::Loop { label: top, body });
        let outer = em.close();
        em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
        self.append_lit(em, &text, close, at)?;
        self.seal(em, &text, at)
    }
}

impl Fx<'_, '_> {
    /// `show(x)` of any value the checker lets one print.
    pub fn show_value(&mut self, arg: ExprId, ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        // A string alone is itself.
        if matches!(self.lw.ir.types.get(ty), Some(Ty::Str)) {
            return Ok(ev);
        }
        let at = self.at(span);
        let out = self.lw.shown(&mut self.em, ty, &ev.vals, Place::Alone, at)?;
        self.release(&ev, ty, span)?;
        Ok(Ev::owned(vec![out]))
    }
}
