//! The survey and the two cameras as gallery entries (`examples/survey`, `examples/virtual-camera`,
//! `examples/designed-camera`), driven through the headless page as a person would. The virtual camera's items are
//! `examples/gallery/virtual-camera/COMPLETE.md`; the survey's behavior is the retired JS survey's (`js-gallery-final`).

use super::headless_page::example;
use wb_core::headless::{Page, batch_text};

fn open(dir: &str, entry: &str) -> Page {
    Page::open(example(dir, entry))
}

/// Runs `script` and demands that every line passes.
fn run(page: &mut Page, script: &str) {
    let b = page.run_script(script);
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn the_survey_opens_with_no_diagnostics_and_five_samples() {
    let mut page = open("survey", "survey.bench");
    run(
        &mut page,
        "wait for=0.1\ndiagnostics\nexpect text=ground has=\"5 of 5 samples left on 160 by 100 m\"\nexpect text=log has=\"0 found, 0 points, 5 left\"\n",
    );
}

#[test]
fn driving_the_rover_over_a_sample_takes_it_and_tells_the_tally() {
    let mut page = open("survey", "survey.bench");
    run(
        &mut page,
        "key code=ArrowRight for=0.6\nwait for=0.2\nexpect text=scout has=\"at (39.0, 50.0) m, 19 m driven\"\n\
         expect text=ground has=\"4 of 5 samples left\"\nexpect text=log has=\"1 found, 2 points, 4 left\"\n",
    );
}

#[test]
fn the_letter_keys_drive_too_and_the_rover_stops_at_the_field_edge() {
    let mut page = open("survey", "survey.bench");
    run(
        &mut page,
        "key code=KeyA for=3\nwait for=0.2\nexpect text=scout has=\"at (0.0, 50.0) m, 20 m driven\"\n",
    );
}

#[test]
fn the_virtual_camera_opens_clean_with_the_lens_and_the_scene() {
    let mut page = open("virtual-camera", "virtual-camera.bench");
    run(
        &mut page,
        "diagnostics\nexpect text=camera has=\"focal 70 mm, f/1.4, focus 1.50 m, sensor 36.0 mm\"\n\
         expect text=stage has=\"sharp 1.22 m to 1.95 m\"\nexpect text=stage has=\"ball: at (0.06, 0.45, 1.50) m, sharp\"\n",
    );
}

#[test]
fn stopping_down_sharpens_and_a_longer_lens_shallows_the_focus() {
    let mut page = open("virtual-camera", "virtual-camera.bench");
    run(
        &mut page,
        "control name=camera.aperture value=16\nwait for=0.1\nexpect text=stage has=\"sharp 0.41 m to infinity\"\n\
         control name=camera.aperture value=1.4\ncontrol name=camera.focal value=135\nwait for=0.1\n\
         expect text=stage has=\"sharp 1.42 m to 1.59 m\"\n",
    );
}

#[test]
fn a_tap_on_the_picture_or_a_focus_button_moves_the_lens_focus() {
    let mut page = open("virtual-camera", "virtual-camera.bench");
    run(
        &mut page,
        "press at=48,24 view=stage.picture\nwait for=0.2\nexpect text=camera has=\"focus 12.00 m\"\n",
    );
    run(
        &mut page,
        "control name=camera.focus value=2.4\nwait for=0.1\nexpect text=camera has=\"focus 2.40 m\"\n",
    );
}

#[test]
fn the_keys_rack_the_focus_while_held_and_step_the_stops() {
    let mut page = open("virtual-camera", "virtual-camera.bench");
    run(
        &mut page,
        "key code=KeyD for=1/30\nwait for=0.1\nexpect text=camera has=\"focus 1.55 m\"\n\
         key code=KeyE\nwait for=0.1\nexpect text=camera has=\"f/2.0\"\n",
    );
}

#[test]
fn dragging_a_shape_writes_its_line_and_keeps_the_lens_as_it_was_set() {
    let mut page = open("virtual-camera", "virtual-camera.bench");
    run(
        &mut page,
        "control name=camera.focus value=2.4\nwait for=0.1\ndrag grip=stage.shape[0].x to=-1.0,2.0\nwait for=0.1\n\
         expect text=stage has=\"card: at (-1.00, 0.42, 2.00) m\"\nexpect text=camera has=\"focus 2.40 m\"\n",
    );
}

#[test]
fn the_designed_camera_photographs_the_scene_through_the_traced_lens() {
    let mut page = open("designed-camera", "designed-camera.bench");
    run(
        &mut page,
        "expect text=stage has=\"focus 1.50 m\"\nexpect out=design.camera has=\"1500\"\n\
         set param=fnumber value=8\nwait for=0.2\nexpect out=design.camera has=\"\\\"aperture\\\":8\"\n",
    );
}

#[test]
fn a_tap_on_the_designed_camera_refocuses_the_traced_lens() {
    let mut page = open("designed-camera", "designed-camera.bench");
    run(
        &mut page,
        "press at=48,24 view=stage.picture\nwait for=0.2\nexpect out=design.camera has=\"12000\"\n",
    );
}
