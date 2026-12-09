//! Where each stacked layer's frame sits in the bottom layer's, for a host that is not a browser (the headless page).

use super::LiveBench;
use wb_ui::events::box_point;
use wb_ui::node::Extent;

/// A layer's frame in the bottom's: the scale and the offset of `[wb.stack]`, one number for both axes or one for each.
pub type Place = (Vec<f64>, Vec<f64>);

impl LiveBench {
    /// Where each drawn layer of pane `i` sits in the bottom layer's frame, in the order of
    /// [`pane_hits`](Self::pane_hits) (the layers that have a tree): `None` for the bottom layer and for one whose frame
    /// is the bottom's.
    pub fn pane_places(&self, i: usize) -> Vec<Option<Place>> {
        self.inner.layers.get(i).map_or_else(Vec::new, |ls| {
            ls.iter()
                .filter(|l| l.dom().is_some())
                .map(|l| l.place.clone())
                .collect()
        })
    }
}

/// Where a stacked layer's box lies, as fractions of the bottom's extent: `[left, top, width, height]` (`[wb.stack]`).
/// The layer's extent is mapped into the bottom's by `place`, and the bottom's own y direction says which way its top
/// runs; what the layer draws inside its box is its own (`[land.y]`), so the box is where the frame edge puts its
/// points, not how they face. The page places them inside the bottom's DRAWN rectangle — the whole pane for a stretched
/// bottom, `fitLayers`' fitted drawing for a uniform one. `None` for a bottom extent that is no box.
pub fn layer_box(place: &Place, mine: &Extent, bottom: &Extent) -> Option<[f64; 4]> {
    let (scale, offset) = place;
    let at = |v: &[f64], i: usize| v.get(i).or_else(|| v.first()).copied().unwrap_or(0.0);
    let map = |p: [f64; 2]| [p[0] * at(scale, 0) + at(offset, 0), p[1] * at(scale, 1) + at(offset, 1)];
    let (lo, hi) = (map(mine.min), map(mine.max));
    let (bw, bh) = (bottom.max[0] - bottom.min[0], bottom.max[1] - bottom.min[1]);
    if bw <= 0.0 || bh <= 0.0 {
        return None;
    }
    let (x0, x1) = (lo[0].min(hi[0]), lo[0].max(hi[0]));
    let (y0, y1) = (lo[1].min(hi[1]), lo[1].max(hi[1]));
    let top = if bottom.y_up {
        (bottom.max[1] - y1) / bh
    } else {
        (y0 - bottom.min[1]) / bh
    };
    Some([(x0 - bottom.min[0]) / bw, top, (x1 - x0) / bw, (y1 - y0) / bh])
}

/// Where a stacked layer's box lies in its pane, in pixels: `[left, top, width, height]`. The layer's extent is mapped
/// into the bottom's by `place`, and the bottom's frame is drawn in the pane as its fit says (`[land.units]`), so a
/// uniform bottom's box lies in its letterboxed drawing, the same rectangle `fitLayers` and `box_point` fit. `None` for
/// a bottom extent that is no box.
pub fn layer_px(place: &Place, mine: &Extent, bottom: &Extent, pane: [f64; 2]) -> Option<[f64; 4]> {
    let (scale, offset) = place;
    let at = |v: &[f64], i: usize| v.get(i).or_else(|| v.first()).copied().unwrap_or(0.0);
    let map = |p: [f64; 2]| [p[0] * at(scale, 0) + at(offset, 0), p[1] * at(scale, 1) + at(offset, 1)];
    let (lo, hi) = (map(mine.min), map(mine.max));
    let (x0, x1) = (lo[0].min(hi[0]), lo[0].max(hi[0]));
    let (y0, y1) = (lo[1].min(hi[1]), lo[1].max(hi[1]));
    // the bottom's own fit places the two corners: stretched they span the pane, uniform they the centered drawing
    let a = box_point([x0, y0], pane, bottom)?;
    let b = box_point([x1, y1], pane, bottom)?;
    Some([a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs()])
}
