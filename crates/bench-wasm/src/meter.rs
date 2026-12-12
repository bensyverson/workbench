//! A run's memory meter: the interpreter's region arithmetic over the bytes a run has asked for,
//! so a compiled engine refuses a chunk request at the same point the interpreter's region would
//! ([`bench_lir::region::Region::chunk`]), and the run ends in the `memory` trap at the site of the
//! Bench operation that asked (the prelude's `rt_alloc_raw`, on the 0 the host answers).

use bench_lir::region::{DATA_BASE, MIN_CHUNK};

/// A run's memory meter. `size` is the bytes in use in the interpreter's coordinates: it starts at
/// the constants image's end ([`data_end`]) and grows by each chunk's rounded length, as the
/// interpreter's `Region` grows `mem` — a chunk never shrinks it, and a refused chunk does not move
/// it. `limit` is the most the run's memory may reach, as the interpreter's region limit is.
#[derive(Clone, Copy, Debug)]
pub struct MemMeter {
    limit: u32,
    size: u32,
}

impl MemMeter {
    /// A meter for a run whose constants image ends at `data_end` (an address in the
    /// interpreter's coordinates, as [`data_end`] gives one), under `limit` bytes.
    pub fn new(data_end: u32, limit: u32) -> MemMeter {
        MemMeter { limit, size: data_end }
    }

    /// The interpreter's `Region::chunk` arithmetic over the run's bytes so far: the chunk's
    /// rounded length, or `None` when its end would pass the limit (or the addresses cannot hold
    /// it, which the interpreter's region also refuses). A refused chunk moves nothing.
    pub fn chunk(&mut self, min: u32) -> Option<u32> {
        let len = min.max(MIN_CHUNK).checked_next_multiple_of(16)?;
        let at = self.size.checked_next_multiple_of(16)?;
        let end = at.checked_add(len)?;
        if end > self.limit {
            return None;
        }
        self.size = end;
        Some(len)
    }

    /// The bytes the run has asked for: the image's end plus the chunks' rounded lengths.
    pub fn size(&self) -> u32 {
        self.size
    }
}

/// The constants image's end in the interpreter's coordinates: [`DATA_BASE`] plus the image's
/// length, rounded to 16 as `Region::place_data` rounds the memory it resizes.
pub fn data_end(data_len: u32) -> u32 {
    (DATA_BASE + data_len)
        .checked_next_multiple_of(16)
        .map_or(DATA_BASE, |end| end.max(DATA_BASE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_lir::region::Region;
    use bench_rt::Budget;

    /// The interpreter's region under a limit, asked for the same chunks: the meter must refuse
    /// exactly where the region refuses, and grow exactly as far.
    fn region_agrees(asks: &[u32], data_len: u32, limit: u32) {
        let mut region = Region::new(Budget::default()).with_limit(limit);
        region.place_data(&vec![7u8; data_len as usize]);
        let mut meter = MemMeter::new(data_end(data_len), limit);
        for &min in asks {
            let want = region.chunk(min);
            let got = meter.chunk(min).map(|_len| region.chunks().len());
            match want {
                Some(at) => {
                    assert!(
                        got.is_some(),
                        "min {min} (limit {limit}): the meter refused what the region handed at {at}"
                    );
                    assert_eq!(region.size(), meter.size(), "min {min}: the bytes in use differ");
                }
                None => assert!(
                    got.is_none(),
                    "min {min} (limit {limit}): the meter took what the region refuses"
                ),
            }
        }
    }

    #[test]
    fn a_chunk_that_ends_exactly_at_the_limit_fits_and_the_next_one_is_refused() {
        region_agrees(&[1, 1, 4096], 100, DATA_BASE + 4096 + 4096);
        // One byte under the last chunk's end: the region refuses it and so must the meter.
        region_agrees(&[1, 1], 100, DATA_BASE + 4096 + 4096 - 1);
    }

    #[test]
    fn the_meter_refuses_past_the_limit_where_the_region_does_over_a_mixed_ask() {
        // A growth pattern: small asks, a class ask, a huge one, all against a tight limit.
        region_agrees(&[1, 1, 1, 17, 65_536, 1, 1_000_000, 1], 300, 20_000);
        region_agrees(&[4096, 4096, 4096], 0, DATA_BASE + 3 * 4096);
        region_agrees(&[4096, 4096, 4096], 0, DATA_BASE + 3 * 4096 - 1);
    }

    #[test]
    fn a_length_the_addresses_cannot_hold_is_refused_not_wrapped() {
        let mut m = MemMeter::new(data_end(0), u32::MAX);
        assert_eq!(m.chunk(u32::MAX), None, "u32::MAX cannot round up to a multiple of 16");
        assert_eq!(m.size(), data_end(0), "the refusal moved nothing");
        // Past a size that cannot round up: refused, not wrapped.
        let mut big = MemMeter::new(u32::MAX - 8, u32::MAX);
        assert_eq!(big.chunk(1), None);
    }

    #[test]
    fn a_chunk_is_at_least_the_regions_minimum_and_rounds_to_16() {
        let mut m = MemMeter::new(data_end(0), u32::MAX);
        assert_eq!(m.chunk(1), Some(MIN_CHUNK));
        assert_eq!(m.size(), data_end(0) + MIN_CHUNK);
        assert_eq!(m.chunk(5_000), Some(5_008), "5000 rounds up to a multiple of 16");
        assert_eq!(m.chunk(0), Some(MIN_CHUNK));
    }

    #[test]
    fn the_data_end_is_the_interpreters_image_end() {
        assert_eq!(data_end(0), DATA_BASE, "an empty image leaves the memory at the base");
        assert_eq!(data_end(17), (DATA_BASE + 17).next_multiple_of(16));
        assert_eq!(data_end(4096), DATA_BASE + 4096);
        // The interpreter's region after place_data is exactly at the data end.
        let mut r = Region::new(Budget::default());
        r.place_data(&[0u8; 17]);
        assert_eq!(r.size(), data_end(17));
        let mut r = Region::new(Budget::default());
        r.place_data(&[]);
        assert_eq!(r.size(), data_end(0));
    }
}
