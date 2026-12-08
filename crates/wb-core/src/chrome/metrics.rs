//! What the chrome takes of the window, in CSS pixels, so a host with no browser can say how big each pane is (the
//! layouts command of `wb run`). The sizes are the stylesheet's (`web/host.css`); a test holds the stylesheet to them,
//! as it holds `panel_style()`. They are what one row of each strip takes: a bar or a tab strip that wraps is taller
//! in the page, so a pane's height here is an upper bound.

use super::dock_model::{Dir, Layout, Node, PaneId, Tile};

pub use super::dock_draw::NARROW_PX;

/// The page's text: `font: 14px/1.4`.
pub const FONT_PX: f64 = 14.0;
pub const LINE_HEIGHT: f64 = 1.4;
const LINE_PX: f64 = FONT_PX * LINE_HEIGHT;

/// `.wb-bar`: its vertical padding, and the 1 px rule under it. Its controls are `select` and `button` with 3 px of
/// padding and the browser's 2 px border.
pub const BAR_PAD_Y: f64 = 8.0;
pub const BAR_CONTROL_PAD_Y: f64 = 3.0;
const CONTROL_BORDER: f64 = 2.0;
pub const RULE_PX: f64 = 1.0;
/// One row of the bar.
pub const BAR_PX: f64 = 2.0 * BAR_PAD_Y + LINE_PX + 2.0 * BAR_CONTROL_PAD_Y + CONTROL_BORDER + RULE_PX;

/// `.wb-tab`: its vertical padding; `.wb-strip` adds the 1 px rule under the tabs.
pub const TAB_PAD_Y: f64 = 5.0;
/// One row of a tile's tab strip.
pub const TAB_STRIP_PX: f64 = 2.0 * TAB_PAD_Y + LINE_PX + RULE_PX;

/// `.wb-gutter`: the bar between two tiles.
pub const GUTTER_PX: f64 = 6.0;

/// `.wb-pane`: the padding round what a pane holds (the editor's is 0).
pub const PANE_PAD: f64 = 12.0;

/// `.wb-section-bar`, the one-column layout's title bar: its vertical padding, and the close button's 18 px line.
pub const SECTION_BAR_PAD_Y: f64 = 4.0;
pub const SECTION_CLOSE_PX: f64 = 18.0;
/// A section's title bar, with the rule under it, and the rule under the section.
pub const SECTION_BAR_PX: f64 = 2.0 * SECTION_BAR_PAD_Y + SECTION_CLOSE_PX + 2.0 * RULE_PX;

/// `.wb-dock.narrow .wb-pane-editor { height: 60vh }`.
pub const NARROW_EDITOR_VH: f64 = 0.6;

/// `.wb-view-pane .wb-panel { min-height: 160px }`: a panel in a pane as tall as its content is this tall.
pub const PANEL_MIN_PX: f64 = 160.0;
/// `.wb-view-pane .wb-panel { border: 1px solid }`, on a border-box: the solver's cell is inside it, on every side.
pub const PANEL_BORDER_PX: f64 = 1.0;

/// What a pane has: the box its tile (or section) body gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneSize {
    pub pane: PaneId,
    pub w: f64,
    /// `None`: the pane is as tall as its content (a section of the one-column layout).
    pub h: Option<f64>,
    /// Whether the pane is on screen: its tile's active tab, or any section. The others are hidden tabs, sized as
    /// they will be when chosen.
    pub shown: bool,
}

/// The panes of a window of `w` by `h` px.
#[derive(Clone, Debug, PartialEq)]
pub struct Arranged {
    /// At or under [`NARROW_PX`]: one column of sections.
    pub narrow: bool,
    pub panes: Vec<PaneSize>,
}

/// Where every pane of `layout` is put in a window of `w` by `h`: the bar on top, then the dock. `editor` names the pane
/// the one-column layout gives a fixed height.
pub fn arrange(layout: &Layout, w: f64, h: f64, editor: PaneId) -> Arranged {
    let narrow = w <= f64::from(NARROW_PX);
    let mut panes = Vec::new();
    if narrow {
        for pane in layout.open_views() {
            let h = (pane == editor).then_some(h * NARROW_EDITOR_VH);
            panes.push(PaneSize {
                pane,
                w,
                h,
                shown: true,
            });
        }
    } else if let Some(root) = &layout.root {
        place(root, w, (h - BAR_PX).max(0.0), &mut panes);
    }
    Arranged { narrow, panes }
}

fn place(node: &Node, w: f64, h: f64, out: &mut Vec<PaneSize>) {
    match node {
        Node::Tile(t) => tile(t, w, h, out),
        Node::Split(s) => {
            let gutters = GUTTER_PX * s.kids.len().saturating_sub(1) as f64;
            let (along, across) = if s.dir == Dir::Row { (w, h) } else { (h, w) };
            let free = (along - gutters).max(0.0);
            for (kid, share) in s.kids.iter().zip(&s.sizes) {
                let size = (free * share).floor();
                if s.dir == Dir::Row {
                    place(kid, size, across, out);
                } else {
                    place(kid, across, size, out);
                }
            }
        }
    }
}

fn tile(t: &Tile, w: f64, h: f64, out: &mut Vec<PaneSize>) {
    let body = (h - TAB_STRIP_PX).max(0.0);
    for &pane in &t.views {
        out.push(PaneSize {
            pane,
            w,
            h: Some(body),
            shown: t.active == Some(pane),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSS: &str = include_str!("../../../../web/host.css");

    /// The declarations of the rule whose selector is exactly `selector`.
    fn rule(selector: &str) -> &'static str {
        let at = CSS
            .lines()
            .position(|l| l.starts_with(&format!("{selector} {{")))
            .unwrap_or_else(|| panic!("web/host.css has no rule `{selector}`"));
        let line = CSS.lines().nth(at).unwrap();
        line.split_once('{').unwrap().1.split('}').next().unwrap()
    }

    fn holds(selector: &str, declaration: &str) {
        assert!(
            rule(selector).contains(declaration),
            "web/host.css `{selector}` holds `{declaration}`: change the constant in chrome/metrics.rs with it\n{}",
            rule(selector)
        );
    }

    #[test]
    fn the_stylesheet_holds_the_chromes_sizes() {
        holds("html, body", &format!("font: {FONT_PX}px/{LINE_HEIGHT} system-ui"));
        holds(".wb-bar", &format!("padding: {BAR_PAD_Y}px 12px"));
        holds(".wb-bar", "border-bottom: 1px solid");
        holds(
            ".wb-bar select, .wb-bar button",
            &format!("padding: {BAR_CONTROL_PAD_Y}px 8px"),
        );
        holds(".wb-tab", &format!("padding: {TAB_PAD_Y}px 12px"));
        holds(".wb-strip", "border-bottom: 1px solid");
        holds(".wb-split.row > .wb-gutter", &format!("width: {GUTTER_PX}px"));
        holds(".wb-split.col > .wb-gutter", &format!("height: {GUTTER_PX}px"));
        holds(".wb-pane", &format!("padding: {PANE_PAD}px"));
        holds(".wb-pane-editor", "padding: 0");
        holds(".wb-section-bar", &format!("padding: {SECTION_BAR_PAD_Y}px 12px"));
        holds(".wb-section", "border-bottom: 1px solid");
        holds(".wb-close", &format!("font-size: {SECTION_CLOSE_PX}px; line-height: 1"));
        holds(
            ".wb-dock.narrow .wb-pane-editor",
            &format!("height: {}vh", NARROW_EDITOR_VH * 100.0),
        );
        holds(".wb-view-pane .wb-panel", &format!("min-height: {PANEL_MIN_PX}px"));
        holds(".wb-view-pane .wb-panel", &format!("border: {PANEL_BORDER_PX}px solid"));
    }

    #[test]
    fn the_one_column_layout_is_at_or_under_the_dock_s_narrow_width() {
        assert!(rule(".wb-dock.narrow").contains("flex-direction: column"));
        assert!(
            CSS.contains(&format!("the dock is {NARROW_PX} px wide or less")),
            "the stylesheet's comment on the one-column layout names {NARROW_PX}"
        );
    }

    fn two() -> Layout {
        Layout::new(Node::split(
            20,
            Dir::Row,
            vec![Node::tile(10, &[1, 2]), Node::tile(11, &[3])],
            &[0.25, 0.75],
        ))
    }

    #[test]
    fn a_wide_window_splits_what_the_gutter_leaves_by_the_shares_under_the_bar() {
        let a = arrange(&two(), 1006.0, 900.0, 1);
        assert!(!a.narrow);
        let body = 900.0 - BAR_PX - TAB_STRIP_PX;
        let sizes: Vec<_> = a.panes.iter().map(|p| (p.pane, p.w, p.h, p.shown)).collect();
        assert_eq!(
            sizes,
            vec![
                (1, 250.0, Some(body), true),
                (2, 250.0, Some(body), false),
                (3, 750.0, Some(body), true)
            ]
        );
    }

    #[test]
    fn a_window_at_the_narrow_width_is_one_column_with_the_editor_at_sixty_vh() {
        let a = arrange(&two(), NARROW_PX.into(), 800.0, 1);
        assert!(a.narrow);
        assert_eq!(a.panes.len(), 3);
        assert_eq!(a.panes[0].h, Some(480.0));
        assert!(a.panes.iter().all(|p| p.w == f64::from(NARROW_PX) && p.shown));
        assert_eq!(a.panes[1].h, None);
        assert!(!arrange(&two(), f64::from(NARROW_PX) + 1.0, 800.0, 1).narrow);
    }
}
