//! What the parent holds of the child's memory, so that reading it need not wait: pages read or
//! sent with a call's answer, and a copy of what only the parent writes.

use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// How much of the child's memory one read brings over (`CH_PAGE` in `child.c`).
pub(crate) const PAGE: u32 = 1 << 12;

/// The most pages a call's answer brings (`CH_WANTED` in `child.c`).
pub(crate) const WANTED: usize = 32;

#[derive(Default)]
pub(crate) struct Cache {
    /// By number. Good until the child does something that may change them.
    pages: HashMap<u32, Vec<u8>>,
    /// The address and bytes of a range only this end writes (`ResidentHost::host_only`): never
    /// stale.
    own: (u32, Vec<u8>),
    /// The pages read since the last call, the hook that was of, and by hook the pages read after
    /// its last call: what its next call asks for.
    touched: Vec<u32>,
    called: Option<usize>,
    wanted: HashMap<usize, Vec<u32>>,
}

impl Cache {
    /// `[at, at + len)`, all zeros now, is written only through [`Cache::written`].
    pub fn host_only(&mut self, at: u32, len: u32) {
        self.own = (at, vec![0; len as usize]);
    }

    /// The `len` bytes at `addr`, when only this end writes them.
    pub fn own(&self, addr: u32, len: u32) -> Option<&[u8]> {
        let at = addr.checked_sub(self.own.0)? as usize;
        self.own.1.get(at..at.checked_add(len as usize)?)
    }

    /// Notes a read of pages `first..=last`.
    pub fn touch(&mut self, first: u32, last: u32) {
        for page in first..=last {
            if self.touched.len() < WANTED && !self.touched.contains(&page) {
                self.touched.push(page);
            }
        }
    }

    /// A call of hook `i` is made: the pages to ask for with it.
    pub fn call(&mut self, i: usize) -> Vec<u32> {
        let touched = std::mem::take(&mut self.touched);
        if let Some(last) = self.called.replace(i) {
            self.wanted.insert(last, touched);
        }
        self.wanted.get(&i).cloned().unwrap_or_default()
    }

    /// The first and last page of `first..=last` not held.
    pub fn missing(&self, first: u32, last: u32) -> Option<(u32, u32)> {
        let mut missing = (first..=last).filter(|p| !self.pages.contains_key(p));
        let from = missing.next()?;
        Some((from, missing.next_back().unwrap_or(from)))
    }

    /// Page `page` as the child sent it (short where its memory ends).
    pub fn insert(&mut self, page: u32, bytes: Vec<u8>) {
        self.pages.insert(page, bytes);
    }

    /// `len` bytes at `addr` within one page, if it is held and has been noted as read.
    pub fn read_already(&self, addr: u32, len: u32) -> Option<&[u8]> {
        let (page, off) = (addr / PAGE, (addr % PAGE) as usize);
        let kept = self.pages.get(&page)?.get(off..off + len as usize)?;
        self.touched.contains(&page).then_some(kept)
    }

    /// The `len` bytes at `addr` from the pages, if they are all there.
    pub fn bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        let end = addr.checked_add(len)?;
        let mut out = Vec::with_capacity(len as usize);
        for page in addr / PAGE..=end.saturating_sub(1) / PAGE {
            let base = page * PAGE;
            let (from, to) = (addr.max(base) - base, end.min(base + PAGE) - base);
            out.extend_from_slice(self.pages.get(&page)?.get(from as usize..to as usize)?);
        }
        Some(out)
    }

    /// `bytes` (not empty, ending within the address space) are written at `addr`.
    pub fn written(&mut self, addr: u32, bytes: &[u8]) {
        let end = addr.saturating_add(bytes.len() as u32);
        let from_write = |from: u32, to: u32| &bytes[(from - addr) as usize..(to - addr) as usize];
        for page in addr / PAGE..=end.saturating_sub(1) / PAGE {
            let Some(kept) = self.pages.get_mut(&page) else {
                continue;
            };
            let base = page * PAGE;
            let (from, to) = (addr.max(base), end.min(base + PAGE));
            match kept.get_mut((from - base) as usize..(to - base) as usize) {
                Some(slot) => slot.copy_from_slice(from_write(from, to)),
                None => {
                    self.pages.remove(&page);
                }
            }
        }
        let (at, own) = &mut self.own;
        let (from, to) = (addr.max(*at), end.min(at.saturating_add(own.len() as u32)));
        if from < to {
            own[(from - *at) as usize..(to - *at) as usize].copy_from_slice(from_write(from, to));
        }
    }

    /// The child may have changed any page.
    pub fn forget(&mut self) {
        self.pages.clear();
    }

    /// The child changed `len` bytes at `addr`.
    pub fn forget_at(&mut self, addr: u32, len: u32) {
        for page in addr / PAGE..=addr.saturating_add(len.saturating_sub(1)) / PAGE {
            self.pages.remove(&page);
        }
    }
}
