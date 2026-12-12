//! Which chunk holds an address: a sorted index over a list's chunks, so the core's fallback lookup
//! costs a search of the chunks' starts, not a scan of every chunk (`compiled.rs`, `find`). Kept
//! apart from `compiled.rs` (wasm only) so its cost is tested natively.

/// The chunks of one list as (start address, place in the list), searchable by address.
#[derive(Default)]
pub struct AddrIndex {
    /// Sorted by start; chunks never overlap.
    starts: Vec<(u32, u32)>,
}

impl AddrIndex {
    pub const fn new() -> AddrIndex {
        AddrIndex { starts: Vec::new() }
    }

    /// The chunk at `place` starts at `start`.
    pub fn insert(&mut self, start: u32, place: u32) {
        let at = self.starts.partition_point(|&(s, _)| s < start);
        self.starts.insert(at, (start, place));
    }

    pub fn clear(&mut self) {
        self.starts.clear();
    }

    /// Replaces every entry with `chunks` (start, place), sorted once: a rebuild after a removal costs
    /// n log n, not an insert's shift for each chunk.
    pub fn rebuild(&mut self, chunks: impl Iterator<Item = (u32, u32)>) {
        self.starts.clear();
        self.starts.extend(chunks);
        self.starts.sort_unstable();
    }

    /// The place of the chunk with the greatest start at or below `addr`: the only chunk that can
    /// hold it. The caller checks the chunk's own end.
    pub fn at(&self, addr: u32) -> Option<u32> {
        let after = self.starts.partition_point(|&(s, _)| s <= addr);
        after.checked_sub(1).map(|i| self.starts[i].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const LEN: u32 = 4096;

    /// `n` chunks of 4 KiB, inserted in a scrambled order (the allocator does not hand out
    /// ascending addresses).
    fn index(n: u32) -> AddrIndex {
        let mut ix = AddrIndex::new();
        for k in 0..n {
            let place = (k * 7919) % n;
            ix.insert(0x1000 + place * LEN, place);
        }
        ix
    }

    #[test]
    fn finds_the_chunk_an_address_lies_in() {
        let ix = index(64);
        assert_eq!(ix.at(0x1000), Some(0));
        assert_eq!(ix.at(0x1000 + 5 * LEN + 100), Some(5));
        assert_eq!(ix.at(0x1000 + 63 * LEN + LEN - 1), Some(63));
        assert_eq!(ix.at(0xfff), None, "below every chunk");
    }

    #[test]
    fn rebuild_replaces_the_entries_whatever_their_order() {
        let mut ix = index(8);
        ix.rebuild([(0x9000, 0), (0x1000, 1), (0x5000, 2)].into_iter());
        assert_eq!(ix.at(0x1000), Some(1));
        assert_eq!(ix.at(0x5fff), Some(2));
        assert_eq!(ix.at(0x9000), Some(0));
        assert_eq!(ix.at(0xfff), None);
    }

    #[test]
    fn clear_forgets_every_chunk() {
        let mut ix = index(8);
        ix.clear();
        assert_eq!(ix.at(0x1000), None);
    }

    /// 50 MB of 4 KiB chunks (12,800), 400,000 lookups alternating between two far regions: a
    /// scan would cost about 2.5 billion comparisons (seconds); a search about 14 steps each.
    #[test]
    fn timed_lookup_does_not_scan_the_chunks() {
        let n = 12_800u32;
        let ix = index(n);
        let t = Instant::now();
        let mut sum = 0u64;
        for k in 0..400_000u32 {
            let place = if k % 2 == 0 {
                k / 2 % (n / 2)
            } else {
                n / 2 + k / 2 % (n / 2)
            };
            sum += u64::from(ix.at(0x1000 + place * LEN + 8).unwrap());
        }
        let ms = t.elapsed().as_millis();
        assert!(sum > 0);
        assert!(ms < 400, "400,000 lookups over {n} chunks took {ms} ms");
    }
}
