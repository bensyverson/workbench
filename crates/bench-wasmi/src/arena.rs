//! The address space of the module's one linear memory, carved into chunks: pure bookkeeping over
//! `u32` addresses, with no memory of its own, so it is tested without an engine.

use std::collections::BTreeMap;

/// Chunk addresses and lengths are multiples of this (the page layer's 16-byte alignment).
pub const ALIGN: u32 = 16;
/// The first address handed out: the bytes below it are never a chunk, so address 0 stays "none".
/// It is the interpreter's null guard, so a run's memory starts at the same address on this
/// engine as on the interpreter's (leaf `ZWGj0K`: the memory hash of a trapped run agrees).
pub const BASE: u32 = 16;

/// Free ranges below a bump pointer. Freed ranges merge with their neighbors, and a range that
/// touches the bump pointer gives it back, so a run that frees everything leaves the arena as new.
#[derive(Debug)]
pub struct Arena {
    /// Everything at or above this is untouched.
    top: u32,
    /// Free ranges below `top`, start to length: sorted, never adjacent, never touching `top`.
    free: BTreeMap<u32, u32>,
    /// The highest address (exclusive) a chunk may reach.
    limit: u64,
}

/// A range handed out: the memory must cover `[addr, end)` before it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken {
    pub addr: u32,
    pub end: u64,
    /// The rounded length: what [`Arena::give`] takes back.
    pub len: u32,
}

impl Arena {
    /// An arena whose chunks stay below `limit` bytes.
    pub fn new(limit: u64) -> Arena {
        Arena {
            top: BASE,
            free: BTreeMap::new(),
            limit,
        }
    }

    /// `len` rounded up to the alignment, at least one unit; `None` when it does not fit a `u32`.
    pub fn round(len: u32) -> Option<u32> {
        len.max(1).checked_next_multiple_of(ALIGN)
    }

    /// The end of the touched address space: what the memory must cover for every chunk handed out.
    #[cfg(test)]
    pub fn top(&self) -> u32 {
        self.top
    }

    /// Free ranges, as (start, length).
    #[cfg(test)]
    pub fn free_ranges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.free.iter().map(|(a, l)| (*a, *l))
    }

    /// A range of at least `len` bytes: the lowest free one that fits, else new space at the bump
    /// pointer; `None` when the limit would be passed. The memory is not touched here, so the caller
    /// grows it to `end` and zeroes the range, or gives the range back when it cannot.
    pub fn take(&mut self, len: u32) -> Option<Taken> {
        let len = Arena::round(len)?;
        let fit = self.free.iter().find(|(_, l)| **l >= len).map(|(a, l)| (*a, *l));
        if let Some((addr, have)) = fit {
            self.free.remove(&addr);
            if have > len {
                self.free.insert(addr + len, have - len);
            }
            return Some(Taken {
                addr,
                end: u64::from(addr) + u64::from(len),
                len,
            });
        }
        let end = u64::from(self.top) + u64::from(len);
        if end > self.limit {
            return None;
        }
        let addr = self.top;
        self.top = end as u32;
        Some(Taken { addr, end, len })
    }

    /// Takes a range back (`addr` and `len` as [`Arena::take`] answered).
    pub fn give(&mut self, addr: u32, len: u32) {
        let (mut start, mut size) = (addr, len);
        if let Some((&p, &pl)) = self.free.range(..start).next_back()
            && p + pl == start
        {
            self.free.remove(&p);
            start = p;
            size += pl;
        }
        if let Some(&nl) = self.free.get(&(start + size)) {
            self.free.remove(&(start + size));
            size += nl;
        }
        if start + size == self.top {
            self.top = start;
        } else {
            self.free.insert(start, size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_chunk_is_past_the_reserved_base_and_aligned() {
        let mut a = Arena::new(1 << 20);
        let t = a.take(1).unwrap();
        assert_eq!((t.addr, t.len, t.end), (BASE, ALIGN, u64::from(BASE + ALIGN)));
        let u = a.take(17).unwrap();
        assert_eq!((u.addr, u.len), (BASE + 16, 32));
    }

    #[test]
    fn a_freed_range_is_reused_lowest_first_and_split() {
        let mut a = Arena::new(1 << 20);
        let x = a.take(64).unwrap();
        let y = a.take(64).unwrap();
        let z = a.take(64).unwrap();
        a.give(x.addr, x.len);
        a.give(z.addr, z.len);
        // z touches the bump pointer, so it went back to it; x is the only free range.
        assert_eq!(a.free_ranges().collect::<Vec<_>>(), vec![(x.addr, 64)]);
        let w = a.take(16).unwrap();
        assert_eq!(w.addr, x.addr);
        assert_eq!(a.free_ranges().collect::<Vec<_>>(), vec![(x.addr + 16, 48)]);
        assert_eq!(a.top(), y.addr + 64);
    }

    #[test]
    fn neighbors_merge_in_either_order_and_the_top_comes_back_down() {
        let mut a = Arena::new(1 << 20);
        let r: Vec<Taken> = (0..4).map(|_| a.take(32).unwrap()).collect();
        a.give(r[1].addr, r[1].len);
        a.give(r[2].addr, r[2].len);
        assert_eq!(a.free_ranges().collect::<Vec<_>>(), vec![(r[1].addr, 64)]);
        a.give(r[0].addr, r[0].len);
        assert_eq!(a.free_ranges().collect::<Vec<_>>(), vec![(r[0].addr, 96)]);
        a.give(r[3].addr, r[3].len);
        assert_eq!(a.free_ranges().count(), 0);
        assert_eq!(a.top(), BASE, "everything given back leaves the arena as new");
    }

    #[test]
    fn the_limit_refuses_and_a_given_back_range_makes_room() {
        let mut a = Arena::new(u64::from(BASE) + 128);
        let x = a.take(128).unwrap();
        assert_eq!(a.take(16), None);
        a.give(x.addr, x.len);
        assert!(a.take(128).is_some());
        assert_eq!(
            a.take(u32::MAX),
            None,
            "a length that cannot round up is refused, not wrapped"
        );
    }

    /// A deterministic mixed run against a model: no two live ranges overlap, none touches the free
    /// list, every byte is live or free or above the top, and ranges stay aligned and in bounds.
    #[test]
    fn a_random_run_never_overlaps_and_accounts_for_every_byte() {
        let mut a = Arena::new(1 << 24);
        let mut live: Vec<Taken> = Vec::new();
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        for _ in 0..4000 {
            if live.is_empty() || next() % 3 != 0 {
                let len = (next() % 5000) as u32;
                if let Some(t) = a.take(len) {
                    assert_eq!(t.addr % ALIGN, 0);
                    assert!(t.len >= len && t.end <= 1 << 24);
                    live.push(t);
                }
            } else {
                let i = (next() % live.len() as u64) as usize;
                let t = live.swap_remove(i);
                a.give(t.addr, t.len);
            }
            let mut ranges: Vec<(u32, u32, bool)> = live.iter().map(|t| (t.addr, t.len, true)).collect();
            ranges.extend(a.free_ranges().map(|(s, l)| (s, l, false)));
            ranges.sort_unstable();
            let mut at = BASE;
            let mut last_free = false;
            for (start, len, is_live) in ranges {
                assert_eq!(start, at, "a gap or an overlap at {start}");
                assert!(is_live || !last_free, "two free ranges touch at {start}");
                last_free = !is_live;
                at = start + len;
            }
            assert_eq!(at, a.top(), "the ranges end at the bump pointer");
            assert!(!last_free, "a free range touches the bump pointer");
        }
    }
}
