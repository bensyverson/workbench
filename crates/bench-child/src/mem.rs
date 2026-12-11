//! The child's linear memory as bench-lir's codec and resident session reach it. Only what needs
//! an answer waits for one (a call, an allocation, a read of what is not held): writes, drops and
//! counts added ride with the next request.

use std::cell::RefCell;

use bench_lir::codec::CodecMem;
use bench_lir::lir::Mem;
use bench_lir::run_block::{self as rb, STATUS_OK};
use bench_lir::session::{Ended, ResidentHost};
use bench_rt::Budget;

use crate::build::Binary;
use crate::cache::{Cache, PAGE};
use crate::pipe::Pipe;

/// The longest read kept in pages; a longer one is fetched as it is.
const KEPT_READ: u32 = 8 * PAGE;

/// The pipe, and what is held of the memory behind it.
struct Link {
    pipe: Pipe,
    cache: Cache,
    /// Drops not yet sent, as `D` requests: held so the pages stay good to read, and sent before
    /// anything that could tell the difference.
    drops: Vec<u8>,
}

impl Link {
    /// Sends the drops held back; what is in the pages may change under them.
    fn settle(&mut self) -> Option<()> {
        if self.drops.is_empty() {
            return Some(());
        }
        self.cache.forget();
        self.pipe.deferred(&std::mem::take(&mut self.drops))
    }

    /// The `len` bytes at `addr`, if the child's memory reaches that far.
    fn read(&mut self, addr: u32, len: u32) -> Option<Vec<u8>> {
        if len == 0 {
            return Some(Vec::new());
        }
        if let Some(own) = self.cache.own(addr, len) {
            return Some(own.to_vec());
        }
        if len > KEPT_READ {
            return Some(self.pipe.fetch(addr, len)?).filter(|b| b.len() == len as usize);
        }
        let (first, last) = (addr / PAGE, (addr.checked_add(len)? - 1) / PAGE);
        self.cache.touch(first, last);
        // the missing pages, in one request
        if let Some((from, to)) = self.cache.missing(first, last) {
            let bytes = self.pipe.fetch(from * PAGE, (to - from + 1) * PAGE)?;
            for (page, kept) in (from..=to).zip(bytes.chunks(PAGE as usize)) {
                self.cache.insert(page, kept.to_vec());
            }
        }
        self.cache.bytes(addr, len)
    }

    /// A scalar with no copy made when it is held already: a hash of the state is one of these per
    /// field.
    fn scalar(&mut self, mem: Mem, addr: u32) -> Option<u64> {
        let len = mem.bytes();
        if let Some(held) = self.cache.own(addr, len).or_else(|| self.cache.read_already(addr, len)) {
            return Some(mem.decode(held));
        }
        Some(mem.decode(&self.read(addr, len)?))
    }

    fn write(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        if bytes.is_empty() {
            return Some(());
        }
        addr.checked_add(u32::try_from(bytes.len()).ok()?)?;
        // a drop counts down the run block's live blocks, under the budgets written next
        if addr < bench_lir::region::RUN_BLOCK_AT + rb::SIZE {
            self.settle()?;
        }
        self.pipe.write(addr, bytes)?;
        self.cache.written(addr, bytes);
        Some(())
    }

    /// A request answered by an address, 0 for none; the memory may be changed by it.
    fn made(&mut self, op: u8, size: u32) -> Option<u32> {
        self.settle()?;
        self.pipe.request(op, &[size])?;
        self.cache.forget();
        self.pipe.word().filter(|p| *p != 0)
    }
}

/// One child process and its memory.
pub(crate) struct ChildMem {
    link: RefCell<Link>,
}

impl ChildMem {
    /// Starts `binary`, waits for its hello and begins a run under the default budget.
    pub fn spawn(binary: &Binary) -> Result<ChildMem, String> {
        let mem = ChildMem {
            link: RefCell::new(Link {
                pipe: Pipe::spawn(binary)?,
                cache: Cache::default(),
                drops: Vec::new(),
            }),
        };
        mem.begin(Budget::default()).ok_or_else(|| {
            mem.failure()
                .unwrap_or_else(|| "no room for the program's constants".to_string())
        })?;
        Ok(mem)
    }

    /// Clears the memory and sets `budget` (`bench_begin`).
    pub fn begin(&self, budget: Budget) -> Option<()> {
        let mut link = self.link.borrow_mut();
        link.cache.forget();
        link.pipe.begin(budget)
    }

    /// Why the child stopped being of use.
    pub fn failure(&self) -> Option<String> {
        self.link.borrow().pipe.failure()
    }

    /// Waits until the child has done everything sent to it; `None` if it is gone.
    pub fn sync(&self) -> Option<()> {
        self.link.borrow_mut().pipe.fetch(0, 0).map(drop)
    }
}

impl CodecMem for ChildMem {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.link.borrow_mut().scalar(mem, addr)
    }

    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        let mut bytes = [0; 8];
        let bytes = bytes.get_mut(..mem.bytes() as usize)?;
        mem.encode(bits, bytes);
        self.link.get_mut().write(addr, bytes)
    }

    fn alloc(&mut self, size: u32) -> Option<u32> {
        self.link.get_mut().made(b'A', size)
    }

    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.link.borrow_mut().read(addr, len)
    }

    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.link.get_mut().write(addr, bytes)
    }
}

impl ResidentHost for ChildMem {
    fn block(&self) -> u32 {
        bench_lir::region::RUN_BLOCK_AT
    }

    fn call_hook(&mut self, i: usize, args: u32, result: u32) -> Ended {
        let link = self.link.get_mut();
        if link.settle().is_none() {
            return Ended::Internal;
        }
        let pages = link.cache.call(i);
        let mut words = vec![i as u32, args, result, pages.len() as u32];
        words.extend(&pages);
        if link.pipe.request(b'C', &words).is_none() {
            return Ended::Internal;
        }
        link.cache.forget();
        let cache = &mut link.cache;
        match link.pipe.finish_call(&pages, |page, bytes| cache.insert(page, bytes)) {
            Some(s) if (STATUS_OK..=rb::STATUS_TRAPPED).contains(&s) => Ended::Status(s),
            _ => Ended::Internal,
        }
    }

    /// Held until something could tell whether it is done; a child that cannot do it says so at the
    /// next call.
    fn drop_block(&mut self, p: u32, heap: u32) -> Option<()> {
        let link = self.link.get_mut();
        if link.pipe.failure().is_some() {
            return None;
        }
        link.drops.push(b'D');
        link.drops.extend(p.to_le_bytes());
        link.drops.extend(heap.to_le_bytes());
        Some(())
    }

    fn chunk(&mut self, min: u32) -> Option<u32> {
        self.link.get_mut().made(b'K', min)
    }

    /// The region goes with the process: a discarded session makes no more requests.
    fn free_region(&mut self) {}

    fn host_only(&mut self, at: u32, len: u32) {
        self.link.get_mut().cache.host_only(at, len);
    }

    fn lend_blocks(&mut self, blocks: &[u32]) -> Option<()> {
        if blocks.is_empty() {
            return Some(());
        }
        let link = self.link.get_mut();
        link.settle()?;
        let mut words = vec![blocks.len() as u32];
        words.extend(blocks);
        link.pipe.request(b'L', &words)?;
        blocks.iter().for_each(|p| link.cache.forget_at(*p, 4));
        Some(())
    }
}
