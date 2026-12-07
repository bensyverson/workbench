//! The parity comparison: a readback held to the interpreter's reference pixels by the kit's figure.

use bench_gpu::compare::*;
use bench_gpu::{Glsl, LineOrigin};
use bench_ir::SrcSpan;

/// Bench text of two lines; the second `return` is the one the pixels come from.
const TEXT: &str = "fn a() { return 1 }\n  return vec4f(1.0)\n";

/// A shader of five lines whose lines 3 and 4 come from the second `return` (bytes 22..39) and line 2 from a larger span.
fn glsl() -> Glsl {
    let ret = SrcSpan::new(0, 22, 39);
    Glsl {
        source: "#version 300 es\nvec4 f() {\n  vec4 r = vec4(1.0);\n  return r;\n}\n".to_string(),
        lines: vec![
            LineOrigin::Scaffold,
            LineOrigin::Source {
                func: "f".to_string(),
                span: SrcSpan::new(0, 0, 40),
            },
            LineOrigin::Source {
                func: "f".to_string(),
                span: ret,
            },
            LineOrigin::Source {
                func: "f".to_string(),
                span: ret,
            },
            LineOrigin::Scaffold,
        ],
        uniforms: Vec::new(),
    }
}

/// Two sets of a 2 by 2 grid: set 0 is all (0.25, 0.5, 0.75, 1), set 1 all (1, 0, 0, 1); the pixel (1, 0) of set 1 came from the return.
fn reference() -> Reference {
    let mut sets = Vec::new();
    for (label, rgba) in [("a=1", [0.25, 0.5, 0.75, 1.0]), ("a=2", [1.0, 0.0, 0.0, 1.0])] {
        sets.push(RefSet {
            label: label.to_string(),
            pixels: vec![rgba; 4],
            from: vec![Some(0); 4],
        });
    }
    Reference {
        width: 2,
        height: 2,
        sets,
        froms: vec![ColorFrom {
            func: "f".to_string(),
            span: SrcSpan::new(0, 22, 39),
        }],
    }
}

fn readback(r: &Reference) -> Vec<f32> {
    r.sets.iter().flat_map(|s| s.pixels.iter().flatten().copied()).collect()
}

/// The float index of component `c` of pixel (x, y) of set `s`.
fn at(s: usize, x: usize, y: usize, c: usize) -> usize {
    ((s * 2 + y) * 2 + x) * 4 + c
}

#[test]
fn the_kit_figure_is_one_thousandth_and_nothing_else() {
    assert_eq!(TOLERANCE, 1e-3);
    let f = Figure::kit();
    assert_eq!(f.tolerance(), 1e-3);
    assert_eq!(f.reason(), None);
}

#[test]
fn an_exact_readback_passes_with_a_zero_worst_difference() {
    let r = reference();
    let rep = compare(&r, &readback(&r), &glsl(), &Figure::kit()).unwrap();
    assert!(rep.ok());
    assert_eq!(rep.worst.as_ref().unwrap().diff, 0.0);
    assert_eq!(rep.sets.len(), 2);
}

#[test]
fn the_worst_pixel_names_its_set_pixel_component_and_where_its_color_came_from() {
    let r = reference();
    let mut got = readback(&r);
    got[at(1, 1, 0, 1)] += 0.02; // set 1, pixel (1, 0), green
    got[at(0, 0, 1, 0)] += 0.005; // a smaller miss elsewhere
    let rep = compare(&r, &got, &glsl(), &Figure::kit()).unwrap();
    assert!(!rep.ok());
    let w = rep.worst.as_ref().unwrap();
    assert_eq!((w.set, w.label.as_str(), w.x, w.y, w.component), (1, "a=2", 1, 0, 1));
    assert!((w.diff - 0.02).abs() < 1e-6, "{}", w.diff);
    assert_eq!(w.want, [1.0, 0.0, 0.0, 1.0]);
    let from = w.from.as_ref().expect("a located source");
    assert_eq!(from.func, "f");
    assert_eq!(from.span, SrcSpan::new(0, 22, 39));
    assert_eq!(from.lines, vec![3, 4]); // the lines that carry exactly that span, not the enclosing function's
    assert_eq!(rep.sets[0].over, 1);
    assert_eq!(rep.sets[1].over, 1);
}

#[test]
fn a_difference_at_the_figure_passes_and_one_past_it_fails() {
    let r = reference();
    let mut got = readback(&r);
    got[at(0, 0, 0, 0)] += 0.0009;
    assert!(compare(&r, &got, &glsl(), &Figure::kit()).unwrap().ok());
    got[at(0, 0, 0, 0)] += 0.0003; // 0.0012 in all
    assert!(!compare(&r, &got, &glsl(), &Figure::kit()).unwrap().ok());
}

#[test]
fn alpha_must_read_back_exactly_one_even_inside_the_figure() {
    let r = reference();
    let mut got = readback(&r);
    got[at(1, 0, 1, 3)] = 0.9999;
    let rep = compare(&r, &got, &glsl(), &Figure::kit()).unwrap();
    assert!(!rep.ok());
    assert!(rep.worst.as_ref().unwrap().diff == 0.0, "the colors are exact");
    let a = rep.alpha.as_ref().expect("an alpha miss");
    assert_eq!((a.set, a.x, a.y, a.component), (1, 0, 1, 3));
    assert_eq!(a.got[3], 0.9999);
    assert_eq!(rep.sets[1].alpha_misses, 1);
}

#[test]
fn a_nan_or_infinite_read_is_a_failure() {
    let r = reference();
    for bad in [f32::NAN, f32::INFINITY] {
        let mut got = readback(&r);
        got[at(0, 1, 1, 2)] = bad;
        let rep = compare(&r, &got, &glsl(), &Figure::kit()).unwrap();
        assert!(!rep.ok(), "{bad}");
        assert_eq!(rep.worst.as_ref().unwrap().diff, f32::INFINITY);
        assert_eq!(rep.worst.as_ref().unwrap().component, 2);
    }
}

#[test]
fn an_override_needs_a_stated_reason_and_a_real_figure() {
    assert_eq!(Figure::overridden(0.01, ""), Err(FigureRefused::NoReason));
    assert_eq!(Figure::overridden(0.01, "   "), Err(FigureRefused::NoReason));
    assert_eq!(Figure::overridden(0.0, "why"), Err(FigureRefused::NotAFigure(0.0)));
    assert_eq!(Figure::overridden(-1.0, "why"), Err(FigureRefused::NotAFigure(-1.0)));
    assert!(matches!(
        Figure::overridden(f32::NAN, "why"),
        Err(FigureRefused::NotAFigure(_))
    ));
    let f = Figure::overridden(0.01, "domain-warp amplifies the driver's sin").unwrap();
    assert_eq!(f.tolerance(), 0.01);
    assert_eq!(f.reason(), Some("domain-warp amplifies the driver's sin"));
}

#[test]
fn an_overridden_figure_loosens_the_colors_but_never_the_alpha() {
    let r = reference();
    let mut got = readback(&r);
    got[at(0, 0, 0, 0)] += 0.005;
    let f = Figure::overridden(0.01, "a fixture").unwrap();
    let rep = compare(&r, &got, &glsl(), &f).unwrap();
    assert!(rep.ok());
    assert!(rep.show(&|_| None).contains("overridden to 0.01 because a fixture"));
    got[at(0, 0, 0, 3)] = 0.999;
    assert!(!compare(&r, &got, &glsl(), &f).unwrap().ok());
}

#[test]
fn a_readback_of_the_wrong_length_is_refused_with_both_lengths() {
    let r = reference();
    let err = compare(&r, &[0.0; 7], &glsl(), &Figure::kit()).unwrap_err();
    assert_eq!(
        err,
        ShapeError {
            want: 32,
            got: 7,
            set: None
        }
    );
    assert!(err.to_string().contains("32") && err.to_string().contains('7'));
}

#[test]
fn a_reference_set_short_of_its_grid_is_refused_not_compared_in_part() {
    let mut r = reference();
    r.sets[1].pixels.truncate(3);
    r.sets[1].from.truncate(3);
    // the readback has the full length, so only the reference's own shape can show the unchecked pixel
    let got = vec![0.5; 32];
    let err = compare(&r, &got, &glsl(), &Figure::kit()).unwrap_err();
    assert_eq!(err.set, Some(1));
    assert!(err.to_string().contains("set 1"), "{err}");
}

#[test]
fn a_reference_set_past_its_grid_is_refused_not_a_panic() {
    let mut r = reference();
    r.sets[0].pixels.push([0.0; 4]);
    let err = compare(&r, &[0.0; 32], &glsl(), &Figure::kit()).unwrap_err();
    assert_eq!(err.set, Some(0));
}

#[test]
fn a_comparison_of_nothing_is_not_a_pass() {
    let none = Reference {
        width: 2,
        height: 2,
        sets: Vec::new(),
        froms: Vec::new(),
    };
    let rep = compare(&none, &[], &glsl(), &Figure::kit()).unwrap();
    assert!(!rep.ok());
    assert!(rep.show(&|_| None).contains("FAIL"));
    let flat = Reference {
        width: 0,
        height: 3,
        sets: vec![RefSet {
            label: "x".to_string(),
            pixels: Vec::new(),
            from: Vec::new(),
        }],
        froms: Vec::new(),
    };
    assert!(!compare(&flat, &[], &glsl(), &Figure::kit()).unwrap().ok());
}

#[test]
fn lines_of_prefers_the_exact_span_and_falls_back_to_the_enclosed_ones() {
    let g = glsl();
    assert_eq!(lines_of(&g, SrcSpan::new(0, 22, 39)), vec![3, 4]);
    // no line carries 25..30 exactly: the lines whose span holds it are its home
    assert_eq!(lines_of(&g, SrcSpan::new(0, 25, 30)), vec![2, 3, 4]);
    assert_eq!(lines_of(&g, SrcSpan::new(1, 22, 39)), Vec::<usize>::new());
}

#[test]
fn the_report_prints_the_bench_line_and_the_glsl_lines() {
    let r = reference();
    let mut got = readback(&r);
    got[at(1, 1, 0, 1)] += 0.02;
    let rep = compare(&r, &got, &glsl(), &Figure::kit()).unwrap();
    let text = rep.show(&|f| (f == 0).then(|| ("f.bench".to_string(), TEXT.to_string())));
    assert!(text.contains("FAIL"), "{text}");
    assert!(text.contains("worst 0.02"), "{text}");
    assert!(text.contains("set 1 (a=2)"), "{text}");
    assert!(text.contains("pixel (1, 0)"), "{text}");
    assert!(text.contains("green"), "{text}");
    assert!(text.contains("f.bench:2:3"), "{text}");
    assert!(text.contains("return vec4f(1.0)"), "{text}");
    assert!(text.contains("GLSL lines 3, 4"), "{text}");
    assert!(text.contains("kit figure 0.001"), "{text}");
}
