//! `[grip.kinds]` and `[grip.clamp]`: each kind's value, clamp, step and rounding is kit/page's
//! grips.js and round.js, on the cases of `scripts/parity/grips.js` (`crates/wb-ui/tests/golden/grips.json`).

use wb_base::json::{Value, parse};
use wb_ui::grip_math::{Bounds, Drag, GripValue, Kind, Unit, grip_value, round_number};

fn golden() -> Value {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/grips.json"))
        .expect("the golden is committed: node scripts/parity/parity.js grips");
    parse(&text).expect("json")
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn pair(v: &Value, key: &str) -> Option<[f64; 2]> {
    let a = v.get(key)?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

/// A golden's drag read into the typed one: its bounds apply to both targets, as grips.js has one.
fn drag(d: &Value) -> Drag {
    let kind = match d.get("kind").and_then(Value::as_str) {
        Some("translate") => Kind::Translate,
        Some("length") => Kind::Length {
            axis: pair(d, "axis").expect("axis"),
        },
        Some("rotate") => Kind::Rotate {
            center: pair(d, "center").expect("center"),
            unit: if d.get("unit").and_then(Value::as_str) == Some("rad") {
                Unit::Rad
            } else {
                Unit::Deg
            },
        },
        Some("scale") => Kind::Scale {
            center: pair(d, "center").expect("center"),
        },
        other => panic!("kind {other:?}"),
    };
    let v0 = match d.get("v0").expect("v0") {
        Value::Number(n) => [*n, 0.0],
        _ => pair(d, "v0").expect("v0"),
    };
    let bounds = Bounds {
        min: num(d, "min"),
        max: num(d, "max"),
        whole: d.get("whole") == Some(&Value::Bool(true)),
    };
    Drag {
        kind,
        v0,
        p0: pair(d, "p0").expect("p0"),
        p: pair(d, "p").expect("p"),
        step: num(d, "step"),
        bounds: [bounds, bounds],
        alt: d.get("alt") == Some(&Value::Bool(true)),
    }
}

#[test]
fn every_drag_gives_the_value_grips_js_gives() {
    let g = golden();
    let cases = g.get("drags").and_then(Value::as_array).expect("drags");
    assert!(cases.len() >= 30, "{} cases", cases.len());
    for c in cases {
        let name = c.get("name").and_then(Value::as_str).unwrap_or("?");
        let want = match c.get("value").expect("value") {
            Value::Number(n) => GripValue::One(*n),
            _ => GripValue::Point(pair(c, "value").expect("point")),
        };
        // bit for bit: the noise a golden does not hold is the noise a drag does not make
        let got = grip_value(&drag(c.get("drag").expect("drag")));
        let same = |a: f64, b: f64| a.to_bits() == b.to_bits();
        let ok = match (got, want) {
            (GripValue::One(a), GripValue::One(b)) => same(a, b),
            (GripValue::Point(a), GripValue::Point(b)) => same(a[0], b[0]) && same(a[1], b[1]),
            _ => false,
        };
        assert!(ok, "{name}: got {got:?}, grips.js gave {want:?}");
    }
}

#[test]
fn round_number_is_round_js() {
    let g = golden();
    let cases = g.get("rounds").and_then(Value::as_array).expect("rounds");
    assert!(cases.len() >= 15);
    for c in cases {
        let name = c.get("name").and_then(Value::as_str).unwrap_or("?");
        let got = round_number(num(c, "n").expect("n"), num(c, "step"), num(c, "min"), num(c, "max"));
        let want = num(c, "value").expect("value");
        assert_eq!(got.to_bits(), want.to_bits(), "{name}: got {got}, round.js gave {want}");
    }
}
