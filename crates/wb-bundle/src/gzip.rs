//! A small gzip writer, so a bundled page carries its core compressed (`DecompressionStream` in the page inflates it,
//! `web/boot.js`). One DEFLATE block of LZ77 matches under the fixed Huffman code, in a gzip member with a CRC-32 (RFC
//! 1951 and 1952); no crate. It gives up the dynamic code's last 15 to 25 percent for about two hundred lines, and the
//! output is a pure function of the input, like the rest of the page.

const WINDOW: usize = 32 * 1024;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
/// How many earlier positions with the same three bytes a search follows.
const MAX_CHAIN: usize = 64;
/// A match this long is taken without looking for a longer one.
const GOOD_ENOUGH: usize = 128;
const HASH_BITS: u32 = 15;
const NONE: u32 = u32::MAX;

/// `LENGTH_BASE[i]` is the shortest match length of length symbol `257 + i`, which carries `LENGTH_EXTRA[i]` more bits.
const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];
const END_OF_BLOCK: u16 = 256;

/// The CRC-32 (IEEE, the one gzip uses) of `data`.
pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    !data
        .iter()
        .fold(!0u32, |c, b| table[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8))
}

/// Bits go out least significant first; a Huffman code goes out most significant bit first, so it is reversed once.
struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        self.acc |= u64::from(value) << self.n;
        self.n += count;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    fn code(&mut self, code: u32, count: u32) {
        self.put(code.reverse_bits() >> (32 - count), count);
    }

    /// A literal or length symbol under the fixed code.
    fn symbol(&mut self, s: u16) {
        let s = u32::from(s);
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + (s - 144), 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xc0 + (s - 280), 8),
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

fn length_index(len: usize) -> usize {
    LENGTH_BASE.iter().rposition(|b| usize::from(*b) <= len).unwrap_or(0)
}

fn dist_index(dist: usize) -> usize {
    DIST_BASE.iter().rposition(|b| usize::from(*b) <= dist).unwrap_or(0)
}

fn match_out(bits: &mut Bits, len: usize, dist: usize) {
    let l = length_index(len);
    bits.symbol(257 + l as u16);
    bits.put((len - usize::from(LENGTH_BASE[l])) as u32, u32::from(LENGTH_EXTRA[l]));
    let d = dist_index(dist);
    bits.code(d as u32, 5);
    bits.put((dist - usize::from(DIST_BASE[d])) as u32, u32::from(DIST_EXTRA[d]));
}

/// The matcher: a hash of each three bytes to the latest position that began with them, and a chain back through the
/// earlier ones within the window.
struct Matcher<'a> {
    data: &'a [u8],
    head: Vec<u32>,
    prev: Vec<u32>,
}

impl<'a> Matcher<'a> {
    fn new(data: &'a [u8]) -> Self {
        Matcher {
            data,
            head: vec![NONE; 1 << HASH_BITS],
            prev: vec![NONE; WINDOW],
        }
    }

    fn hash(&self, at: usize) -> usize {
        let d = self.data;
        let v = u32::from(d[at]) | u32::from(d[at + 1]) << 8 | u32::from(d[at + 2]) << 16;
        (v.wrapping_mul(0x9e37_79b1) >> (32 - HASH_BITS)) as usize
    }

    /// Makes position `at` findable by later searches (a position with fewer than three bytes after it is never).
    fn insert(&mut self, at: usize) {
        if at + MIN_MATCH <= self.data.len() {
            let h = self.hash(at);
            self.prev[at % WINDOW] = self.head[h];
            self.head[h] = at as u32;
        }
    }

    /// The longest earlier match for `at` as `(length, distance)`, if it is at least `MIN_MATCH` long.
    fn find(&self, at: usize) -> Option<(usize, usize)> {
        let d = self.data;
        if at + MIN_MATCH > d.len() {
            return None;
        }
        let limit = MAX_MATCH.min(d.len() - at);
        let (mut best_len, mut best_dist) = (MIN_MATCH - 1, 0);
        let mut cand = self.head[self.hash(at)];
        for _ in 0..MAX_CHAIN {
            if cand == NONE {
                break;
            }
            let c = cand as usize;
            if c >= at || at - c > WINDOW {
                break;
            }
            if d[c + best_len.min(limit - 1)] == d[at + best_len.min(limit - 1)] {
                let len = d[c..]
                    .iter()
                    .zip(&d[at..at + limit])
                    .take_while(|(a, b)| a == b)
                    .count();
                if len > best_len {
                    best_len = len;
                    best_dist = at - c;
                    if len >= GOOD_ENOUGH || len == limit {
                        break;
                    }
                }
            }
            let next = self.prev[c % WINDOW];
            if next != NONE && next as usize >= c {
                break; // a slot reused for a newer position: the chain has run out of the window
            }
            cand = next;
        }
        (best_len >= MIN_MATCH).then_some((best_len, best_dist))
    }
}

/// `data` as a gzip member: header, one fixed-Huffman DEFLATE block, CRC-32 and length.
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut bits = Bits {
        out: vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff],
        acc: 0,
        n: 0,
    };
    bits.put(1, 1); // the last block
    bits.put(1, 2); // fixed Huffman codes
    let mut m = Matcher::new(data);
    let mut at = 0;
    while at < data.len() {
        let found = m.find(at);
        m.insert(at);
        match found {
            Some((len, dist)) => {
                // Lazy matching: a longer match one byte on is worth a literal now.
                if len < GOOD_ENOUGH
                    && let Some((next_len, _)) = m.find(at + 1)
                    && next_len > len
                {
                    bits.symbol(u16::from(data[at]));
                    at += 1;
                    continue;
                }
                match_out(&mut bits, len, dist);
                for p in at + 1..at + len {
                    m.insert(p);
                }
                at += len;
            }
            None => {
                bits.symbol(u16::from(data[at]));
                at += 1;
            }
        }
    }
    bits.symbol(END_OF_BLOCK);
    let mut out = bits.finish();
    out.extend(crc32(data).to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    /// A reference inflater for what `gzip` writes: header, stored and fixed-Huffman blocks, trailer. Written for the
    /// test from RFC 1951, so a mistake in the writer's tables is not shared with it.
    fn inflate(gz: &[u8]) -> Result<Vec<u8>, String> {
        if gz.len() < 18 || gz[..3] != [0x1f, 0x8b, 8] || gz[3] != 0 {
            return Err("not a plain gzip member".into());
        }
        let body = &gz[10..gz.len() - 8];
        let (mut pos, mut out) = (0usize, Vec::new());
        let bit = |pos: &mut usize| -> Result<u32, String> {
            let byte = *body.get(*pos / 8).ok_or("ran out of bits")?;
            let b = (byte >> (*pos % 8)) & 1;
            *pos += 1;
            Ok(u32::from(b))
        };
        let read = |pos: &mut usize, n: u32| -> Result<u32, String> {
            let mut v = 0;
            for i in 0..n {
                v |= bit(pos)? << i;
            }
            Ok(v)
        };
        loop {
            let last = bit(&mut pos)?;
            match read(&mut pos, 2)? {
                1 => loop {
                    // the fixed code, read a bit at a time: 7, 8 or 9 bits, most significant first
                    let mut code = 0u32;
                    let mut sym = None;
                    for len in 1..=9u32 {
                        code = code << 1 | bit(&mut pos)?;
                        sym = match (len, code) {
                            (7, 0..=0x17) => Some(256 + code),
                            (8, 0x30..=0xbf) => Some(code - 0x30),
                            (8, 0xc0..=0xc7) => Some(280 + code - 0xc0),
                            (9, 0x190..=0x1ff) => Some(144 + code - 0x190),
                            _ => None,
                        };
                        if sym.is_some() {
                            break;
                        }
                    }
                    let sym = sym.ok_or("no such code")?;
                    match sym {
                        0..=255 => out.push(sym as u8),
                        256 => break,
                        257..=285 => {
                            let i = (sym - 257) as usize;
                            let len =
                                usize::from(LENGTH_BASE[i]) + read(&mut pos, u32::from(LENGTH_EXTRA[i]))? as usize;
                            let mut d = 0u32;
                            for _ in 0..5 {
                                d = d << 1 | bit(&mut pos)?;
                            }
                            let d = d as usize;
                            if d >= 30 {
                                return Err("bad distance code".into());
                            }
                            let dist = usize::from(DIST_BASE[d]) + read(&mut pos, u32::from(DIST_EXTRA[d]))? as usize;
                            if dist > out.len() {
                                return Err("distance before the start".into());
                            }
                            for _ in 0..len {
                                out.push(out[out.len() - dist]);
                            }
                        }
                        _ => return Err("bad symbol".into()),
                    }
                },
                _ => return Err("only fixed blocks are written".into()),
            }
            if last == 1 {
                break;
            }
        }
        let crc = u32::from_le_bytes(gz[gz.len() - 8..gz.len() - 4].try_into().unwrap());
        let size = u32::from_le_bytes(gz[gz.len() - 4..].try_into().unwrap());
        if crc != crc32(&out) || size as usize != out.len() {
            return Err("trailer does not match".into());
        }
        Ok(out)
    }

    /// Bytes with runs, repeats at every distance up to the window, and noise.
    fn sample(n: usize, seed: u64) -> Vec<u8> {
        let mut s = seed;
        let mut next = move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 33) as usize
        };
        let mut v: Vec<u8> = Vec::new();
        while v.len() < n {
            match next() % 4 {
                0 => v.extend((0..next() % 600).map(|_| (next() % 256) as u8)),
                1 => v.extend(std::iter::repeat_n((next() % 256) as u8, next() % 700)),
                2 if !v.is_empty() => {
                    let dist = 1 + next() % v.len().min(WINDOW);
                    for _ in 0..next() % 400 {
                        v.push(v[v.len() - dist]);
                    }
                }
                _ => v.extend(b"fn main() { return 1 } // a line of text that repeats\n"),
            }
        }
        v.truncate(n);
        v
    }

    #[test]
    fn crc32_matches_the_known_check_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn empty_tiny_and_edge_inputs_round_trip() {
        for data in [
            &b""[..],
            b"a",
            b"ab",
            b"abc",
            b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            &[0u8; 1000][..],
            &[255u8; 70_000][..],
        ] {
            assert_eq!(inflate(&gzip(data)).expect("inflates"), data, "{} bytes", data.len());
        }
    }

    #[test]
    fn every_byte_value_and_every_match_length_round_trip() {
        let all: Vec<u8> = (0..=255u8).chain(0..=255u8).collect();
        assert_eq!(inflate(&gzip(&all)).expect("inflates"), all);
        // runs of every length around the 258 cap, so each length code and its extra bits are used
        let mut v = Vec::new();
        for len in 1..=300usize {
            v.extend(std::iter::repeat_n(7u8, len));
            v.push((len % 251) as u8);
        }
        assert_eq!(inflate(&gzip(&v)).expect("inflates"), v);
    }

    #[test]
    fn seeded_mixed_data_round_trips_and_shrinks() {
        for seed in 1..=8u64 {
            let data = sample(300_000, seed);
            let gz = gzip(&data);
            assert_eq!(inflate(&gz).expect("inflates"), data, "seed {seed}");
            assert!(gz.len() < data.len(), "seed {seed}: {} of {}", gz.len(), data.len());
        }
    }

    #[test]
    fn the_output_is_the_same_every_time() {
        let data = sample(50_000, 3);
        assert_eq!(gzip(&data), gzip(&data));
    }

    #[test]
    fn a_real_gzip_reads_what_is_written() {
        let data = sample(400_000, 11);
        let gz = gzip(&data);
        let Ok(mut child) = Command::new("gzip")
            .args(["-dc"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        else {
            return; // no `gzip` on this machine: the reference inflater above still holds the format
        };
        let mut stdin = child.stdin.take().expect("stdin");
        let feeder = std::thread::spawn(move || stdin.write_all(&gz));
        let out = child.wait_with_output().expect("gzip");
        feeder.join().expect("feeder").expect("write");
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.stdout, data);
    }

    #[test]
    fn a_corrupted_member_is_not_taken_for_the_original() {
        let data = sample(20_000, 5);
        let mut gz = gzip(&data);
        let mid = gz.len() / 2;
        gz[mid] ^= 0x10;
        assert_ne!(inflate(&gz).ok().as_deref(), Some(&data[..]));
    }
}
