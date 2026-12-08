//! Review rev67b of 3aa2229a: write-back inserts a field a step left out, and only a field of the step's own item.

use bench_check::{FileId, check_source};
use bench_eval::{Budget, Literal, Program};

const HEAD: &str = "name Op
record Inner { size: f64 = 1.0, tilt: f64 = 0.0 }
enum Mode { fast, slow }
record Surface { mode: Mode = .fast, note: String = \"\", on: bool = false, pos: vec2 = vec2(0.0, 0.0), n: int in 0...9 = 1, radius: f64 in -500...500 = 1.0, thickness: f64 = 1.0, size: f64 = 2.0, inner: Inner = Inner() }
record State { n: int }
pub builder Lens {
  title: String,
  surface: [Surface],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

/// The program text after writing `value` at `address`, whether it still checks; or the refusal.
fn write(program: &str, address: &str, value: Literal) -> String {
    let text = format!("bench 1\n{HEAD}{program}");
    let c = check_source(&text);
    assert!(c.ok(), "the program checks");
    let mut p = Program::build(&c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    match p.write_back(address, value, &|f: FileId| (f == FileId(0)).then(|| text.clone())) {
        Ok(w) => {
            let mut out = text.clone();
            out.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
            let after = out.strip_prefix(&format!("bench 1\n{HEAD}")).unwrap().to_string();
            format!("OK {after:?} rechecks={}", check_source(&out).ok())
        }
        Err(e) => format!("ERR {e:?}"),
    }
}

const ONE: &str = "pub let a = Lens().title(\"a\").surface(radius: 4.0)\n";

/// A nested record's field the step left out is no field of the step's call: inserting it there made
/// `.surface(radius: 4.0, tilt: 3.0)` (a call that no longer checks) and, for a name the outer record shares, set the
/// outer record's field in place of the nested one's.
#[test]
fn a_nested_records_omitted_field_is_not_inserted_into_the_outer_call() {
    for (address, inserted) in [
        ("a.surface[0].inner.tilt", "tilt: 3.0"),
        ("a.surface[0].inner.size", "size: 3.0"),
    ] {
        let out = write(ONE, address, Literal::F64(3.0));
        assert!(out.starts_with("ERR") && !out.contains(inserted), "{address}: {out}");
    }
}

/// The step's own omitted field is inserted as before, and an explicit one is edited in place.
#[test]
fn a_step_items_omitted_field_is_still_inserted() {
    let out = write(ONE, "a.surface[0].size", Literal::F64(3.0));
    assert!(
        out.contains("surface(radius: 4.0, size: 3.0)") && out.ends_with("rechecks=true"),
        "{out}"
    );
}

/// What the insertion keeps: a trailing comma and the comment after it, a line comment after the last argument, an empty
/// call, and the second of two items.
#[test]
fn an_inserted_field_keeps_the_text_around_it() {
    let at = |s: &str| format!("pub let a = Lens().title(\"a\"){s}\n");
    let cases = [
        (".surface()", "surface(thickness: 3.0)"),
        (
            ".surface(\n  radius: 4.0, // r\n)",
            "radius: 4.0, thickness: 3.0, // r\n)",
        ),
        (".surface(radius: 4.0 // c\n)", "radius: 4.0, thickness: 3.0 // c\n)"),
        (
            ".surface(radius: 4.0).surface(radius: 5.0)",
            ".surface(radius: 4.0).surface(radius: 5.0, thickness: 3.0)",
        ),
    ];
    for (call, want) in cases {
        let out = write(&at(call), "a.surface[0].thickness", Literal::F64(3.0));
        let out = if call.contains(".surface(radius: 5.0)") {
            write(&at(call), "a.surface[1].thickness", Literal::F64(3.0))
        } else {
            out
        };
        assert!(
            out.contains(&want.replace('\n', "\\n")) && out.ends_with("rechecks=true"),
            "{call}: {out}"
        );
    }
}

/// An inserted literal is held to the field's type and range as a written one is.
#[test]
fn an_inserted_field_is_held_to_its_type_and_range() {
    let refused = |address: &str, v: Literal| write(ONE, address, v).starts_with("ERR");
    assert!(refused("a.surface[0].n", Literal::Int(99)));
    assert!(refused("a.surface[0].n", Literal::F64(2.5)));
    assert!(refused("a.surface[0].mode", Literal::Member("nope".into())));
    assert!(refused("a.surface[0].note", Literal::F64(1.0)));
    let ok = write(ONE, "a.surface[0].note", Literal::Str("a \"q\" {x}".into()));
    assert!(ok.ends_with("rechecks=true"), "{ok}");
}
