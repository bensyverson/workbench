//! A value or record carried across a wire, as the composition planned it (the retired JS run module's `carry.js`,
//! ported to bench-rt's JSON form): the producer's fields renamed (a record's, or each item's of a
//! list of records), each tagged leaf converted along its frame path, then each wire constant given.
//! Nothing is dropped or filled: the plan matched the two sides exactly (`[wb.wire-fit]`). A
//! conversion's field names the consumer's field, after the rename, so the rename comes first.

use crate::composed::{ConvRec, SetRec};
use wb_base::{OrderedMap, Value};

/// `v` as the consumer takes it.
pub fn carry(v: &Value, renames: &[(String, String)], conversions: &[ConvRec], sets: &[SetRec]) -> Value {
    let mut out = if renames.is_empty() {
        v.clone()
    } else {
        renamed(v, renames)
    };
    for c in conversions {
        out = convert_at(&out, &segments(&c.field), c);
    }
    if !sets.is_empty()
        && let Value::Object(o) = &out
    {
        let mut o = o.clone();
        for s in sets {
            o.insert(s.field.clone(), s.value.clone());
        }
        out = Value::Object(o);
    }
    out
}

/// A record's fields renamed; a list's items' (the records a list carries).
fn renamed(v: &Value, renames: &[(String, String)]) -> Value {
    match v {
        Value::Array(xs) => Value::Array(xs.iter().map(|x| renamed(x, renames)).collect()),
        Value::Object(o) => {
            let mut out = OrderedMap::new();
            for (k, x) in o.iter() {
                let to = renames
                    .iter()
                    .find(|(a, _)| a == k)
                    .map_or(k.clone(), |(_, b)| b.clone());
                out.insert(to, x.clone());
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// A leaf path as segments: `pts[].at` is `pts`, `[]`, `at`; `[1]` a tuple's item.
fn segments(field: &str) -> Vec<String> {
    field
        .replace("[", ".[")
        .split('.')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// The value at a leaf path converted, in a copy; a path that meets no such field leaves it be.
fn convert_at(v: &Value, path: &[String], c: &ConvRec) -> Value {
    let Some((head, rest)) = path.split_first() else {
        return convert_leaf(v, c);
    };
    match (head.as_str(), v) {
        ("[]", Value::Array(xs)) => Value::Array(xs.iter().map(|x| convert_at(x, rest, c)).collect()),
        (h, Value::Array(xs)) if h.starts_with('[') => {
            let at = h.trim_start_matches('[').trim_end_matches(']').parse::<usize>().ok();
            Value::Array(
                xs.iter()
                    .enumerate()
                    .map(|(i, x)| {
                        if Some(i) == at {
                            convert_at(x, rest, c)
                        } else {
                            x.clone()
                        }
                    })
                    .collect(),
            )
        }
        (h, Value::Object(o)) if o.get(h).is_some() => {
            let mut o = o.clone();
            if let Some(x) = o.get(h).cloned() {
                o.insert(h.to_string(), convert_at(&x, rest, c));
            }
            Value::Object(o)
        }
        _ => v.clone(),
    }
}

fn axis(v: &[f64], i: usize, missing: f64) -> f64 {
    v.get(i).or_else(|| v.first()).copied().unwrap_or(missing)
}

/// One leaf: a point by scale and offset on each axis (a `point1` is one number), a vector by scale,
/// a quantity by the scale's one magnitude (a flip keeps a length's size). A rate converts as its kind.
fn convert_leaf(v: &Value, c: &ConvRec) -> Value {
    let one = |x: f64, i: usize| match c.kind.as_str() {
        "quantity" => x * axis(&c.scale, 0, 1.0).abs(),
        "vector" => x * axis(&c.scale, i, 1.0),
        _ => x * axis(&c.scale, i, 1.0) + axis(&c.offset, i, 0.0),
    };
    match v {
        Value::Array(xs) => Value::Array(
            xs.iter()
                .enumerate()
                .map(|(i, x)| number(x).map_or_else(|| x.clone(), |n| json_number(one(n, i))))
                .collect(),
        ),
        x => number(x).map_or_else(|| x.clone(), |n| json_number(one(n, 0))),
    }
}

/// A leaf's number: bench-rt writes a float that is not finite as the string `nan`, `inf` or `-inf`.
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(x) => Some(*x),
        Value::String(s) => match s.as_str() {
            "nan" => Some(f64::NAN),
            "inf" => Some(f64::INFINITY),
            "-inf" => Some(f64::NEG_INFINITY),
            _ => None,
        },
        _ => None,
    }
}

/// `x` in bench-rt's JSON form, so a product that overflows reads back as `inf`, not as `null`.
fn json_number(x: f64) -> Value {
    if x.is_nan() {
        Value::string("nan")
    } else if x.is_infinite() {
        Value::string(if x > 0.0 { "inf" } else { "-inf" })
    } else {
        Value::Number(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(field: &str, kind: &str, scale: &[f64], offset: &[f64]) -> ConvRec {
        ConvRec {
            field: field.to_string(),
            kind: kind.to_string(),
            rate: false,
            from: String::new(),
            to: String::new(),
            scale: scale.to_vec(),
            offset: offset.to_vec(),
            text: String::new(),
        }
    }

    fn j(t: &str) -> Value {
        wb_base::parse(t).unwrap_or(Value::Null)
    }

    #[test]
    fn a_point_takes_scale_and_offset_a_vector_scale_a_quantity_the_magnitude() {
        let v = j(r#"{"p": [1, 2], "d": [1, 2], "len": 3}"#);
        let out = carry(
            &v,
            &[],
            &[
                conv("p", "point", &[2.0, -1.0], &[10.0, 20.0]),
                conv("d", "vector", &[2.0, -1.0], &[10.0, 20.0]),
                conv("len", "quantity", &[-2.0], &[5.0]),
            ],
            &[],
        );
        assert_eq!(wb_base::canonical(&out), r#"{"d":[2,-2],"len":6,"p":[12,18]}"#);
    }

    #[test]
    fn a_rename_comes_first_then_the_conversion_then_the_sets() {
        let v = j(r#"[{"distance": 0.95, "keep": 1}]"#);
        let sets = [SetRec {
            field: "label".to_string(),
            text: "\"x\"".to_string(),
            value: Value::string("x"),
        }];
        let out = carry(
            &v,
            &[("distance".to_string(), "to".to_string())],
            &[conv("[].to", "point", &[1000.0], &[0.0])],
            &sets,
        );
        // A set gives a record's field; a list's items take none (the plan refuses that, S207).
        assert_eq!(wb_base::canonical(&out), r#"[{"keep":1,"to":950}]"#);
    }

    #[test]
    fn a_non_finite_number_converts_as_a_number_does() {
        // bench-rt writes `inf`, `-inf` and `nan` as strings: a flip still turns one around.
        let v = j(r#"{"p": ["inf", "-inf"], "q": "nan", "d": "inf"}"#);
        let out = carry(
            &v,
            &[],
            &[
                conv("p", "point", &[-2.0], &[10.0]),
                conv("q", "point", &[-2.0], &[10.0]),
                conv("d", "vector", &[-1.0], &[0.0]),
            ],
            &[],
        );
        assert_eq!(wb_base::canonical(&out), r#"{"d":"-inf","p":["-inf","inf"],"q":"nan"}"#);
    }

    #[test]
    fn a_path_through_a_case_and_a_tuple_item() {
        let v = j(r#"{"add": {"at": [[1, 2], 3]}}"#);
        let out = carry(&v, &[], &[conv("add.at[0]", "vector", &[3.0], &[0.0])], &[]);
        assert_eq!(wb_base::canonical(&out), r#"{"add":{"at":[[3,6],3]}}"#);
    }
}
