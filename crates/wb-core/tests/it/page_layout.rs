//! Page layout in Bench (examples/page-layout/), opened by the page's own core and driven as `wb run` drives it. Each
//! test names the item of `examples/page-layout/COMPLETE.md` it holds. The expected counts are what the retired JS
//! setter (`git show f17fc1ef:examples/gallery/page-layout/setter/layout.js`) gives for the same text, widths and
//! settings, so the rewrite is held to what the sketch did. What a person's eyes judge is held by a screenshot.

use wb_core::headless::{Batch, Page, batch_text};
use wb_core::texts::Open;

use super::headless_page::example;

fn open() -> Open {
    example("page-layout", "page-layout.bench")
}

/// Runs a script on a fresh page; every command must be ok.
fn run(script: &str) -> Batch {
    let mut page = Page::open(open());
    let b = page.run_script(script);
    let (_, failed, cascaded) = b.counts();
    assert_eq!((failed, cascaded), (0, 0), "{}", batch_text(&b));
    b
}

/// One settle of the clock: a frame steps the parts and the layout follows.
const SETTLE: &str = "wait for=0.1\n";

#[test]
fn it_opens_with_no_findings_and_every_pane_fits() {
    run("diagnostics\nlayouts size=1400x900\n");
}

#[test]
fn a_wrong_expectation_fails_so_the_others_mean_something() {
    let mut page = Page::open(open());
    let b = page.run_script(&format!("{SETTLE}expect out=book.lines value=18\n"));
    assert_eq!(b.counts().1, 1, "{}", batch_text(&b));
}

#[test]
fn typing_reflows_the_lines_and_pages() {
    // COMPLETE 1
    run(&format!(
        "{SETTLE}expect out=book.pages value=1\nexpect out=book.lines value=17\n\
         control name=book.write value=\"One short note.\"\n{SETTLE}\
         expect out=book.lines value=1\nexpect out=book.pages value=1\n\
         control name=book.write value=\"One two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty.\"\n{SETTLE}\
         expect out=book.lines above=1\n"
    ));
}

#[test]
fn the_measure_and_page_height_follow_a_slider_or_a_drag_and_write_the_program() {
    // COMPLETE 2: the numbers are the JS setter's for 90 pt, and for a 100 pt page.
    run(&format!(
        "{SETTLE}control name=book.measure value=90\n{SETTLE}expect out=book.lines value=41\nexpect out=book.pages value=2\n\
         control name=book.measure value=230\ncontrol name=book.height value=100\n{SETTLE}expect out=book.pages value=3\n\
         expect text=book has=\"7, 6, 4 to a page\"\n"
    ));
    let mut page = Page::open(open());
    let b = page.run_script(&format!(
        "{SETTLE}drag grip=book.measure by=-100,0\n{SETTLE}expect out=book.lines above=17\n"
    ));
    assert_eq!(b.counts().1, 0, "{}", batch_text(&b));
    assert!(
        batch_text(&b).contains(".measure(130"),
        "the drag writes the Program:\n{}",
        batch_text(&b)
    );
    run(&format!(
        "{SETTLE}drag grip=book.height by=0,-200\n{SETTLE}expect out=book.pages above=1\n"
    ));
}

#[test]
fn faces_with_different_widths_reflow_the_text() {
    // COMPLETE 3: the typewriter's 600-wide characters make 24 lines on 2 pages.
    run(&format!(
        "{SETTLE}press el=font.specimen/0/typewriter\n{SETTLE}expect out=book.lines value=24\nexpect out=book.pages value=2\n\
         press el=font.specimen/0/grotesk\n{SETTLE}expect out=book.lines above=17\n\
         press el=font.specimen/0/roman\n{SETTLE}expect out=book.lines value=17\n"
    ));
}

#[test]
fn the_face_adjusts_in_width_tracking_line_spacing_and_word_space() {
    // COMPLETE 4
    run(&format!(
        "{SETTLE}control name=font.widen value=1.3\n{SETTLE}expect out=book.lines above=17\ncontrol name=font.widen value=1.0\n{SETTLE}expect out=book.lines value=17\n\
         control name=font.tracking value=100\n{SETTLE}expect out=book.lines above=17\ncontrol name=font.tracking value=0\n\
         control name=font.leading value=2.0\n{SETTLE}expect out=book.pages value=2\ncontrol name=font.leading value=1.0\n\
         control name=font.wordspace value=3.0\n{SETTLE}expect out=book.lines above=17\ncontrol name=font.wordspace value=1.0\n{SETTLE}expect out=book.lines value=17\n"
    ));
}

#[test]
fn one_characters_width_moves_every_line_that_uses_it() {
    // COMPLETE 5: 600 more on `e` makes 20 lines with the loosest justified space x4.88, as the sketch does.
    run(&format!(
        "{SETTLE}press el=font.specimen/4/101\ncontrol name=font.nudge value=600\n{SETTLE}\
         expect out=book.lines value=20\nexpect text=book has=\"x4.88\"\nexpect text=font has=\"1 nudged\"\n\
         press el=font.specimen/3/0\n{SETTLE}expect out=book.lines value=17\nexpect text=font has=\"0 nudged\"\n\
         press el=font.specimen/4/101\ncontrol name=font.nudge value=600\npress el=font.specimen/3/1\n{SETTLE}expect text=font has=\"0 nudged\"\n"
    ));
}

#[test]
fn size_alignment_indent_and_gap_change_the_setting_as_the_sketch_does() {
    // COMPLETE 6: 20 pt type is 28 lines on 3 pages; the gap on a 100 pt page makes 4 pages; centered lines
    // are ragged on both sides, 17.4 pt on average; margin sets the sheet and not the lines.
    run(&format!(
        "{SETTLE}control name=book.size value=20\n{SETTLE}expect out=book.lines value=28\nexpect out=book.pages value=3\ncontrol name=book.size value=11\n\
         control name=book.align value=.center\n{SETTLE}expect text=book has=\"raggedness 17 pt\"\n\
         control name=book.align value=.right\n{SETTLE}expect text=book has=\"raggedness 17 pt\"\n\
         control name=book.align value=.left\ncontrol name=book.measure value=150\ncontrol name=book.height value=80\n{SETTLE}\
         expect out=book.lines value=24\nexpect out=book.pages value=5\nexpect text=book has=\"raggedness 11 pt\"\n\
         control name=book.align value=.justify\ncontrol name=book.measure value=230\ncontrol name=book.height value=100\ncontrol name=book.gap value=2.0\n{SETTLE}\
         expect out=book.pages value=4\nexpect text=book has=\"4, 5, 4, 4 to a page\"\n\
         control name=book.gap value=0.0\ncontrol name=book.indent value=0\ncontrol name=book.margin value=10\ncontrol name=book.height value=300\n{SETTLE}expect out=book.pages value=1\n"
    ));
}

#[test]
fn first_fit_and_balanced_breaking_compare() {
    // COMPLETE 7: at 90 pt justified, the loosest space is x10.96 balanced and x14.28 first fit.
    run(&format!(
        "{SETTLE}control name=book.measure value=90\n{SETTLE}expect text=book has=\"x10.96\"\n\
         control name=book.breaks value=.firstfit\n{SETTLE}expect text=book has=\"x14.28\"\nexpect out=book.lines value=41\n"
    ));
}

#[test]
fn no_lone_first_or_last_line_on_a_page_unless_switched_off() {
    // COMPLETE 8: on a 100 pt page the sketch holds 7, 6, 4 lines with the rule and 7, 7, 3 without it.
    run(&format!(
        "{SETTLE}control name=book.height value=100\n{SETTLE}expect text=book has=\"7, 6, 4 to a page\"\n\
         control name=book.keep value=false\n{SETTLE}expect text=book has=\"7, 7, 3 to a page\"\n"
    ));
}

#[test]
fn a_word_longer_than_the_measure_breaks_with_a_hyphen() {
    // COMPLETE 9: at 60 pt one word is cut, and the text takes 64 lines on 3 pages, as the sketch gives.
    run(&format!(
        "{SETTLE}control name=book.measure value=60\n{SETTLE}expect text=book has=\"1 broken words\"\nexpect out=book.lines value=64\nexpect out=book.pages value=3\n"
    ));
}

#[test]
fn the_pages_are_drawn_as_text_at_the_laid_out_places_with_the_facts() {
    // COMPLETE 10
    let mut page = Page::open(open());
    let b = page.run_script(&format!("{SETTLE}print pane=book.proof\n"));
    let t = batch_text(&b);
    assert!(t.contains("1 page, 17 lines"), "{t}");
    assert!(t.contains("lighthouse"), "{t}");
}

#[test]
fn a_mistake_in_a_face_is_refused_where_it_is_written() {
    // COMPLETE 13: two faces with one title, and a start that names none.
    let mut twice = open();
    let (name, text) = twice.program.take().expect("the entry");
    twice.program = Some((
        name.clone(),
        text.replacen("Cut().title(\"grotesk\")", "Cut().title(\"roman\")", 1),
    ));
    let b = Page::open(twice).run_script("diagnostics\n");
    assert!(batch_text(&b).contains("declared twice"), "{}", batch_text(&b));
    let mut start = open();
    let (name, text) = start.program.take().expect("the entry");
    start.program = Some((name, text.replacen(".start(\"roman\")", ".start(\"gothic\")", 1)));
    let b = Page::open(start).run_script("diagnostics\n");
    assert!(batch_text(&b).contains("no face is titled"), "{}", batch_text(&b));
}
