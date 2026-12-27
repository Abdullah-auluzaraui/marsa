//! How Windows writes down whether the night light is on. There is no function for it, only a value in the registry,
//! so whatever does not look exactly as known is left alone.

const HEAD: [u8; 10] = [0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6];
const INNER: [u8; 4] = [0x43, 0x42, 1, 0];
const ON: [u8; 2] = [0x10, 0];
const REST: [u8; 2] = [0xd0, 0x0a];

/// When it was written, where that ends, and whether the light is on.
fn read(b: &[u8]) -> Option<(u64, usize, bool)> {
    let after = b.strip_prefix(&HEAD)?;
    let n = after.iter().take(9).position(|x| x & 0x80 == 0)? + 1;
    let at = after[..n].iter().rev().fold(0, |v, x| v << 7 | (x & 0x7f) as u64);
    let rest = after[n..].strip_prefix(&[0x2a, 0x2b, 0x0e])?;
    let (len, rest) = rest.split_first()?;
    if rest.len() < *len as usize {
        return None;
    }
    let rest = rest.strip_prefix(&INNER)?;
    let on = rest.starts_with(&ON);
    rest[if on { 2 } else { 0 }..].starts_with(&REST).then_some((at, HEAD.len() + n, on))
}
pub fn is_on(b: &[u8]) -> Option<bool> {
    read(b).map(|r| r.2)
}
/// The same with the light the other way round, written at `now` (seconds since 1970).
pub fn flipped(b: &[u8], now: u64) -> Option<Vec<u8>> {
    let (at, end, on) = read(b)?;
    let mut out = HEAD.to_vec();
    // Windows only takes what is newer than what it has.
    let mut t = now.max(at + 1);
    while t > 0x7f {
        out.push(t as u8 | 0x80);
        t >>= 7;
    }
    out.push(t as u8);
    let len = b[end + 3];
    out.extend([0x2a, 0x2b, 0x0e, if on { len.checked_sub(2)? } else { len.checked_add(2)? }]);
    out.extend(INNER);
    if !on {
        out.extend(ON);
    }
    out.extend(&b[end + 4 + INNER.len() + if on { 2 } else { 0 }..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// As Windows 11 wrote it.
    const OFF: [u8; 41] = [
        0x43, 0x42, 1, 0, 0x0a, 2, 1, 0, 0x2a, 6, 0xeb, 0x93, 0x9e, 0xd2, 6, 0x2a, 0x2b, 0x0e, 0x13, 0x43, 0x42, 1, 0, 0xd0, 0x0a, 2, 0xc6, 0x14, 0xd2, 0xb5, 0xa5, 0xbb, 0xbc, 0xda, 0xc2, 0xee, 1, 0,
        0, 0, 0,
    ];
    #[test]
    fn turns_on_and_off() {
        assert_eq!(is_on(&OFF), Some(false));
        let on = flipped(&OFF, 0).unwrap();
        assert_eq!((is_on(&on), on.len(), on[18]), (Some(true), 43, 0x15));
        assert_eq!(on[10..15], [0xec, 0x93, 0x9e, 0xd2, 6]);
        assert_eq!(on[19..27], [0x43, 0x42, 1, 0, 0x10, 0, 0xd0, 0x0a]);
        let off = flipped(&on, 0).unwrap();
        assert_eq!((&off[..10], &off[15..]), (&OFF[..10], &OFF[15..]));
        assert_eq!(read(&flipped(&OFF, 1_900_000_000).unwrap()).unwrap().0, 1_900_000_000);
    }
    #[test]
    fn leaves_the_unknown_alone() {
        for n in 0..38 {
            assert_eq!(flipped(&OFF[..n], 0), None, "{n}");
        }
        let mut odd = OFF;
        odd[23] = 0x11;
        assert_eq!((is_on(&odd), is_on(&[0; 60])), (None, None));
    }
}
