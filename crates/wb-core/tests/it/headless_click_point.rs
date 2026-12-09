//! A click reports where it happened (`[gesture.send]`): a `send` whose record has the point field gets the press's frame
//! point, as a drag's does; every other field keeps the written value, and a view with no frame sends the record as written.
//! The fixture is a scatter plot where a click adds a sample at the cursor (a workbench that is no game).

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const FIXTURE: &str = include_str!("headless_click_point.bench");

const DOWN: &str = "return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 50.0))";
const UP: &str = "return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 50.0), y: .up)";

fn scatter(extent: &str) -> Page {
    Page::open(program(
        &FIXTURE
            .replace("{{EXTENT}}", extent)
            .replace("export builder", "pub builder"),
    ))
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

#[test]
fn a_click_adds_a_sample_where_it_happened() {
    let mut page = scatter(DOWN);
    let (failed, text) = run(
        &mut page,
        "press view=plot at=25,10\nexpect out=count value=1\nexpect out=tag value=3\n",
    );
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "expect out=x value=25 within=0.5\nexpect out=y value=10 within=0.5\n",
    );
    assert!(
        !failed,
        "the sample is at the click, not at the written default: {text}"
    );
}

#[test]
fn a_second_click_lands_where_it_was_made() {
    let mut page = scatter(DOWN);
    let (failed, text) = run(&mut page, "press view=plot at=25,10\npress view=plot at=60,40\n");
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "expect out=count value=2\nexpect out=x value=60 within=0.5\nexpect out=y value=40 within=0.5\n",
    );
    assert!(!failed, "{text}");
}

#[test]
fn a_press_of_an_element_by_name_clicks_it_and_lands_its_point() {
    let mut page = scatter(DOWN);
    let (failed, text) = run(&mut page, "press el=plot/0/0\n");
    assert!(!failed, "{text}");
    // the rect fills the frame, so its middle is the frame's middle, and never the written default 7, 7
    let (failed, text) = run(
        &mut page,
        "expect out=count value=1\nexpect out=x value=50 within=0.5\nexpect out=y value=25 within=0.5\n",
    );
    assert!(!failed, "{text}");
}

#[test]
fn a_frame_whose_y_runs_up_lands_the_point_the_script_named_not_its_mirror() {
    // `at=` names a point in the view's frame units, so y up must not flip it twice (the unit test of `route_in` holds
    // the flip itself)
    let mut page = scatter(UP);
    let (failed, text) = run(&mut page, "press view=plot at=25,10\n");
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "expect out=x value=25 within=0.5\nexpect out=y value=10 within=0.5\n",
    );
    assert!(!failed, "{text}");
}

#[test]
fn a_view_with_no_frame_sends_the_record_as_written() {
    let mut page = scatter(DOWN);
    let (failed, text) = run(&mut page, "press view=bare at=25,10\n");
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "expect out=count value=1\nexpect out=tag value=4\nexpect out=x value=7\nexpect out=y value=7\n",
    );
    assert!(!failed, "no frame, so the written point stays: {text}");
}

const PART: &str = "bench 1\nuse workbench { Workbench }\nuse scatter { Scatter }\nlet a = Scatter()\npub let w = Workbench()\n  .part(a)\n  .show(.row(items: [(1, a.view.plot), (1, a.view.bare)]))\n";

#[test]
fn a_click_in_a_workbench_part_lands_its_point_too() {
    let fixture = FIXTURE
        .replace("{{EXTENT}}", DOWN)
        .replace("pub let scatter = Scatter()\n", "");
    let mut page = Page::open(wb_core::texts::Open {
        program: Some(("w.bench".into(), PART.into())),
        packages: vec![wb_core::texts::PackageDoc {
            label: "scatter".into(),
            files: vec![wb_core::texts::Doc {
                path: "scatter.bench".into(),
                bytes: fixture.into_bytes(),
            }],
        }],
        book: Vec::new(),
    });
    let (failed, text) = run(&mut page, "press view=a.plot at=25,10\n");
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "expect out=a.count value=1\nexpect out=a.x value=25 within=0.5\nexpect out=a.y value=10 within=0.5\n",
    );
    assert!(!failed, "{text}");
}
