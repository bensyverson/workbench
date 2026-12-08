//! A panel's `bind` slider reads its bounds and value through the Grip host, the one reader a Grip
//! drag takes its own from (leaf p8UBsO): the type's range for a field, a param's `in:` range for a
//! param, the literal the text holds as the value.

use super::rig::Rig;
use wb_ui::grips::slider_state;
use wb_ui::panel_read::SliderState;

#[test]
fn a_ranged_field_gives_its_type_range_and_the_literal_the_text_holds() {
    let mut rig = Rig::new();
    let got = slider_state(&mut rig.host(), "lens.gap");
    assert_eq!(
        got,
        Some(SliderState {
            min: 0.0,
            max: 5.0,
            value: 1.5,
            step: None
        })
    );
}

#[test]
fn a_param_gives_its_in_range_not_the_types() {
    let mut rig = Rig::new();
    let got = slider_state(&mut rig.host(), "lens.speed.value");
    assert_eq!(
        got,
        Some(SliderState {
            min: 0.0,
            max: 10.0,
            value: 2.0,
            step: None
        })
    );
}

#[test]
fn a_whole_number_target_steps_by_one() {
    let mut rig = Rig::new();
    let got = slider_state(&mut rig.host(), "lens.count").expect("a state");
    assert_eq!((got.min, got.max, got.value, got.step), (1.0, 9.0, 3.0, Some(1.0)));
}

/// An `int` with no range is held to its width by the write-back (kgaLOW): the slider spans that, by whole steps,
/// instead of drawing 0 to 1 and writing only 0 or 1.
#[test]
fn an_unbounded_int_gives_its_width_and_steps_by_one() {
    let mut rig = Rig::new();
    let got = slider_state(&mut rig.host(), "lens.steps").expect("a state");
    assert_eq!(
        (got.min, got.max, got.value, got.step),
        (-2147483648.0, 2147483647.0, 4.0, Some(1.0))
    );
}

#[test]
fn a_target_with_no_range_or_no_place_gives_none() {
    let mut rig = Rig::new();
    assert_eq!(
        slider_state(&mut rig.host(), "lens.surface[0].thickness"),
        None,
        "no range to draw a slider over"
    );
    assert_eq!(slider_state(&mut rig.host(), "lens.nothing"), None, "no such place");
}
