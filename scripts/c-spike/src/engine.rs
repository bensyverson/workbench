//! The parent's side of one C child: calls, and the bridged primitives the child hands back. A
//! bridged call ships the child's changed memory pages here, runs bench-lir's own `Bridge` over a
//! copy of the memory (rebuilt as a `Region`, so the nested `rt_alloc` is the program's own), and
//! ships the changed pages back.

use crate::child::{CALL, CALLBACK, CALLBACK_REPLY, ERROR, PING, PONG, Proc, RESULT, Reader};
use crate::reference::Step;
use bench_lir::bridge::Bridge;
use bench_lir::{Machine, Region, lir};
use bench_rt::Budget;
use std::time::Instant;

/// The page the memory is diffed in; the child is compiled with the same (`C_SPIKE_PAGE`, bytes).
pub fn page() -> usize {
    std::env::var("C_SPIKE_PAGE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4096)
}

/// What the bridged calls of one call cost.
#[derive(Clone, Debug, Default)]
pub struct Callbacks {
    pub count: u32,
    /// Bytes the child sent (changed pages) and got back.
    pub bytes_up: u64,
    pub bytes_down: u64,
    /// Time the parent spent in the bridge itself, and in the page work around it.
    pub bridge_ns: u64,
    pub sync_ns: u64,
}

pub struct CEngine<'a> {
    pub proc: Proc,
    pub lir: &'a lir::Program,
    pub bridge: Option<&'a Bridge>,
}

struct SyncIn<'b> {
    mem_len: u32,
    chunks: Vec<(u32, u32)>,
    pages: Vec<(u32, &'b [u8])>,
}

fn decode_sync<'b>(r: &mut Reader<'b>) -> SyncIn<'b> {
    let mem_len = r.u32();
    let nc = r.u32();
    let chunks = (0..nc).map(|_| (r.u32(), r.u32())).collect();
    let np = r.u32();
    let pages = (0..np)
        .map(|_| {
            let p = r.u32();
            let l = r.u32() as usize;
            (p, r.bytes(l))
        })
        .collect();
    SyncIn { mem_len, chunks, pages }
}

/// The parent's copy of the child's memory: the bytes as of the last sync, and a `Region` laid out
/// as the child's is.
struct Mirror {
    bytes: Vec<u8>,
    region: Region,
}

impl Mirror {
    fn new(lir: &lir::Program, budget: Budget) -> Mirror {
        let mut region = Region::new(budget);
        region.place_data(&lir.data);
        Mirror {
            bytes: Vec::new(),
            region,
        }
    }

    fn apply(&mut self, s: &SyncIn) -> Result<(), String> {
        let have = self.region.chunks().len();
        for (at, len) in s.chunks.iter().skip(have) {
            let got = self.region.chunk(*len).ok_or("the mirror is out of memory")?;
            if got != *at {
                return Err(format!("the mirror's chunk is at {got}, the child's at {at}"));
            }
        }
        self.bytes.resize(s.mem_len as usize, 0);
        for (pg, data) in &s.pages {
            let start = *pg as usize * page();
            self.bytes[start..start + data.len()].copy_from_slice(data);
            let skip = 16usize.saturating_sub(start);
            if skip < data.len() {
                self.region
                    .bytes_mut((start + skip) as u32, (data.len() - skip) as u32)
                    .ok_or("a page is outside the mirror")?
                    .copy_from_slice(&data[skip..]);
            }
        }
        Ok(())
    }

    /// The pages of the region that differ from what the child has, as a sync payload.
    fn diff(&mut self, status: u32) -> Vec<u8> {
        let mem_len = self.region.chunks().last().map_or(0, |(a, l)| a + l) as usize;
        self.bytes.resize(mem_len, 0);
        let mut pages: Vec<u8> = Vec::new();
        let mut n = 0u32;
        let pg = page();
        // the region's bytes from the null guard's end, borrowed once: no copy per page
        let all: &[u8] = self.region.bytes(16, mem_len.saturating_sub(16) as u32).unwrap_or(&[]);
        let mut s = 0;
        while s < mem_len {
            let e = (s + pg).min(mem_len);
            let from = s.max(16);
            let now = &all[(from - 16).min(all.len())..(e.max(16) - 16).min(all.len())];
            let had = &self.bytes[from.min(e)..e];
            if now != had {
                pages.extend_from_slice(&((s / pg) as u32).to_le_bytes());
                pages.extend_from_slice(&((e - s) as u32).to_le_bytes());
                pages.extend_from_slice(&vec![0u8; from - s]);
                pages.extend_from_slice(now);
                self.bytes[from..e].copy_from_slice(now);
                n += 1;
            }
            s = e;
        }
        let mut out = Vec::new();
        out.extend_from_slice(&status.to_le_bytes());
        out.extend_from_slice(&(mem_len as u32).to_le_bytes());
        let chunks = self.region.chunks();
        out.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
        for (a, l) in chunks {
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&l.to_le_bytes());
        }
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&pages);
        out
    }
}

impl CEngine<'_> {
    /// The child's memory (from the null guard's end) as the last call left it.
    pub fn dump(&mut self) -> Result<Vec<u8>, String> {
        self.proc.send(crate::child::DUMP, &[])?;
        let (ty, p) = self.proc.recv()?;
        if ty != crate::child::MEMORY {
            return Err(format!("dump: reply {ty}"));
        }
        Ok(p)
    }

    /// A round trip carrying `payload` and nothing else.
    pub fn ping(&mut self, payload: &[u8]) -> Result<(), String> {
        self.proc.send(PING, payload)?;
        let (ty, p) = self.proc.recv()?;
        if ty != PONG || p.len() != payload.len() {
            return Err(format!("ping: reply {ty}, {} bytes", p.len()));
        }
        Ok(())
    }

    /// One call of entry `entry` (its place in the emitted table) with the args area `args`.
    pub fn call(
        &mut self,
        entry: u32,
        args: &[u8],
        budget: Budget,
        want_hash: bool,
    ) -> Result<(Step, Callbacks), String> {
        let mut m = Vec::with_capacity(36 + args.len());
        m.extend_from_slice(&entry.to_le_bytes());
        m.extend_from_slice(&u32::from(want_hash).to_le_bytes());
        m.extend_from_slice(&budget.steps.to_le_bytes());
        m.extend_from_slice(&budget.cells.to_le_bytes());
        m.extend_from_slice(&budget.depth.to_le_bytes());
        m.extend_from_slice(&(args.len() as u32).to_le_bytes());
        m.extend_from_slice(args);
        self.proc.send(CALL, &m)?;
        let mut cb = Callbacks::default();
        let mut mirror: Option<Mirror> = None;
        loop {
            let (ty, p) = self.proc.recv()?;
            match ty {
                RESULT => {
                    let mut r = Reader::new(&p);
                    let class = r.u32();
                    let (trap_kind, trap_site, live, copies, mem_len, peak) =
                        (r.u32(), r.u32(), r.u32(), r.u32(), r.u32(), r.u32());
                    let (steps, cells, hash, ns, cb_ns) = (r.u64(), r.u64(), r.u64(), r.u64(), r.u64());
                    let n = r.u32() as usize;
                    let result = r.bytes(n).to_vec();
                    return Ok((
                        Step {
                            class,
                            trap_kind,
                            trap_site,
                            steps,
                            cells,
                            peak,
                            live,
                            copies,
                            mem_len,
                            hash,
                            result,
                            ns,
                            cb_ns,
                            mem: Vec::new(),
                        },
                        cb,
                    ));
                }
                CALLBACK => {
                    let t0 = Instant::now();
                    cb.count += 1;
                    cb.bytes_up += p.len() as u64;
                    let mut r = Reader::new(&p);
                    let (prim, site, a, res) = (r.u32(), r.u32(), r.u32(), r.u32());
                    let s = decode_sync(&mut r);
                    let mir = mirror.get_or_insert_with(|| Mirror::new(self.lir, budget));
                    mir.apply(&s)?;
                    let bridge = self
                        .bridge
                        .ok_or("the child called rt_prim but the program has no bridge")?;
                    let t1 = Instant::now();
                    let region = std::mem::take(&mut mir.region);
                    let mut mach = Machine::resume(self.lir, region);
                    let status = bridge.call(&mut mach, 16, prim, site, a, res);
                    mir.region = mach.into_region();
                    let t2 = Instant::now();
                    let reply = mir.diff(status as u32);
                    cb.bytes_down += reply.len() as u64;
                    self.proc.send(CALLBACK_REPLY, &reply)?;
                    cb.bridge_ns += (t2 - t1).as_nanos() as u64;
                    cb.sync_ns += (t1 - t0).as_nanos() as u64 + t2.elapsed().as_nanos() as u64;
                }
                ERROR => return Err(format!("the child: {}", String::from_utf8_lossy(&p))),
                other => return Err(format!("the child sent message type {other}")),
            }
        }
    }
}
