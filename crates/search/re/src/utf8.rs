pub(crate) type Sequence = Vec<(u8, u8)>;

fn encode(c: u32, out: &mut [u8; 4]) -> usize {
    char::from_u32(c).map_or(0, |ch| ch.encode_utf8(out).len())
}

fn push(lo: u32, hi: u32, out: &mut Vec<Sequence>) {
    if lo > hi {
        return;
    }
    if lo <= 0xdfff && hi >= 0xd800 {
        if lo < 0xd800 {
            push(lo, 0xd7ff, out);
        }
        if hi > 0xdfff {
            push(0xe000, hi, out);
        }
        return;
    }
    for max in [0x7f, 0x7ff, 0xffff] {
        if lo <= max && hi > max {
            push(lo, max, out);
            push(max + 1, hi, out);
            return;
        }
    }
    if hi <= 0x7f {
        out.push(vec![(lo as u8, hi as u8)]);
        return;
    }
    for i in 1..4 {
        let mask: u32 = (1 << (6 * i)) - 1;
        if lo & !mask != hi & !mask {
            if lo & mask != 0 {
                push(lo, lo | mask, out);
                push((lo | mask) + 1, hi, out);
                return;
            }
            if hi & mask != mask {
                push(lo, (hi & !mask) - 1, out);
                push(hi & !mask, hi, out);
                return;
            }
        }
    }
    let mut a = [0u8; 4];
    let mut b = [0u8; 4];
    let n = encode(lo, &mut a);
    encode(hi, &mut b);
    out.push((0..n).map(|i| (a[i], b[i])).collect());
}

pub(crate) fn sequences(ranges: &[(u32, u32)]) -> Vec<Sequence> {
    let mut out = Vec::new();
    for &(lo, hi) in ranges {
        push(lo, hi.min(0x10_ffff), &mut out);
    }
    out
}
