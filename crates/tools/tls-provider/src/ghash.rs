use core::array::from_fn;
use std::sync::OnceLock;

pub(crate) const POWERS: usize = 4;

const LADDER_BLOCKS: usize = 16;

pub(crate) const ROWS: usize = if cfg!(target_arch = "aarch64") { 16 } else { 8 };

const CLASSES: [u64; 4] = [
    0x1111_1111_1111_1111,
    0x2222_2222_2222_2222,
    0x4444_4444_4444_4444,
    0x8888_8888_8888_8888,
];

fn reduce([lo, hi, mid]: [u128; 3]) -> u128 {
    let mid = mid ^ lo ^ hi;
    let low = lo ^ (mid << 64);
    let high = hi ^ (mid >> 64);
    let high = (high << 1) | (low >> 127);
    let low = low << 1;
    let v0 = low as u64;
    let mut v1 = (low >> 64) as u64;
    let mut v2 = high as u64;
    let mut v3 = (high >> 64) as u64;
    v2 ^= v0 ^ (v0 >> 1) ^ (v0 >> 2) ^ (v0 >> 7);
    v1 ^= (v0 << 63) ^ (v0 << 62) ^ (v0 << 57);
    v3 ^= v1 ^ (v1 >> 1) ^ (v1 >> 2) ^ (v1 >> 7);
    v2 ^= (v1 << 63) ^ (v1 << 62) ^ (v1 << 57);
    (u128::from(v3) << 64) | u128::from(v2)
}

fn wide(mask: u64) -> u128 {
    (u128::from(mask) << 64) | u128::from(mask)
}

fn words(x: u64, y: u64) -> u128 {
    u128::from(x) * u128::from(y)
}

fn shifted([s0, s1, s2, s3]: [u64; 4]) -> u128 {
    u128::from(s0) ^ (u128::from(s1) << 1) ^ (u128::from(s2) << 2) ^ (u128::from(s3) << 3)
}

fn halves(x: u128) -> [u64; 3] {
    let (lo, hi) = (x as u64, (x >> 64) as u64);
    [lo, hi, lo ^ hi]
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Sums {
    classes: [[u128; 4]; 3],
    nibbles: [[u64; 4]; 3],
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Power {
    value: u128,
    trimmed: [[u64; 4]; 3],
    nibbles: [[u64; 4]; 3],
}

impl Power {
    fn new(value: u128) -> Self {
        let parts = halves(value);
        Self {
            value,
            trimmed: parts.map(|part| CLASSES.map(|mask| part & mask & !0xf)),
            nibbles: parts.map(|part| [0, 1, 2, 3].map(|bit| 0u64.wrapping_sub((part >> bit) & 1))),
        }
    }

    pub(crate) fn absorb(&self, sums: &mut Sums, x: u128) {
        for (part, value) in halves(x).into_iter().enumerate() {
            let xs = CLASSES.map(|mask| value & mask);
            for (sum, mask) in sums.nibbles[part].iter_mut().zip(&self.nibbles[part]) {
                *sum ^= value & mask;
            }
            let trimmed = &self.trimmed[part];
            for (class, sum) in sums.classes[part].iter_mut().enumerate() {
                *sum ^= words(xs[0], trimmed[class])
                    ^ words(xs[1], trimmed[(class + 3) % 4])
                    ^ words(xs[2], trimmed[(class + 2) % 4])
                    ^ words(xs[3], trimmed[(class + 1) % 4]);
            }
        }
    }

    fn times(&self, x: u128) -> u128 {
        let mut sums = Sums::default();
        self.absorb(&mut sums, x);
        finish(&sums)
    }
}

fn ladder<const N: usize>(h: u128) -> [Power; N] {
    let mut powers = [Power::new(h); N];
    let mut done = 1;
    while done < N {
        let top = powers[N - done];
        for exponent in done..(2 * done).min(N) {
            powers[N - 1 - exponent] =
                Power::new(top.times(powers[N - 1 - (exponent - done)].value));
        }
        done *= 2;
    }
    powers
}

pub(crate) struct Key {
    h: Power,
    powers: OnceLock<[Power; POWERS]>,
}

impl Key {
    pub(crate) fn new(h: u128) -> Self {
        Self {
            h: Power::new(h),
            powers: OnceLock::new(),
        }
    }

    pub(crate) fn powers(&self, blocks: usize) -> &[Power] {
        if let Some(powers) = self.powers.get() {
            return powers;
        }
        if blocks < LADDER_BLOCKS {
            return core::slice::from_ref(&self.h);
        }
        self.powers.get_or_init(|| ladder(self.h.value))
    }
}

pub(crate) fn finish(sums: &Sums) -> u128 {
    let mut parts = sums.nibbles.map(shifted);
    for (part, classes) in parts.iter_mut().zip(&sums.classes) {
        for (class, mask) in classes.iter().zip(CLASSES) {
            *part ^= class & wide(mask);
        }
    }
    reduce(parts)
}

type Entry = [u32; 4];

pub(crate) type Acc = [Entry; 16];

const LIVE: usize = if cfg!(target_arch = "aarch64") { 16 } else { 8 };

fn entry(v: u128) -> Entry {
    [
        v as u32,
        (v >> 32) as u32,
        (v >> 64) as u32,
        (v >> 96) as u32,
    ]
}

fn value(entry: Entry) -> u128 {
    entry
        .iter()
        .rev()
        .fold(0, |out, word| (out << 32) | u128::from(*word))
}

fn shifted_by<const BITS: u32>(v: u128) -> u128 {
    let low = v & ((1 << BITS) - 1);
    (v >> BITS) ^ ((low ^ (low << 5) ^ (low << 6) ^ (low << 7)) << (121 - BITS))
}

fn pairs<const N: usize, const BITS: u32>(values: &[u128]) -> [u128; N] {
    from_fn(|index| values[2 * index] ^ shifted_by::<BITS>(values[2 * index + 1]))
}

pub(crate) fn total(acc: &Acc) -> u128 {
    let [sum] = pairs::<1, 64>(&pairs::<2, 32>(&pairs::<4, 16>(&pairs::<8, 8>(
        &acc.map(value),
    ))));
    sum
}

fn times_x(v: u128) -> u128 {
    (v >> 1) ^ (0u128.wrapping_sub(v & 1) & (0xe1 << 120))
}

pub(crate) struct Tables {
    rows: Box<[[Entry; 256]]>,
    jump: Power,
}

impl Tables {
    pub(crate) fn new(key: &Key) -> Self {
        let powers = ladder::<ROWS>(key.h.value);
        let mut rows = vec![[entry(0); 256]; ROWS].into_boxed_slice();
        for (entries, power) in rows.iter_mut().zip(&powers) {
            let mut basis = [0u128; 8];
            let mut v = power.value;
            for entry in basis.iter_mut().rev() {
                *entry = v;
                v = times_x(v);
            }
            for (bit, basis) in basis.iter().enumerate() {
                let (low, high) = entries.split_at_mut(1 << bit);
                let basis = entry(*basis);
                for (out, entry) in high.iter_mut().zip(low.iter()) {
                    *out = from_fn(|word| entry[word] ^ basis[word]);
                }
            }
        }
        Self {
            rows,
            jump: powers[0],
        }
    }

    pub(crate) fn jump(&self, y: u128) -> u128 {
        self.jump.times(y)
    }

    pub(crate) fn lookups(&self, slot: usize, blocks: &[[u8; 16]], acc: &mut Acc) {
        let (parts, _) = acc.as_chunks_mut::<LIVE>();
        for (part, sums) in parts.iter_mut().enumerate() {
            let mut local = *sums;
            for (entries, block) in self.rows[slot..].iter().zip(blocks) {
                if cfg!(target_arch = "aarch64") {
                    let (words, _) = block.as_chunks::<8>();
                    let (eights, _) = local.as_chunks_mut::<8>();
                    for (sums, word) in eights.iter_mut().zip(&words[part * LIVE / 8..]) {
                        let word = u64::from_le_bytes(*word);
                        for (index, sum) in sums.iter_mut().enumerate() {
                            xor(sum, &entries[usize::from((word >> (8 * index)) as u8)]);
                        }
                    }
                } else {
                    for (sum, byte) in local.iter_mut().zip(&block[part * LIVE..]) {
                        xor(sum, &entries[usize::from(*byte)]);
                    }
                }
            }
            *sums = local;
        }
    }
}

#[inline]
fn xor(acc: &mut Entry, entry: &Entry) {
    for (word, entry) in acc.iter_mut().zip(entry) {
        *word ^= entry;
    }
}
