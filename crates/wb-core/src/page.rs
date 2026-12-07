//! The page's chrome as DOM patches: the bar with the function picker, the editor and the side
//! panel with the result and the findings. The stylesheet is static (`web/host.css`); everything
//! else is decided here.

use crate::nodes::Nodes;
use wb_abi::Patch;
use wb_abi::schema::{ROOT_NODE, event};

pub const APP: u32 = 1;
pub const BAR: u32 = 2;
pub const PICKER: u32 = 4;
pub const DOWNLOAD: u32 = 5;
pub const STATUS: u32 = 6;
pub const NOTICE: u32 = 7;
pub const EDITOR: u32 = 10;
pub const RESULT: u32 = 12;
pub const FINDINGS: u32 = 14;
/// Where the live views are made (the run worker fills it; empty while the file has none).
pub const VIEWS: u32 = 16;

/// The page before any document: the bar, the editor mount, and the empty side panel.
pub fn chrome(n: &mut Nodes) {
    n.put(APP, ROOT_NODE, "div", &[("class", "wb-app")]);
    n.put(BAR, APP, "div", &[("class", "wb-bar")]);
    n.put(3, BAR, "label", &[("for", "wb-picker")]);
    n.text(3, "Function");
    n.put(
        PICKER,
        BAR,
        "select",
        &[("id", "wb-picker"), ("aria-label", "Function to run")],
    );
    n.listen(PICKER, event::CHANGE);
    n.put(
        DOWNLOAD,
        BAR,
        "button",
        &[("type", "button"), ("title", "Download this page as one file")],
    );
    n.text(DOWNLOAD, "Download page");
    n.listen(DOWNLOAD, event::CLICK);
    n.put(STATUS, BAR, "span", &[("class", "wb-status"), ("role", "status")]);
    n.put(NOTICE, APP, "div", &[("class", "wb-notice"), ("role", "alert")]);
    n.put(8, APP, "div", &[("class", "wb-main")]);
    n.put(9, 8, "div", &[("class", "wb-editor-slot")]);
    n.patches.push(Patch::Editor { id: EDITOR, parent: 9 });
    n.put(11, 8, "div", &[("class", "wb-side")]);
    n.put(VIEWS, 11, "div", &[("class", "wb-views")]);
    n.put(13, 11, "h2", &[("class", "wb-section-title")]);
    n.text(13, "Result");
    n.put(RESULT, 11, "div", &[("class", "wb-result")]);
    n.put(15, 11, "h2", &[("class", "wb-section-title")]);
    n.text(15, "Findings");
    n.put(FINDINGS, 11, "div", &[("class", "wb-findings")]);
}

/// The options of the function picker, the chosen one selected.
pub fn picker(n: &mut Nodes, functions: &[String], chosen: Option<&str>) {
    n.clear(PICKER);
    if functions.is_empty() {
        n.el_text(
            PICKER,
            "option",
            &[("disabled", ""), ("selected", "")],
            "no function without parameters",
        );
        return;
    }
    for (i, f) in functions.iter().enumerate() {
        let value = i.to_string();
        let mut attrs = vec![("value", value.as_str())];
        if Some(f.as_str()) == chosen {
            attrs.push(("selected", ""));
        }
        n.el_text(PICKER, "option", &attrs, f);
    }
}

/// One finding as a row: where, its code, the message and the tip.
pub fn finding_row(n: &mut Nodes, line: u32, col: u32, code: &str, message: &str, tip: &str) {
    let row = n.el(FINDINGS, "div", &[("class", "wb-diag")]);
    n.el_text(row, "span", &[("class", "where")], &format!("{line}:{col}"));
    n.el_text(row, "span", &[("class", "code")], code);
    let text = if tip.is_empty() {
        message.to_string()
    } else {
        format!("{message} {tip}")
    };
    n.el_text(row, "span", &[], &text);
}
