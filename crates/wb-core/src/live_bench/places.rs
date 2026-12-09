//! Where each stacked layer's frame sits in the bottom layer's, for a host that is not a browser (the headless page).

use super::LiveBench;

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
