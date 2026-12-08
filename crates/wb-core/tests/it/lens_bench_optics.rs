//! Lens Bench in Bench, its optics and its mistakes (leaf dzJcwU): `examples/lens-bench/`, a workbench file over the `lensbench` package (and the
//! scene). Each test names the items of `examples/gallery/lens-bench/COMPLETE.md` it holds. Readouts are compared with
//! the JS reference's optics (`examples/gallery/lens-bench/lensbench/optics/*.js`, by the formulas of its
//! `lensbench.runtime.js`), whose values were printed by node and are pasted here; the tolerance is 1e-6 (mm, degrees,
//! f-numbers and fractions alike): the first-order numbers are the same arithmetic, and the trace's sines and roots are
//! Bench's own, which agree with JavaScript's to the last few bits.

use super::lens_bench_fixture::{CASES, MODULES, case, close, design, notes, num, play, readout, sources, with_params};
use bench_check::check;
use bench_eval::{Budget, BuildError, Outcome, Program};
use wb_base::Value;
use wb_core::package_tests::PackageTests;

// ---- readouts against the JS reference ------------------------------------------------------------------------------

/// COMPLETE 11 and 18: the double Gauss's readouts at infinity, f/2, full frame, as the JS optics give them.
#[test]
fn the_double_gauss_readouts_match_the_js_optics_at_infinity() {
    let r = play(case("examples/double-gauss.bench"), "doubleGauss", "[]", "[]").init;
    // node: efl 99.91349033645375, bfl 65.32869292339667, ttl 93.04, epd 49.956745168226874, fnum 2, fEff 2, mag 0,
    // fovD 24.436088173990004, fovH 20.426810048412115, fovV 13.69834524104189, axial -0.28884022722451164, vign 1 1 1
    for (k, want) in [
        ("efl", 99.91349033645375),
        ("bfl", 65.32869292339667),
        ("ttl", 93.04),
        ("epd", 49.956745168226874),
        ("fnum", 2.0),
        ("fEff", 2.0),
        ("mag", 0.0),
        ("fovD", 24.436088173990004),
        ("fovH", 20.426810048412115),
        ("fovV", 13.69834524104189),
        ("axial", -0.28884022722451164),
    ] {
        close(readout(&r, k), want, k);
    }
    let vign = r
        .get("solved")
        .and_then(|s| s.get("readouts"))
        .and_then(|x| x.get("vign"))
        .and_then(Value::as_array);
    let vign: Vec<f64> = vign.expect("vign").iter().filter_map(Value::as_f64).collect();
    assert_eq!(vign, vec![1.0, 1.0, 1.0]);
}

/// COMPLETE 5, 7 and 11: at 1500 mm and f/1.4 the double Gauss cannot open that far: it says so and how far it does
/// (f/1.5956 at infinity), and the working f-number at close focus is the effective one, with the magnification.
#[test]
fn the_double_gauss_at_close_focus_and_too_wide_an_f_number_matches_the_js_optics_and_says_so() {
    let text = with_params(case("examples/double-gauss.bench"), None, 1.4, 1500.0);
    let r = play(&text, "doubleGauss", "[]", "[]").init;
    // node: efl 99.91349033645375, bfl 72.0892149508668, epd 62.61626922842093, fnum 1.5956474502173623,
    // fEff 1.7036149498907789, widest true, mag -0.0676637559623268, fovD 22.929772200764283,
    // fovH 19.15702186653306, fovV 12.837692645573599, axial -0.3420487322717918, vign 0.5135... x3
    for (k, want) in [
        ("efl", 99.91349033645375),
        ("bfl", 72.0892149508668),
        ("epd", 62.61626922842093),
        ("fnum", 1.5956474502173623),
        ("fEff", 1.7036149498907789),
        ("mag", -0.0676637559623268),
        ("fovD", 22.929772200764283),
        ("fovH", 19.15702186653306),
        ("fovV", 12.837692645573599),
        ("axial", -0.3420487322717918),
        ("objDist", 1500.0),
    ] {
        close(readout(&r, k), want, k);
    }
    assert_eq!(
        r.get("solved")
            .and_then(|s| s.get("readouts"))
            .and_then(|x| x.get("widest")),
        Some(&Value::Bool(true))
    );
    let said = notes(&r);
    assert!(
        said.iter()
            .any(|n| n == "f/1.40 is wider than this lens opens: the stop is fully open at f/1.60"),
        "{said:?}"
    );
    // asked for f/2 instead, it opens as asked and says nothing about it
    let r = play(
        &with_params(case("examples/double-gauss.bench"), None, 2.0, 1500.0),
        "doubleGauss",
        "[]",
        "[]",
    )
    .init;
    assert!(notes(&r).iter().all(|n| !n.contains("wider")), "{:?}", notes(&r));
    close(readout(&r, "fnum"), 2.0, "fnum");
}

/// COMPLETE 6, 7 and 11: the triplet at 400 mm on APS-C (picked as a format, one click) matches the JS optics, and
/// at infinity full frame too, with its corner vignetting.
#[test]
fn the_triplet_readouts_match_the_js_optics_on_a_picked_format_and_at_infinity() {
    let r = play(case("examples/triplet.bench"), "triplet", "[]", "[]").init;
    // node: efl 50.00340507754251, bfl 42.42494627059326, ttl 17.9452, epd 14.286687165012145, fnum 3.5,
    // fovD 46.79342624810255, fovH 39.598122529484996, fovV 26.991729893297684, axial -0.08407699788541834,
    // vign [1, 0.8378378378378378, 0.5405405405405406]
    for (k, want) in [
        ("efl", 50.00340507754251),
        ("bfl", 42.42494627059326),
        ("ttl", 17.9452),
        ("epd", 14.286687165012145),
        ("fnum", 3.5),
        ("fovD", 46.79342624810255),
        ("fovH", 39.598122529484996),
        ("fovV", 26.991729893297684),
        ("axial", -0.08407699788541834),
    ] {
        close(readout(&r, k), want, k);
    }
    let vign: Vec<f64> = r
        .get("solved")
        .and_then(|s| s.get("readouts"))
        .and_then(|x| x.get("vign"))
        .and_then(Value::as_array)
        .expect("vign")
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    for (got, want) in vign.iter().zip([1.0, 0.8378378378378378, 0.5405405405405406]) {
        close(*got, want, "vign");
    }
    // node, sensor 28.35, f/3.5, 400 mm: bfl 49.320128969689094, fEff 3.982629921090596, mag -0.13789426316874165,
    // fovD 27.978362193793885, fovH 23.421592899271882, fovV 15.735864274385774, axial -0.1100672237554079,
    // vign [1, 1, 0.8918918918918919]
    let near = with_params(case("examples/triplet.bench"), None, 3.5, 400.0);
    let r = play(&near, "triplet", r#"[{"value": "apsC"}]"#, "[]").stepped;
    for (k, want) in [
        ("sensorDiag", 28.35),
        ("bfl", 49.320128969689094),
        ("fEff", 3.982629921090596),
        ("mag", -0.13789426316874165),
        ("fovD", 27.978362193793885),
        ("fovH", 23.421592899271882),
        ("fovV", 15.735864274385774),
        ("axial", -0.1100672237554079),
    ] {
        close(readout(&r, k), want, k);
    }
}

/// COMPLETE 6: each standard format by its pick, and any diagonal by the Program's `sensor`, which overrides the pick
/// (there is no `custom` format: a diagonal of the Program's own is the custom one); the field of view follows.
#[test]
fn a_sensor_format_pick_sets_the_diagonal_and_the_field_of_view_follows() {
    let text = case("examples/double-gauss.bench");
    let mut last = f64::INFINITY;
    for (format, diag) in [
        ("medium", 55.0),
        ("fullFrame", 43.27),
        ("apsC", 28.35),
        ("microFourThirds", 21.64),
        ("oneInch", 15.86),
    ] {
        let r = play(text, "doubleGauss", &format!(r#"[{{"value": "{format}"}}]"#), "[]").stepped;
        close(readout(&r, "sensorDiag"), diag, format);
        let fov = readout(&r, "fovD");
        assert!(fov < last, "{format}: a smaller sensor sees less ({fov} after {last})");
        last = fov;
    }
    let custom = play(
        &with_params(text, Some(30.0), 2.0, 1000000.0),
        "doubleGauss",
        r#"[{"value": "apsC"}]"#,
        "[]",
    )
    .stepped;
    close(
        readout(&custom, "sensorDiag"),
        30.0,
        "a diagonal the Program sets overrides the format picked",
    );
}

/// COMPLETE 7: from close focus to infinity the image plane moves back and the magnification grows; at the param's
/// top value the object is at infinity.
#[test]
fn the_object_distance_moves_the_image_plane_and_sets_the_magnification() {
    let text = case("examples/double-gauss.bench");
    let at = |d: f64| play(&with_params(text, None, 2.0, d), "doubleGauss", "[]", "[]").init;
    let far = at(1000000.0);
    close(readout(&far, "objDist"), 0.0, "infinity");
    close(readout(&far, "mag"), 0.0, "no magnification at infinity");
    let mut img = readout(&far, "imgZ");
    let mut mag = 0.0;
    for d in [5000.0, 1500.0, 500.0, 300.0] {
        let r = at(d);
        let z = readout(&r, "imgZ");
        let m = readout(&r, "mag").abs();
        assert!(z > img, "{d} mm: the image plane moves back ({z} after {img})");
        assert!(m > mag, "{d} mm: the magnification grows ({m} after {mag})");
        img = z;
        mag = m;
    }
}

/// COMPLETE 8: one wavelength traces the d line; F, d and C trace three, each ray tagged with its wavelength.
#[test]
fn one_wavelength_or_three_are_traced() {
    let waves_of = |v: &Value| -> Vec<f64> {
        v.get("solved")
            .and_then(|s| s.get("rays"))
            .and_then(Value::as_array)
            .expect("rays")
            .iter()
            .map(|r| num(r, &["wave"]))
            .collect()
    };
    let text = case("examples/achromat.bench");
    let one = play(text, "achromat", "[]", r#"[{"value": "d"}]"#).stepped;
    let three = play(text, "achromat", "[]", r#"[{"value": "fdc"}]"#).stepped;
    let w1 = waves_of(&one);
    let w3 = waves_of(&three);
    assert!(!w1.is_empty() && w1.iter().all(|w| *w == 1.0), "{w1:?}");
    assert_eq!(w3.len(), 3 * w1.len());
    for w in [0.0, 1.0, 2.0] {
        assert!(w3.contains(&w), "{w} in {w3:?}");
    }
}

/// COMPLETE 18: the five starting designs build and trace, each with the focal length its comment gives.
#[test]
fn the_five_starting_designs_build_and_trace() {
    for (path, name, efl) in [
        ("examples/singlet.bench", "singlet", 100.0),
        ("examples/achromat.bench", "achromat", 100.0),
        ("examples/triplet.bench", "triplet", 50.0),
        ("examples/sonnar.bench", "sonnar", 100.0),
        ("examples/double-gauss.bench", "doubleGauss", 100.0),
    ] {
        let r = play(case(path), name, "[]", "[]").init;
        let got = readout(&r, "efl");
        assert!((got - efl).abs() / efl < 0.1, "{name}: EFL {got}, about {efl}");
        assert!(notes(&r).is_empty(), "{name} has no problems: {:?}", notes(&r));
    }
}

// ---- bad designs and mistakes -----------------------------------------------------------------------------------

/// The warnings a design's build gives, by code and message.
fn warnings(text: &str) -> Vec<(String, String)> {
    let ck = check("t.bench", text, &sources());
    match Program::build(&ck, Budget::default()) {
        Ok(b) => b.warnings.into_iter().map(|w| (w.code, w.message)).collect(),
        Err(_) => panic!("does not build"),
    }
}

/// COMPLETE 21: a bad design never stops the run: each says what is wrong and where, in the check's warnings and the
/// run's notes, and the views still have a state to draw.
#[test]
fn a_bad_design_says_what_is_wrong_and_where_and_never_stops_the_run() {
    let cases: [(&str, &str, &str); 6] = [
        (
            "unknown glass",
            "  .surface(radius: 0, t: 5.0, semi: 8.0, stop: true)\n  .surface(radius: 60.0, t: 5.0, semi: 12.0, glass: \"N-UNOBTAINIUM\")\n  .surface(radius: -60.0, semi: 12.0)\n",
            "glass \"N-UNOBTAINIUM\" is not in the catalog: traced as BK7",
        ),
        (
            "crossing surfaces",
            "  .surface(radius: 0, t: 5.0, semi: 8.0, stop: true)\n  .surface(radius: 30.0, t: 1.0, semi: 12.0, glass: \"BK7\")\n  .surface(radius: -30.0, semi: 12.0)\n",
            "surfaces 2 and 3 cross",
        ),
        (
            "a sphere that cannot reach its edge",
            "  .surface(radius: 0, t: 5.0, semi: 8.0, stop: true)\n  .surface(radius: 10.0, t: 8.0, semi: 12.0, glass: \"BK7\")\n  .surface(radius: -60.0, semi: 12.0)\n",
            "radius 10 cannot reach the semi-diameter 12",
        ),
        (
            "total internal reflection",
            "  .surface(radius: 0, t: 1.0, semi: 7.5, stop: true)\n  .surface(radius: 0, t: 6.0, semi: 7.5, glass: \"LaSF9\")\n  .surface(radius: -8.0, semi: 7.9)\n",
            "surface 3: a ray is lost by total internal reflection",
        ),
        (
            "a diverging lens",
            "  .surface(radius: 0, t: 5.0, semi: 8.0, stop: true)\n  .surface(radius: -60.0, t: 3.0, semi: 12.0, glass: \"BK7\")\n  .surface(radius: 60.0, semi: 12.0)\n",
            "the lens diverges",
        ),
        (
            "an afocal plate",
            "  .surface(radius: 0, t: 5.0, semi: 8.0, stop: true)\n  .surface(radius: 0, t: 5.0, semi: 12.0, glass: \"BK7\")\n  .surface(radius: 0, semi: 12.0)\n",
            "the lens is afocal",
        ),
    ];
    for (what, surfaces, says) in cases {
        let text = design("bad", surfaces).replace("param(4.0, in: 0.7", "param(0.8, in: 0.7");
        let r = play(&text, "bad", "[]", "[]").init;
        let said = notes(&r);
        assert!(said.iter().any(|n| n.contains(says)), "{what}: {said:?}");
    }
    // the check says the geometry and the glass where they are, as warnings: the design still builds
    let w = warnings(&design(
        "bad",
        "  .surface(radius: 0, t: 5.0, semi: 8.0, stop: true)\n  .surface(radius: 30.0, t: 1.0, semi: 12.0, glass: \"N-UNOBTAINIUM\")\n  .surface(radius: -30.0, semi: 12.0)\n",
    ));
    let codes: Vec<&str> = w.iter().map(|(c, _)| c.as_str()).collect();
    assert!(
        codes.contains(&"unknownGlass") && codes.contains(&"surfacesCross"),
        "{w:?}"
    );
}

/// The problems a refused design's build gives: code, message.
fn refused(text: &str) -> Vec<(String, String)> {
    let ck = check("t.bench", text, &sources());
    let errors: Vec<(String, String)> = ck
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.severity == wb_base::Severity::Error)
        .map(|d| {
            (
                d.diagnostic.code.clone(),
                format!("{} ({})", d.diagnostic.message, d.diagnostic.tip),
            )
        })
        .collect();
    if !errors.is_empty() {
        return errors;
    }
    match Program::build(&ck, Budget::default()) {
        Ok(_) => Vec::new(),
        Err(BuildError::Problems(p)) => p
            .into_iter()
            .map(|x| (x.code, format!("{} ({})", x.message, x.tip.unwrap_or_default())))
            .collect(),
        Err(BuildError::Run(e)) => panic!("stopped: {e:?}"),
    }
}

/// COMPLETE 22: each mistake in the text is refused with a message and a fix, by its code.
#[test]
fn each_mistake_in_the_text_is_refused_with_a_message_and_a_fix() {
    for (path, code, says) in [
        (
            "refusals/nostop.bench",
            "noStop",
            "write `stop: true` on one flat surface",
        ),
        (
            "refusals/curvedstop.bench",
            "curvedStop",
            "surface 1: the stop must be flat",
        ),
        ("refusals/nothickness.bench", "missingThickness", "add `t: <mm>`"),
        ("refusals/noparam.bench", "A064", "`fnumber`"),
        ("refusals/toomany.bench", "tooManySurfaces", "remove 1 surface calls"),
    ] {
        let found = refused(case(path));
        assert!(
            found.iter().any(|(c, m)| c == code && m.contains(says)),
            "{path}: {code} saying {says:?} in {found:?}"
        );
    }
    // the starting designs are not refused
    assert!(refused(case("examples/double-gauss.bench")).is_empty());
}

/// COMPLETE 18 and 22: the package's own Tests row: the five designs build and the five refusals are refused by
/// their codes, the language's own (`noStop`) and the kit's (`A064`) alike.
#[test]
fn the_packages_tests_pass_every_example_and_refusal() {
    let mut files: Vec<(String, String)> = MODULES
        .iter()
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect();
    files.extend(CASES.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())));
    let mut t = PackageTests::plan("lensbench", &files).expect("a plan");
    while t.pending() {
        t.step();
    }
    let rows = t.rows();
    assert_eq!(rows.len(), 10);
    for r in rows {
        assert_eq!(r.pass, Some(true), "{}: {}", r.path, r.detail);
    }
    assert_eq!(t.presets().len(), 5, "the five starting designs are the presets");
}

// ---- the prescription table and the catalog -----------------------------------------------------------------------

/// COMPLETE 4: the catalog holds at least 25 real glasses, each with nd and vd.
#[test]
fn the_glass_catalog_holds_at_least_25_glasses_with_nd_and_vd() {
    let text = "bench 1\nuse \"lensbench\" { GLASSES }\nfn count() -> int { return GLASSES.count }\n\
                fn bk7() -> String { let g = GLASSES.find((g) => g.name == \"BK7\")\n  return \"{g?.nd ?? 0.0} {g?.vd ?? 0.0}\" }\n";
    let ck = check("t.bench", text, &sources());
    let mut prog = Program::new(&ck, Budget::default()).expect("runs");
    match prog.call("count", vec![]) {
        Ok(Outcome::Value(v)) => assert!(v.show().parse::<i64>().expect("a count") >= 25, "{}", v.show()),
        other => panic!("{other:?}"),
    }
    match prog.call("bk7", vec![]) {
        Ok(Outcome::Value(v)) => assert_eq!(v.show(), "\"1.5168 64.17\""),
        other => panic!("{other:?}"),
    }
}
