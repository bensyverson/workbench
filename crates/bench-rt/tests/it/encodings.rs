//! The two encodings of a value, from its type: the canonical binary form (whose sha256 is the
//! state hash) and the JSON form. Round trips over generated values of every kind, goldens that
//! pin the binary format, and the refusals.

use crate::common;

use bench_check::{Checked, TyId};
use bench_rt::binary::{decode, encode, state_hash};
use bench_rt::json::{json_to_val, val_to_json};
use bench_rt::{Key, Rec, Val, same_value_zero};
use common::{Gen, PROBES, TYPES, checked, param_ty};
use std::rc::Rc;
use wb_base::{OrderedMap, Value, canonical, parse};

fn no_defaults(_: bench_check::DeclRef, _: bench_syntax::ast::ExprId) -> Result<Val, String> {
    Err("no defaults in this test".into())
}

fn from_json(ck: &Checked, ty: TyId, j: &Value) -> Result<Val, String> {
    json_to_val(ck, ty, j, &mut no_defaults)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn binary_round_trips_every_type_over_generated_values() {
    let c = checked(TYPES);
    for probe in PROBES {
        let ty = param_ty(&c, probe);
        for seed in 0..300 {
            let v = Gen::new(&c, seed).value(ty, 0);
            let bytes = encode(&c, ty, &v).unwrap_or_else(|e| panic!("{probe} #{seed}: {e}"));
            let back = decode(&c, ty, &bytes).unwrap_or_else(|e| panic!("{probe} #{seed}: {e}\n{}", v.show()));
            assert!(
                same_value_zero(&v, &back),
                "{probe} #{seed}: {} vs {}",
                v.show(),
                back.show()
            );
            // `-0` and every bit of a number survive: the bytes are one encoding per value.
            assert_eq!(encode(&c, ty, &back).unwrap(), bytes, "{probe} #{seed}");
        }
    }
}

#[test]
fn json_round_trips_every_type_over_generated_values_through_text() {
    let c = checked(TYPES);
    for probe in PROBES {
        let ty = param_ty(&c, probe);
        for seed in 0..300 {
            let v = Gen::new(&c, seed).value(ty, 0);
            let text = canonical(&val_to_json(&c, ty, &v).unwrap_or_else(|e| panic!("{probe} #{seed}: {e}")));
            let back =
                from_json(&c, ty, &parse(&text).unwrap()).unwrap_or_else(|e| panic!("{probe} #{seed}: {e}\n{text}"));
            // Compared by their binary form, which keeps `-0`, map order and every float bit.
            assert_eq!(
                encode(&c, ty, &back).unwrap(),
                encode(&c, ty, &v).unwrap(),
                "{probe} #{seed}: {text}"
            );
        }
    }
}

#[test]
fn binary_then_json_then_binary_is_the_identity() {
    let c = checked(TYPES);
    for probe in PROBES {
        let ty = param_ty(&c, probe);
        for seed in 1000..1100 {
            let bytes = encode(&c, ty, &Gen::new(&c, seed).value(ty, 0)).unwrap();
            let v = decode(&c, ty, &bytes).unwrap();
            let again = from_json(&c, ty, &val_to_json(&c, ty, &v).unwrap()).unwrap();
            assert_eq!(encode(&c, ty, &again).unwrap(), bytes, "{probe} #{seed}");
        }
    }
}

#[test]
fn every_nan_has_one_encoding_and_one_hash_and_minus_zero_is_kept() {
    let c = checked(TYPES);
    let ty = param_ty(&c, "probeF");
    let list = |xs: &[f64]| Val::list(xs.iter().map(|x| Val::F64(*x)).collect());
    let nans = [
        f64::NAN,
        f64::from_bits(0x7ff8_0000_0000_0001),
        f64::from_bits(0xfff8_0000_0000_0000),
        f64::from_bits(0x7ff0_0000_0000_0001),
    ];
    let first = state_hash(&c, ty, &list(&[nans[0]])).unwrap();
    for n in nans {
        assert_eq!(state_hash(&c, ty, &list(&[n])).unwrap(), first, "{:x}", n.to_bits());
    }
    assert_ne!(
        state_hash(&c, ty, &list(&[-0.0])).unwrap(),
        state_hash(&c, ty, &list(&[0.0])).unwrap()
    );
    // And an `f32` NaN.
    let t32 = param_ty(&c, "probeF32");
    let a = state_hash(&c, t32, &Val::F64(f64::NAN)).unwrap();
    let b = state_hash(&c, t32, &Val::F64(f64::from_bits(0x7ff8_0000_0000_0001))).unwrap();
    assert_eq!(a, b);
}

#[test]
fn map_entries_are_in_insertion_order_in_both_forms() {
    let c = checked("fn probe(x: [String: int]) -> [String: int] { return x }");
    let ty = param_ty(&c, "probe");
    let map = |keys: &[&str]| {
        let mut m: OrderedMap<Key, Val> = OrderedMap::new();
        for (i, k) in keys.iter().enumerate() {
            m.insert(Key(Val::str(k)), Val::Int(i as i64));
        }
        Val::Map(Rc::new(m))
    };
    let (ba, ab) = (map(&["b", "a"]), map(&["a", "b"]));
    assert_ne!(encode(&c, ty, &ba).unwrap(), encode(&c, ty, &ab).unwrap());
    assert_eq!(canonical(&val_to_json(&c, ty, &ba).unwrap()), r#"[["b",0],["a",1]]"#);
}

/// The format, byte for byte. A change here is a change of `VERSION`.
#[test]
fn binary_goldens_pin_the_format() {
    let c = checked(TYPES);
    // "BNV", version 2 | one entry: int, width int | payload: 5 as four little-endian bytes.
    let int = param_ty(&c, "probeInt");
    assert_eq!(
        hex(&encode(&c, int, &Val::Int(5)).unwrap()),
        "424e5602010100".to_string() + "05000000"
    );
    // A list of f64: two entries (list of entry 1, no max; f64) | length 2, -0 then the one quiet NaN.
    let f = param_ty(&c, "probeF");
    let v = Val::list(vec![Val::F64(-0.0), Val::F64(f64::from_bits(0x7ff8_0000_0000_0001))]);
    assert_eq!(
        hex(&encode(&c, f, &v).unwrap()),
        "424e560202080100".to_string() + "0200" + "02" + "0000000000000080" + "000000000000f87f"
    );
    // A list of optionals, `[int?]`: entries list, optional, int | none, then a present 258.
    let o = param_ty(&c, "probeOpt");
    let v = Val::list(vec![Val::None, Val::Int(258)]);
    assert_eq!(
        hex(&encode(&c, o, &v).unwrap()),
        "424e560203".to_string() + "080100" + "0c02" + "0100" + "02" + "00" + "01" + "02010000"
    );
    // A record with an enum, a string and an optional: the header names the type's parts.
    let e = param_ty(&c, "probeEvent");
    let ev = Val::Record(Rc::new(Rec {
        decl: match c.types.kind(e) {
            bench_check::TyKind::Record(d) => *d,
            _ => unreachable!(),
        },
        index: 0,
        fields: vec![
            Val::Int(-1),
            Val::Enum(
                match c.types.kind(
                    match c.decl(match c.types.kind(e) {
                        bench_check::TyKind::Record(d) => *d,
                        _ => unreachable!(),
                    }) {
                        Some(bench_check::DeclInfo::Record { fields }) => fields[1].ty,
                        _ => unreachable!(),
                    },
                ) {
                    bench_check::TyKind::Enum(d) => *d,
                    _ => unreachable!(),
                },
                2,
            ),
            Val::Vec(2, Rc::new([1.0, 2.0, 0.0, 0.0])),
            Val::str("hi"),
            Val::bytes(vec![7]),
        ],
    }));
    let bytes = encode(&c, e, &ev).unwrap();
    assert_eq!(
        hex(&bytes),
        concat!(
            "424e56 02",
            // seven entries: Event, int, Kind, vec2, String?, Bytes, String
            "07",
            "0d 054576656e74 05 01 74 01 04 6b696e64 02 02 6174 03 03 746167 04 04 64617461 05",
            "01 00",
            "0e 044b696e64 03 0161 0162 0163",
            "07 02",
            "0c 06",
            "06",
            "04",
            // payload: t = -1, kind = 2, at = (1, 2), tag = "hi", data = [7]
            "ffffffff 02 000000000000f03f 0000000000000040 01 02 6869 01 07"
        )
        .replace(' ', "")
    );
    // The state hash is the sha256 of exactly these bytes (checked against `hashlib`, not this crate).
    assert_eq!(
        hex(&state_hash(&c, e, &ev).unwrap()),
        "cc1d1659e28dc12173fe439ea7dee70cadc82d8baefa390405d70da9ac7977f0"
    );
}

#[test]
fn binary_refuses_what_is_not_this_type_or_not_canonical() {
    let c = checked(TYPES);
    let f = param_ty(&c, "probeF");
    let int = param_ty(&c, "probeInt");
    let good = encode(&c, f, &Val::list(vec![Val::F64(1.5)])).unwrap();
    assert!(decode(&c, f, &good).is_ok());
    // Truncated, and with a byte left over.
    assert!(decode(&c, f, &good[..good.len() - 1]).is_err());
    let mut longer = good.clone();
    longer.push(0);
    assert!(decode(&c, f, &longer).unwrap_err().contains("byte"), "trailing bytes");
    // Written for another type.
    assert!(decode(&c, int, &good).unwrap_err().contains("schema"));
    // Not a log at all, and a version this reader does not know.
    assert!(decode(&c, int, b"nope").is_err());
    let mut v3 = encode(&c, int, &Val::Int(1)).unwrap();
    v3[3] = 3;
    assert!(decode(&c, int, &v3).unwrap_err().contains("version"));
    // A NaN with other bits is not canonical, so it is refused rather than read two ways.
    let mut odd = good.clone();
    let n = odd.len();
    odd[n - 8..].copy_from_slice(&0x7ff8_0000_0000_0001u64.to_le_bytes());
    assert!(decode(&c, f, &odd).unwrap_err().contains("NaN"));
    // A list past its max, and an enum index past its members.
    let r = param_ty(&c, "probeReplay");
    let mut g = Gen::new(&c, 7);
    let mut v = g.value(r, 0);
    // Seven events where the type allows six: built by hand, so the encoder refuses first.
    if let Val::Record(rec) = &mut v {
        let rec = Rc::make_mut(rec);
        let one = Gen::new(&c, 3).value(param_ty(&c, "probeEvent"), 0);
        rec.fields[0] = Val::list(vec![one; 7]);
    }
    assert!(encode(&c, r, &v).is_err());
    let e = param_ty(&c, "probeEvent");
    let ok = encode(&c, e, &Gen::new(&c, 5).value(e, 0)).unwrap();
    assert!(decode(&c, e, &ok).is_ok());
}

#[test]
fn a_value_a_million_deep_encodes_on_a_small_stack() {
    // Hashing a deep state is the point of the encoding: no recursion on the value's depth.
    let out = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(|| {
            let c = checked(TYPES);
            let ty = param_ty(&c, "probeChain");
            let bench_check::TyKind::Record(d) = c.types.kind(ty).clone() else {
                unreachable!()
            };
            let mut v = Val::None;
            for i in 0..1_000_000i64 {
                v = Val::Record(Rc::new(Rec {
                    decl: d,
                    index: 0,
                    fields: vec![v, Val::Int(i)],
                }));
            }
            let h = state_hash(&c, ty, &v).unwrap();
            drop(v);
            hex(&h)
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(out.len(), 64);
}

// ---- the JSON form ----

fn read(src: &str, json: &str) -> Result<Val, String> {
    let c = checked(src);
    let ty = param_ty(&c, "probe");
    from_json(&c, ty, &parse(json).unwrap())
}

#[test]
fn json_reading_names_where_it_went_wrong() {
    let src = "record Ray { dir: vec2, n: int }\nrecord S { rays: [Ray] }\nfn probe(x: S) -> S { return x }";
    let err = read(src, r#"{"rays": [{"dir": [1, 2], "n": 1}, {"dir": [1, 2], "n": 2}, {"dir": [1, 2], "n": 3}, {"dir": [1, "x"], "n": 4}]}"#)
        .unwrap_err();
    assert_eq!(err, r#"$.rays[3].dir[1]: expected f64, got "x""#);
    let err = read(src, r#"{"rays": [{"dir": [1, 2], "n": 1.5}]}"#).unwrap_err();
    assert!(err.starts_with("$.rays[0].n: expected int, got 1.5"), "{err}");
    let err = read(src, r#"{"rays": [], "extra": 1}"#).unwrap_err();
    assert!(err.starts_with("$: `extra` is not a field here"), "{err}");
    let err = read(src, r#"{}"#).unwrap_err();
    assert_eq!(err, "$: the field `rays` is missing");
}

#[test]
fn json_reading_is_strict_about_ranges_caps_and_duplicates() {
    // An f32 argument too big for f32 is refused, not turned into infinity.
    let err = read("fn probe(x: f32) -> f32 { return x }", "1e50").unwrap_err();
    assert!(err.contains("f32"), "{err}");
    assert!(read("fn probe(x: f32) -> f32 { return x }", "3.0e38").is_ok());
    assert!(read("fn probe(x: f64) -> f64 { return x }", "1e300").is_ok());
    // A list longer than its max.
    let err = read("fn probe(x: [int max 2]) -> [int max 2] { return x }", "[1, 2, 3]").unwrap_err();
    assert!(err.contains("at most 2"), "{err}");
    assert!(read("fn probe(x: [int max 2]) -> [int max 2] { return x }", "[1, 2]").is_ok());
    // Duplicates in a map or a set are refused; the same key spelled `1` and `1.0` is a duplicate.
    let err = read("fn probe(x: [int: int]) -> [int: int] { return x }", "[[1, 2], [1, 3]]").unwrap_err();
    assert!(err.contains("duplicate"), "{err}");
    let err = read("fn probe(x: Set<int>) -> Set<int> { return x }", "[1, 2, 1]").unwrap_err();
    assert!(err.contains("duplicate"), "{err}");
    // Integers: whole and in range.
    assert!(read("fn probe(x: u8) -> u8 { return x }", "256").is_err());
    assert!(read("fn probe(x: u8) -> u8 { return x }", "-1").is_err());
    assert!(read("fn probe(x: u8) -> u8 { return x }", "255").is_ok());
    // Non-finite floats are strings, and bare tokens are refused.
    assert!(read("fn probe(x: f64) -> f64 { return x }", r#""nan""#).is_ok());
    assert!(read("fn probe(x: f64) -> f64 { return x }", r#""-inf""#).is_ok());
    assert!(read("fn probe(x: f64) -> f64 { return x }", r#""NaN""#).is_err());
}

#[test]
fn a_ranged_number_reads_in_range_and_is_refused_never_clamped_outside_it() {
    let int = "fn probe(x: int in 1...24) -> int in 1...24 { return x }";
    let float = "fn probe(x: f64 in 1...24) -> f64 in 1...24 { return x }";
    assert!(matches!(read(int, "5"), Ok(Val::Int(5))));
    assert!(matches!(read(int, "24"), Ok(Val::Int(24))));
    assert!(matches!(read(float, "5.5"), Ok(Val::F64(x)) if x == 5.5));
    for (src, bad) in [(int, "0"), (int, "25"), (float, "24.5"), (float, "0.5")] {
        let err = read(src, bad).unwrap_err();
        assert!(err.contains("outside"), "{bad}: {err}");
    }
    // An optional range reads none, and a record field reads in range.
    assert!(matches!(
        read("fn probe(x: int in 1...3?) -> int in 1...3? { return x }", "null"),
        Ok(Val::None)
    ));
}

#[test]
fn union_cases_and_non_finite_floats_have_the_designs_spelling() {
    let src = "union U { a(n: int), b, c(x: f64, y: f64) }\nfn probe(x: [U]) -> [U] { return x }";
    let c = checked(src);
    let ty = param_ty(&c, "probe");
    let j = parse(r#"[{"a": {"n": 4}}, "b", {"c": {"x": "nan", "y": "-inf"}}]"#).unwrap();
    let v = from_json(&c, ty, &j).unwrap();
    assert_eq!(canonical(&val_to_json(&c, ty, &v).unwrap()), canonical(&j));
    // A case with fields is not a bare string; a case without fields may be written both ways.
    assert!(from_json(&c, ty, &parse(r#"["a"]"#).unwrap()).is_err());
    assert!(from_json(&c, ty, &parse(r#"[{"b": {}}]"#).unwrap()).is_ok());
    assert!(
        from_json(&c, ty, &parse(r#"[{"zzz": {}}]"#).unwrap())
            .unwrap_err()
            .contains("not a case")
    );
}

#[test]
fn an_f32_prints_as_its_shortest_decimal_and_minus_zero_stays() {
    let c = checked("fn probe(x: [f32]) -> [f32] { return x }");
    let ty = param_ty(&c, "probe");
    let v = Val::list(vec![Val::F64(0.1f32 as f64), Val::F64(-0.0), Val::F64(f64::INFINITY)]);
    assert_eq!(canonical(&val_to_json(&c, ty, &v).unwrap()), r#"[0.1,-0,"inf"]"#);
}

const VECF_SRC: &str = "
fn probe2(x: vec2f) -> vec2f { return x }
fn probe3(x: vec3f) -> vec3f { return x }
fn probe4(x: vec4f) -> vec4f { return x }
fn probeList(x: [vec3f]) -> [vec3f] { return x }
";

fn vecf(n: u8, xs: &[f32]) -> Val {
    let mut a = [0.0; 4];
    for (slot, x) in a.iter_mut().zip(xs) {
        *slot = f64::from(*x);
    }
    Val::VecF(n, Rc::new(a))
}

#[test]
fn f32_vectors_round_trip_bit_for_bit_at_each_size() {
    let c = checked(VECF_SRC);
    let subnormal = f32::from_bits(1);
    let edge = [
        -0.0,
        subnormal,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        1.5,
        f32::MAX,
        -subnormal,
    ];
    for (n, probe) in [(2u8, "probe2"), (3, "probe3"), (4, "probe4")] {
        let ty = param_ty(&c, probe);
        for start in 0..edge.len() {
            let xs: Vec<f32> = (0..n as usize).map(|i| edge[(start + i * 3) % edge.len()]).collect();
            let v = vecf(n, &xs);
            let bytes = encode(&c, ty, &v).unwrap_or_else(|e| panic!("{probe}: {e}"));
            let back = decode(&c, ty, &bytes).unwrap_or_else(|e| panic!("{probe}: {e}"));
            assert_eq!(encode(&c, ty, &back).unwrap(), bytes, "{probe} {xs:?}");
            let Val::VecF(m, a) = &back else {
                panic!("{}", back.show())
            };
            assert_eq!(*m, n);
            for (i, x) in xs.iter().enumerate() {
                assert_eq!((a[i] as f32).to_bits() & 0x7fff_ffff == 0x7fc0_0000, x.is_nan());
                if !x.is_nan() {
                    assert_eq!((a[i] as f32).to_bits(), x.to_bits(), "{probe} {xs:?} [{i}]");
                }
            }
        }
    }
}

#[test]
fn f32_vector_goldens_pin_the_form() {
    let c = checked(VECF_SRC);
    // One entry: tag 16 (vecf), size 3 | payload: three f32 bit patterns, little-endian.
    let ty = param_ty(&c, "probe3");
    let v = vecf(3, &[-0.0, 1.5, f32::NAN]);
    assert_eq!(
        hex(&encode(&c, ty, &v).unwrap()),
        "424e5602011003".to_string() + "00000080" + "0000c03f" + "0000c07f"
    );
    // Inside a list the entry is shared: list of entry 1, then the vecf entry.
    let l = param_ty(&c, "probeList");
    let bytes = encode(&c, l, &Val::list(vec![vecf(3, &[1.0, 2.0, 3.0])])).unwrap();
    assert_eq!(&bytes[..11], &[0x42, 0x4e, 0x56, 2, 2, 8, 1, 0, 16, 3, 1][..]);
}

#[test]
fn f32_vectors_hash_alike_across_nan_bits_and_are_not_charged_cells() {
    let c = checked(VECF_SRC);
    let ty = param_ty(&c, "probe2");
    let a = state_hash(&c, ty, &vecf(2, &[f32::NAN, 1.0])).unwrap();
    let mut a2 = [0.0; 4];
    a2[0] = f64::from_bits(0x7ff8_0000_0000_0001);
    a2[1] = 1.0;
    assert_eq!(a, state_hash(&c, ty, &Val::VecF(2, Rc::new(a2))).unwrap());
    // A cell limit of zero still reads a vector: it holds none.
    let bytes = encode(&c, ty, &vecf(2, &[1.0, 2.0])).unwrap();
    assert!(bench_rt::binary::decode_within(&c, ty, &bytes, 0).is_ok());
}

#[test]
fn f32_vectors_refuse_a_non_canonical_nan_a_short_payload_and_the_wrong_value() {
    let c = checked(VECF_SRC);
    let ty = param_ty(&c, "probe3");
    let good = encode(&c, ty, &vecf(3, &[1.0, 2.0, 3.0])).unwrap();
    assert!(decode(&c, ty, &good).is_ok());
    // Each component's NaN must be the one quiet NaN.
    for i in 0..3 {
        let mut odd = good.clone();
        let at = odd.len() - 12 + i * 4;
        odd[at..at + 4].copy_from_slice(&0x7fc0_0001u32.to_le_bytes());
        assert!(decode(&c, ty, &odd).unwrap_err().contains("NaN"), "component {i}");
        let mut neg = good.clone();
        neg[at..at + 4].copy_from_slice(&0xffc0_0000u32.to_le_bytes());
        assert!(decode(&c, ty, &neg).unwrap_err().contains("NaN"), "component {i}");
    }
    // A short payload, and one byte too many.
    assert!(decode(&c, ty, &good[..good.len() - 1]).unwrap_err().contains("end"));
    let mut longer = good.clone();
    longer.push(0);
    assert!(decode(&c, ty, &longer).unwrap_err().contains("byte"));
    // A vec3 written for a vec4f, an f64 vector for an f32 one, and a size that does not match.
    let t4 = param_ty(&c, "probe4");
    assert!(decode(&c, t4, &good).unwrap_err().contains("schema"));
    assert!(encode(&c, ty, &vecf(4, &[1.0, 2.0, 3.0, 4.0])).is_err());
    assert!(encode(&c, ty, &Val::Vec(3, Rc::new([1.0, 2.0, 3.0, 0.0]))).is_err());
}

/// The bytes of 300 generated values of each of ten types, hashed together. Computed from the
/// encoder before it read values through a reader trait: a change here is a change of the format
/// (`binary::VERSION`), not of the encoder's shape.
#[test]
fn the_bytes_of_every_generated_value_are_pinned() {
    let c = checked(TYPES);
    let mut all = Vec::new();
    for probe in PROBES {
        let ty = param_ty(&c, probe);
        for seed in 0..300 {
            let v = Gen::new(&c, seed).value(ty, 0);
            all.extend(encode(&c, ty, &v).unwrap());
        }
    }
    assert_eq!(
        hex(&wb_base::sha256(&all)),
        "e10acca81241b53953baadfa085fb15323b42e08915b02913f3fb259ff4f774c"
    );
}

// ---- 64-bit integers ----

#[test]
fn a_64_bit_integer_is_a_string_of_digits_in_json_and_reads_back() {
    let src = "record R { at: i64, size: u64, n: int }\nfn probe(x: R) -> R { return x }";
    let c = checked(src);
    let ty = param_ty(&c, "probe");
    // A `u64` is held as its bits: all ones is the largest value.
    let v = Val::Record(Rc::new(Rec {
        decl: match c.types.kind(ty) {
            bench_check::TyKind::Record(d) => *d,
            other => panic!("{other:?}"),
        },
        index: 0,
        fields: vec![Val::Int(i64::MIN), Val::Int(-1), Val::Int(-5)],
    }));
    let j = val_to_json(&c, ty, &v).unwrap();
    assert_eq!(
        canonical(&j),
        r#"{"at":"-9223372036854775808","n":-5,"size":"18446744073709551615"}"#
    );
    let back = from_json(&c, ty, &parse(&canonical(&j)).unwrap()).unwrap();
    assert!(same_value_zero(&v, &back), "{}", back.show());
    // The binary form holds all 64 bits and decodes to the same value.
    let bytes = encode(&c, ty, &v).unwrap();
    assert!(same_value_zero(&v, &decode(&c, ty, &bytes).unwrap()));
}

#[test]
fn json_reading_of_a_64_bit_integer_takes_digits_and_small_numbers_and_refuses_the_rest() {
    let src = "fn probe(x: u64) -> u64 { return x }";
    assert!(matches!(read(src, r#""18446744073709551615""#), Ok(Val::Int(-1))));
    assert!(matches!(read(src, "7"), Ok(Val::Int(7))));
    for bad in [
        r#""18446744073709551616""#,
        r#""-1""#,
        r#""+5""#,
        r#""1.5""#,
        r#""x""#,
        "-1",
        "1e30",
        "1.5",
    ] {
        assert!(read(src, bad).is_err(), "{bad}");
    }
    let src = "fn probe(x: i64) -> i64 { return x }";
    assert!(matches!(read(src, r#""-9223372036854775808""#), Ok(Val::Int(i64::MIN))));
    assert!(read(src, r#""9223372036854775808""#).is_err());
    assert!(matches!(read(src, "-3"), Ok(Val::Int(-3))));
}

#[test]
fn json_reading_of_a_64_bit_integer_refuses_a_number_that_is_not_exact() {
    // review 86: a JSON number is an `f64`, so past 53 bits it may be another integer than the one
    // written (`9007199254740993` reads as 2^53); only the string form is exact there.
    let src = "fn probe(x: i64) -> i64 { return x }";
    assert!(matches!(read(src, "9007199254740991"), Ok(Val::Int(9007199254740991))));
    assert!(matches!(
        read(src, "-9007199254740991"),
        Ok(Val::Int(-9007199254740991))
    ));
    for bad in [
        "9007199254740993",
        "9007199254740992",
        "1000000000000000000",
        "-9007199254740992",
    ] {
        assert!(read(src, bad).is_err(), "{bad}");
    }
    let src = "fn probe(x: u64) -> u64 { return x }";
    assert!(matches!(read(src, "9007199254740991"), Ok(Val::Int(9007199254740991))));
    for bad in ["9007199254740992", "18446744073709549568"] {
        assert!(read(src, bad).is_err(), "{bad}");
    }
}

#[test]
fn a_map_past_its_max_is_refused_by_both_readers_and_the_encoder() {
    let c = checked("record S { m: [String: int max 1] }\nfn probe(x: S) -> S { return x }");
    let s = param_ty(&c, "probe");
    let two = parse(r#"{"m": [["a", 1], ["b", 2]]}"#).unwrap();
    let err = from_json(&c, s, &two).unwrap_err();
    assert!(err.contains("at most 1"), "{err}");

    let one = from_json(&c, s, &parse(r#"{"m": [["a", 1]]}"#).unwrap()).unwrap();
    let bytes = encode(&c, s, &one).unwrap();
    assert!(decode(&c, s, &bytes).is_ok());
    let mut over = one;
    if let Val::Record(rec) = &mut over {
        let mut m = OrderedMap::new();
        m.insert(Key(Val::str("a")), Val::Int(1));
        m.insert(Key(Val::str("b")), Val::Int(2));
        Rc::make_mut(rec).fields[0] = Val::Map(Rc::new(m));
    }
    let err = encode(&c, s, &over).unwrap_err();
    assert!(err.contains("past its max"), "{err}");
}

/// A map's `max` bounds its entries, so a repeated key is reported as that, not as one too many.
#[test]
fn a_maps_max_counts_distinct_keys() {
    let c = checked("record S { m: [String: int max 1] }\nfn probe(x: S) -> S { return x }");
    let s = param_ty(&c, "probe");
    let err = from_json(&c, s, &parse(r#"{"m": [["a", 1], ["a", 2]]}"#).unwrap()).unwrap_err();
    assert!(err.contains("duplicate map key"), "{err}");
}
