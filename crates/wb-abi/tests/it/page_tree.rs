//! A workbench file's page tree, as a report carries it to the editor core (version 12, leaf 4jWnye).

use wb_abi::{PageCell, RunDecodeError, RunReport};

fn camera() -> PageCell {
    PageCell::Row(vec![
        (10_000, PageCell::Pane("design".into())),
        (
            4_000,
            PageCell::Column(vec![
                (3_000, PageCell::Pane("stage".into())),
                (1_000, PageCell::Pane(".controls".into())),
            ]),
        ),
    ])
}

#[test]
fn a_report_carries_the_page_tree_of_a_workbench_and_none_otherwise() {
    let r = RunReport {
        views: Some(vec!["design".into(), "stage".into(), ".controls".into()]),
        page: Some(camera()),
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&r.encode()), Ok(r));
    let tabs = RunReport {
        page: Some(PageCell::Tabs(vec![
            PageCell::Pane("a".into()),
            PageCell::Pane(".editor".into()),
        ])),
        ..RunReport::default()
    };
    assert_eq!(RunReport::decode(&tabs.encode()), Ok(tabs));
    let plain = RunReport::default();
    assert_eq!(RunReport::decode(&plain.encode()).map(|r| r.page), Ok(None));
}

#[test]
fn a_page_tree_with_an_unknown_cell_is_refused() {
    let r = RunReport {
        page: Some(PageCell::Pane("a".into())),
        ..RunReport::default()
    };
    let mut bytes = r.encode();
    // the cell's tag is the word before the pane's name (its length, then its one byte), and the report's last word is the
    // count of the Programs it lists (none here)
    let tag_at = bytes.len() - 9 - 4;
    bytes[tag_at] = 9;
    assert_eq!(RunReport::decode(&bytes), Err(RunDecodeError::Corrupt("page cell")));
}
