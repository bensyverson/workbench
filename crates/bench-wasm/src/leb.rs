//! LEB128, the wasm binary format's integer encoding.

/// Appends `v` as an unsigned LEB128.
pub fn write_u(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Appends `v` as a signed LEB128 (the shortest form).
pub fn write_s(out: &mut Vec<u8>, mut v: i64) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        let done = (v == 0 && byte & 0x40 == 0) || (v == -1 && byte & 0x40 != 0);
        if done {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(v: u64) -> Vec<u8> {
        let mut o = Vec::new();
        write_u(&mut o, v);
        o
    }
    fn s(v: i64) -> Vec<u8> {
        let mut o = Vec::new();
        write_s(&mut o, v);
        o
    }

    #[test]
    fn unsigned_edges() {
        assert_eq!(u(0), [0x00]);
        assert_eq!(u(127), [0x7f]);
        assert_eq!(u(128), [0x80, 0x01]);
        assert_eq!(u(16383), [0xff, 0x7f]);
        assert_eq!(u(16384), [0x80, 0x80, 0x01]);
        assert_eq!(u(624485), [0xe5, 0x8e, 0x26]);
        assert_eq!(u(u32::MAX.into()), [0xff, 0xff, 0xff, 0xff, 0x0f]);
        assert_eq!(
            u(u64::MAX),
            [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01]
        );
    }

    #[test]
    fn signed_edges() {
        assert_eq!(s(0), [0x00]);
        assert_eq!(s(1), [0x01]);
        assert_eq!(s(63), [0x3f]);
        assert_eq!(s(64), [0xc0, 0x00]);
        assert_eq!(s(-1), [0x7f]);
        assert_eq!(s(-64), [0x40]);
        assert_eq!(s(-65), [0xbf, 0x7f]);
        assert_eq!(s(-123456), [0xc0, 0xbb, 0x78]);
        assert_eq!(s(i32::MIN.into()), [0x80, 0x80, 0x80, 0x80, 0x78]);
        assert_eq!(s(i32::MAX.into()), [0xff, 0xff, 0xff, 0xff, 0x07]);
        assert_eq!(
            s(i64::MIN),
            [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x7f]
        );
        assert_eq!(
            s(i64::MAX),
            [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]
        );
    }

    #[test]
    fn every_length_boundary_round_trips() {
        fn read_u(b: &[u8]) -> u64 {
            b.iter().rev().fold(0, |acc, x| (acc << 7) | u64::from(x & 0x7f))
        }
        for shift in 0..64 {
            for d in [-1i64, 0, 1] {
                let v = (1u64 << shift).wrapping_add_signed(d);
                let bytes = u(v);
                assert_eq!(read_u(&bytes), v);
                assert!(bytes.last().is_some_and(|b| b & 0x80 == 0));
                assert!(bytes[..bytes.len() - 1].iter().all(|b| b & 0x80 != 0));
            }
        }
    }
}
