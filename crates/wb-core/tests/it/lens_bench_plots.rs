//! Lens Bench's plots in Bench (leaf MUvknd), items 12 to 17 of `examples/gallery/lens-bench/COMPLETE.md`: ray fans,
//! spot diagrams, MTF, longitudinal spherical aberration, field curvature and distortion. The numbers are compared with
//! the JS reference's optics (`optics/fans.js`, `optics/spots.js`) on the double Gauss (f/2) and the triplet (f/3.5),
//! full frame, at infinity; the reference's values are `lens_bench_plots_golden.json`, which
//! `node scripts/lens-bench-golden/plots.mjs` prints. The tolerance is 1e-6 in the plot's own unit (micrometers for a
//! spot, mm for a fan, focus shift and image height, percent for distortion, a fraction for MTF).
//! Bench traces fewer rays than the reference (37 per spot, every second fan, aberration and curvature point: a solve
//! runs on every Grip move), so the golden is the reference's functions on that grid. The trace is the
//! same arithmetic as the reference's, and Bench's sines and roots agree with JavaScript's to the last few bits.

use super::lens_bench_fixture::{WORKBENCH, case, close, num, play_with, run_files};
use wb_abi::Patch;
use wb_base::Value;
use wb_core::live_bench::LiveBench;
use wb_core::sources::sources_of;

const GOLDEN: &str = include_str!("lens_bench_plots_golden.json");

fn golden(lens: &str) -> Value {
    wb_base::json::parse(GOLDEN)
        .expect("golden json")
        .get(lens)
        .expect("a lens in the golden")
        .clone()
}

fn at<'v>(v: &'v Value, path: &[&str]) -> &'v Value {
    let mut cur = v;
    for k in path {
        cur = cur.get(k).unwrap_or_else(|| panic!("no {k} in {path:?}"));
    }
    cur
}

fn list<'v>(v: &'v Value, path: &[&str]) -> &'v [Value] {
    at(v, path).as_array().unwrap_or_else(|| panic!("{path:?} is no list"))
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v:?} is no number"))
}

/// The lens, played to its state: `design` is `double-gauss` or `triplet`, the picks `step`'s inputs by name.
fn state(lens: &str, picks: &[(&str, &str)]) -> Value {
    let (file, name) = match lens {
        "dg" => ("examples/double-gauss.bench", "doubleGauss"),
        _ => ("examples/triplet.bench", "triplet"),
    };
    play_with(case(file), name, picks).stepped
}

const LENSES: [&str; 2] = ["dg", "tri"];
const FDC: (&str, &str) = ("waves", r#"[{"value": "fdc"}]"#);

/// The curve in `curves` for wavelength `w`.
fn of_wave(curves: &[Value], w: i64) -> &Value {
    curves
        .iter()
        .find(|c| c.get("wave").and_then(Value::as_f64) == Some(w as f64))
        .unwrap_or_else(|| panic!("a curve for wave {w}"))
}

/// A curve's (x, y) points as pairs.
fn pairs(curve: &Value) -> Vec<(f64, f64)> {
    list(curve, &["pts"])
        .iter()
        .map(|p| (f(&list(p, &[])[0]), f(&list(p, &[])[1])))
        .collect()
}

/// Each golden sample (pupil height, value) is in the curve, at the same height, within the tolerance; and the curve
/// holds as many points as the reference's (the rays lost or blocked are the same ones).
fn same_curve(got: &Value, want: &Value, what: &str) {
    let got = pairs(got);
    assert_eq!(
        got.len() as f64,
        f(at(want, &["n"])),
        "{what}: how many rays got through"
    );
    for s in list(want, &["pts"]) {
        let (h, v) = (f(&list(s, &[])[0]), f(&list(s, &[])[1]));
        let hit = got
            .iter()
            .find(|(gh, _)| (gh - h).abs() < 1e-9)
            .unwrap_or_else(|| panic!("{what}: no point at height {h} in {got:?}"));
        close(hit.1, v, what);
    }
}

// ---- 13 spot diagrams ---------------------------------------------------------------------------------------------

/// COMPLETE 13: per field point the spot's RMS and geometric radius (micrometers) and the share of the beam through,
/// on the d line and on F, d and C, and the Airy disk's radius, match the JS optics.
#[test]
fn spot_rms_geometric_radius_and_the_airy_disk_match_the_js_optics() {
    for lens in LENSES {
        let g = golden(lens);
        for (tag, st) in [
            ("d", state(lens, &[])),
            ("fdc", state(lens, &[("waves", r#"[{"value": "fdc"}]"#)])),
        ] {
            let spots = list(&st, &["solved", "plots", "spots"]);
            assert_eq!(spots.len(), 3, "a spot diagram for each field point");
            for (fi, s) in spots.iter().enumerate() {
                let what = format!("{lens} {tag} field {fi}");
                close(
                    num(s, &["rms"]),
                    f(&list(&g, &[tag, "rms"])[fi]),
                    &format!("{what} rms"),
                );
                close(
                    num(s, &["geo"]),
                    f(&list(&g, &[tag, "geo"])[fi]),
                    &format!("{what} geo"),
                );
                assert_eq!(
                    list(s, &["pts"]).len() as f64,
                    f(&list(&g, &[tag, "n"])[fi]),
                    "{what}: rays through"
                );
            }
            if tag == "d" {
                for (fi, s) in spots.iter().enumerate() {
                    close(num(s, &["vign"]), f(&list(&g, &["d", "vign"])[fi]), "vignetting");
                }
            }
            close(
                num(&st, &["solved", "plots", "airy"]),
                f(at(&g, &["airy"])),
                "the Airy disk's radius",
            );
        }
    }
}

/// COMPLETE 13: the three spots sit at 0, 0.7 and the full field, with the field's angle and image height said.
#[test]
fn each_spot_says_which_field_point_it_is() {
    let st = state("dg", &[]);
    let spots = list(&st, &["solved", "plots", "spots"]);
    for (s, frac) in spots.iter().zip([0.0, 0.7, 1.0]) {
        close(num(s, &["frac"]), frac, "field fraction");
        close(num(s, &["h"]), frac * 43.27 / 2.0, "image height");
    }
    // the corner of a full-frame sensor behind a 100 mm lens: 12.2 degrees off axis
    assert!((num(&spots[2], &["deg"]) - 12.218).abs() < 0.01, "{:?}", spots[2]);
}

// ---- 14 MTF -------------------------------------------------------------------------------------------------------

/// COMPLETE 14: the tangential and sagittal MTF of each field point, at frequencies along the default range
/// (0 to 100 lp/mm), and the diffraction limit, match the JS optics.
#[test]
fn mtf_by_field_and_direction_and_the_diffraction_limit_match_the_js_optics() {
    for lens in LENSES {
        let g = golden(lens);
        for (tag, st) in [("d", state(lens, &[])), ("fdc", state(lens, &[FDC]))] {
            let curves = list(&st, &["solved", "plots", "mtf"]);
            assert_eq!(curves.len(), 6, "tangential and sagittal for three fields");
            assert_eq!(list(&st, &["solved", "plots", "diffraction"]).len(), 41);
            for (i, c) in curves.iter().enumerate() {
                // the reference's order: per field the tangential curve, then the sagittal
                assert_eq!(num(c, &["field"]) as usize, i / 2);
                assert_eq!(c.get("sagittal"), Some(&Value::Bool(i % 2 == 1)));
                let v = list(c, &["v"]);
                for (j, k) in [0usize, 4, 8, 20, 40].iter().enumerate() {
                    close(
                        f(&v[*k]),
                        f(&list(&list(&g, &[tag, "mtf"])[i], &[])[j]),
                        &format!("{lens} {tag} mtf {i} at {k}"),
                    );
                }
            }
            let diff = list(&st, &["solved", "plots", "diffraction"]);
            for (j, k) in [0usize, 4, 8, 20, 40].iter().enumerate() {
                close(f(&diff[*k]), f(&list(&g, &[tag, "diff"])[j]), "the diffraction limit");
            }
        }
    }
}

/// COMPLETE 14: the frequency range is a choice: at 200 lp/mm the same curves are stretched, and match the JS optics
/// there; the range the page shows is the one picked.
#[test]
fn the_mtf_frequency_range_is_a_choice_and_the_curves_follow_it() {
    for lens in LENSES {
        let g = golden(lens);
        let st = state(lens, &[("mtfMax", r#"[{"value": 200}]"#)]);
        close(num(&st, &["solved", "plots", "nuMax"]), 200.0, "the range");
        close(num(&st, &["controls", "mtfMax"]), 200.0, "the pick is kept");
        for (i, c) in list(&st, &["solved", "plots", "mtf"]).iter().enumerate() {
            for (j, k) in [4usize, 20, 40].iter().enumerate() {
                close(
                    f(&list(c, &["v"])[*k]),
                    f(&list(&list(&g, &["d", "mtf200"])[i], &[])[j]),
                    &format!("{lens} mtf {i} at {k} of 200"),
                );
            }
        }
    }
    let first = state("dg", &[]);
    close(num(&first, &["solved", "plots", "nuMax"]), 100.0, "the first range");
}

// ---- 12 ray fans --------------------------------------------------------------------------------------------------

/// COMPLETE 12: the tangential and sagittal fans of the chosen field point, one curve per wavelength, match the JS
/// optics for each field point (the triplet's corner loses rays, and the same ones).
#[test]
fn ray_fans_for_a_chosen_field_point_and_each_wavelength_match_the_js_optics() {
    for lens in LENSES {
        let g = golden(lens);
        for (fi, pick) in ["axis", "mid", "corner"].iter().enumerate() {
            let st = state(lens, &[FDC, ("fanField", &format!(r#"[{{"value": "{pick}"}}]"#))]);
            assert_eq!(num(&st, &["solved", "plots", "field"]) as usize, fi);
            let (t, s) = (
                list(&st, &["solved", "plots", "fanT"]),
                list(&st, &["solved", "plots", "fanS"]),
            );
            assert_eq!((t.len(), s.len()), (3, 3), "one curve per wavelength");
            for w in 0..3 {
                let key = format!("{fi}_{w}");
                same_curve(
                    of_wave(t, w),
                    at(&g, &["fanT", &key]),
                    &format!("{lens} tangential {key}"),
                );
                same_curve(
                    of_wave(s, w),
                    at(&g, &["fanS", &key]),
                    &format!("{lens} sagittal {key}"),
                );
            }
        }
    }
    // the d line alone: one curve each, on the axis by default
    let one = state("dg", &[]);
    assert_eq!(list(&one, &["solved", "plots", "fanT"]).len(), 1);
    assert_eq!(num(&one, &["solved", "plots", "field"]), 0.0);
}

// ---- 15 longitudinal spherical aberration, 16 field curvature and distortion -------------------------------------

/// COMPLETE 15: the focus shift against pupil height, one curve per wavelength, matches the JS optics.
#[test]
fn longitudinal_spherical_aberration_per_wavelength_matches_the_js_optics() {
    for lens in LENSES {
        let g = golden(lens);
        let st = state(lens, &[FDC]);
        let curves = list(&st, &["solved", "plots", "lsa"]);
        assert_eq!(curves.len(), 3);
        for w in 0..3 {
            let want = &list(&g, &["lsa"])[w as usize];
            let got = pairs(of_wave(curves, w));
            assert_eq!(got.len() as f64, f(at(want, &["n"])), "{lens} lsa {w}: points");
            for s in list(want, &["pts"]) {
                let (shift, h) = (f(&list(s, &[])[0]), f(&list(s, &[])[1]));
                // the Bench curve is (shift, height); the JS pair is the same two numbers
                let hit = got
                    .iter()
                    .find(|(_, gh)| (gh - h).abs() < 1e-9)
                    .unwrap_or_else(|| panic!("{lens} lsa {w}: no point at height {h}"));
                close(hit.0, shift, &format!("{lens} lsa {w} at {h}"));
            }
        }
    }
}

/// COMPLETE 16: per field point from the center to the corner, the image height, tangential and sagittal focus and
/// distortion match the JS optics (six points: every second one of the reference's eleven).
#[test]
fn field_curvature_and_distortion_against_field_match_the_js_optics() {
    for lens in LENSES {
        let g = golden(lens);
        let st = state(lens, &[]);
        let got = list(&st, &["solved", "plots", "curv"]);
        let want = list(&g, &["curv"]);
        assert_eq!(got.len(), 6);
        for (i, (a, b)) in got.iter().zip(want).enumerate() {
            let what = format!("{lens} field point {i}");
            assert_eq!(a.get("ok"), b.get("ok"), "{what}: traced");
            for k in ["f", "h", "t", "s", "dist"] {
                close(num(a, &[k]), num(b, &[k]), &format!("{what} {k}"));
            }
        }
    }
}

// ---- 17 titled, unit-labeled axes: the plots in the page ------------------------------------------------------------

fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn count(patches: &[Patch], tag: &str) -> usize {
    patches
        .iter()
        .filter(|p| matches!(p, Patch::Create { tag: t, .. } | Patch::CreateBefore { tag: t, .. } if t == tag))
        .count()
}

/// COMPLETE 12 to 17: the workbench places each plot, and every plot's axes are titled with their unit in them.
#[test]
fn every_plot_is_placed_and_has_titled_unit_labeled_axes() {
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, sources_of(&run_files()))
        .expect("composes")
        .expect("holds a workbench");
    let views = b.views().to_vec();
    for v in [
        "design.view.fans",
        "design.view.spots",
        "design.view.mtf",
        "design.view.aberr",
    ] {
        assert!(views.iter().any(|x| x == v), "{v} in {views:?}");
    }
    assert!(b.findings().is_empty(), "{:?}", b.findings());
    let shown = b.show();
    let words = texts(&shown);
    for needle in [
        // 12: the fans, two panels
        "Ray fans: where each ray lands, relative to the chief ray",
        "Tangential (in the drawing's plane)",
        "Sagittal (across it)",
        "pupil height (mm)",
        "image-plane error (µm)",
        // 13: the spots
        "Spot diagrams: where a grid of rays across the pupil lands",
        "x (µm)",
        "y (µm)",
        "RMS ",
        "Airy disk radius",
        // 14: the MTF
        "MTF: geometric spread times the diffraction limit",
        "spatial frequency (line pairs per mm)",
        "modulation (contrast, 0 to 1)",
        "diffraction limit",
        // 15 and 16
        "Spherical aberration",
        "focus shift (mm)",
        "pupil height (mm)",
        "Field curvature",
        "image height (mm)",
        "Distortion",
        "distortion (%)",
    ] {
        assert!(words.contains(needle), "{needle:?} in the plots' text:\n{words}");
    }
    // a curve for each series: the fans (2 panels), the MTF (6 and the limit), the aberrations (LSA, 2 curvatures,
    // distortion) are polylines; the spots are dots
    assert!(count(&shown, "polyline") > 20, "{}", count(&shown, "polyline"));
    assert!(count(&shown, "circle") > 100, "{}", count(&shown, "circle"));
}
