//! Where each stacked layer's frame sits in the bottom layer's, for a host that is not a browser (the headless page).

use super::LiveBench;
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

/// Where a stacked layer's box lies in its pane, as fractions of it: `[left, top, width, height]` (`[wb.stack]`). The layer's
/// extent is mapped into the bottom's by `place`, and the bottom's own y direction says which way its top runs; what the layer
/// draws inside its box is its own (`[land.y]`), so the box is where the frame edge puts its points, not how they face.
/// `None` for a bottom extent that is no box.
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
