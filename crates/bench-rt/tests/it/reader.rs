//! The canonical encoder reads a value through `ValueReader`: the bytes are defined once, so a
//! reader over another holder of a value (a compiled program's memory) gives the same bytes.
//! `tests/it/encodings.rs` pins the bytes (goldens, the state hash, a digest of 3000 generated
//! values taken before the encoder read through a trait); these tests hold the trait to them.

use crate::common;

use bench_check::DeclRef;
use bench_rt::Val;
use bench_rt::binary::{Dynamic, Shape, ValReader, ValueReader, encode, encode_with, state_hash, state_hash_with};
use common::{Gen, PROBES, TYPES, checked, param_ty};
use std::borrow::Cow;
use std::cell::Cell;

#[test]
fn the_val_reader_gives_the_same_bytes_and_hash_as_the_entry_points() {
    let c = checked(TYPES);
    for probe in PROBES {
        let ty = param_ty(&c, probe);
        for seed in 0..100 {
            let v = Gen::new(&c, seed).value(ty, 0);
            let old = encode(&c, ty, &v).unwrap();
            assert_eq!(
                encode_with(&c, ty, &ValReader::new(), &v).unwrap(),
                old,
                "{probe} #{seed}"
            );
            assert_eq!(
                state_hash_with(&c, ty, &ValReader::new(), &v).unwrap(),
                state_hash(&c, ty, &v).unwrap(),
                "{probe} #{seed}"
            );
        }
    }
}

/// A reader that answers through another and counts what it was asked: the encoder reads values
/// only through the trait.
struct Counting<'r, R> {
    inner: &'r R,
    asked: Cell<usize>,
}

impl<R: ValueReader> ValueReader for Counting<'_, R> {
    type Item = R::Item;
    fn describe(&self, v: R::Item) -> String {
        self.inner.describe(v)
    }
    fn unit(&self, v: R::Item) -> Option<()> {
        self.asked.set(self.asked.get() + 1);
        self.inner.unit(v)
    }
    fn optional(&self, v: R::Item) -> Option<Option<R::Item>> {
        self.asked.set(self.asked.get() + 1);
        self.inner.optional(v)
    }
    fn int(&self, v: R::Item) -> Option<i64> {
        self.asked.set(self.asked.get() + 1);
        self.inner.int(v)
    }
    fn float(&self, v: R::Item) -> Option<f64> {
        self.asked.set(self.asked.get() + 1);
        self.inner.float(v)
    }
    fn bool(&self, v: R::Item) -> Option<bool> {
        self.asked.set(self.asked.get() + 1);
        self.inner.bool(v)
    }
    fn char(&self, v: R::Item) -> Option<char> {
        self.asked.set(self.asked.get() + 1);
        self.inner.char(v)
    }
    fn string(&self, v: R::Item) -> Option<Cow<'_, str>> {
        self.asked.set(self.asked.get() + 1);
        self.inner.string(v)
    }
    fn bytes(&self, v: R::Item) -> Option<Cow<'_, [u8]>> {
        self.asked.set(self.asked.get() + 1);
        self.inner.bytes(v)
    }
    fn vec(&self, v: R::Item, n: u8) -> Option<[f64; 4]> {
        self.asked.set(self.asked.get() + 1);
        self.inner.vec(v, n)
    }
    fn vecf(&self, v: R::Item, n: u8) -> Option<[f64; 4]> {
        self.asked.set(self.asked.get() + 1);
        self.inner.vecf(v, n)
    }
    fn len(&self, v: R::Item, shape: Shape) -> Option<usize> {
        self.asked.set(self.asked.get() + 1);
        self.inner.len(v, shape)
    }
    fn item(&self, v: R::Item, shape: Shape, i: usize) -> R::Item {
        self.asked.set(self.asked.get() + 1);
        self.inner.item(v, shape, i)
    }
    fn entry(&self, v: R::Item, i: usize) -> (R::Item, R::Item) {
        self.asked.set(self.asked.get() + 1);
        self.inner.entry(v, i)
    }
    fn record(&self, v: R::Item, decl: DeclRef) -> Option<usize> {
        self.asked.set(self.asked.get() + 1);
        self.inner.record(v, decl)
    }
    fn field(&self, v: R::Item, i: usize) -> R::Item {
        self.asked.set(self.asked.get() + 1);
        self.inner.field(v, i)
    }
    fn enum_member(&self, v: R::Item, decl: DeclRef) -> Option<u32> {
        self.asked.set(self.asked.get() + 1);
        self.inner.enum_member(v, decl)
    }
    fn case(&self, v: R::Item, decl: DeclRef) -> Option<(u32, usize)> {
        self.asked.set(self.asked.get() + 1);
        self.inner.case(v, decl)
    }
    fn dynamic(&self, v: R::Item) -> Option<Dynamic<'_>> {
        self.asked.set(self.asked.get() + 1);
        self.inner.dynamic(v)
    }
}

#[test]
fn the_encoder_reads_a_value_only_through_its_reader() {
    let c = checked(TYPES);
    let base = ValReader::new();
    for probe in PROBES {
        let ty = param_ty(&c, probe);
        let v = Gen::new(&c, 11).value(ty, 0);
        let reader = Counting {
            inner: &base,
            asked: Cell::new(0),
        };
        let bytes = encode_with(&c, ty, &reader, &v).unwrap();
        assert_eq!(bytes, encode(&c, ty, &v).unwrap(), "{probe}");
        assert!(reader.asked.get() > 0, "{probe}: the reader was never asked");
    }
}

#[test]
fn a_reader_that_says_no_makes_the_encoder_refuse_the_value() {
    let c = checked(TYPES);
    let int = param_ty(&c, "probeInt");
    let e = encode_with(&c, int, &ValReader::new(), &Val::str("x")).unwrap_err();
    assert!(e.contains("is not a"), "{e}");
    let list = param_ty(&c, "probeOpt");
    assert!(encode_with(&c, list, &ValReader::new(), &Val::Int(1)).is_err());
}
