use std::array::from_fn;
use std::ops::{BitAnd, BitXor, Not, Shr};

use crate::LANES;
use crate::buffer::oneshot_lanes;

pub(crate) fn run<W: Copy, const S: usize, const N: usize, const B: usize, const L: usize>(
    messages: [&[u8]; LANES],
    init: [W; S],
    length: impl Fn(&[u8]) -> [u8; L],
    words: impl Fn(&[u8; B]) -> [W; N],
    rounds: impl Fn(&mut [[W; LANES]; S], &[[W; LANES]; N]),
) -> Option<[[W; S]; LANES]> {
    let mut state = init.map(|word| [word; LANES]);
    let done = oneshot_lanes(messages, length, |blocks| {
        let loaded = blocks.map(&words);
        rounds(
            &mut state,
            &std::array::from_fn(|i| std::array::from_fn(|lane| loaded[lane][i])),
        );
    });
    done.then(|| std::array::from_fn(|lane| std::array::from_fn(|j| state[j][lane])))
}

pub(crate) fn single<W: Copy, const S: usize, const N: usize>(
    state: &mut [W; S],
    w: [W; N],
    rounds: impl Fn(&mut [[W; 1]; S], &[[W; 1]; N]),
) {
    let mut wide = state.map(|word| [word]);
    rounds(&mut wide, &w.map(|word| [word]));
    *state = wide.map(|[word]| word);
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub(crate) fn native_sha() -> bool {
    std::arch::is_x86_feature_detected!("sha") && std::arch::is_x86_feature_detected!("sse4.1")
}

#[cfg(target_arch = "aarch64")]
pub(crate) fn native_sha() -> bool {
    std::arch::is_aarch64_feature_detected!("sha2")
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
pub(crate) const fn native_sha() -> bool {
    false
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub(crate) fn native_sha512() -> bool {
    std::arch::is_x86_feature_detected!("avx2")
}

#[cfg(target_arch = "aarch64")]
pub(crate) fn native_sha512() -> bool {
    std::arch::is_aarch64_feature_detected!("sha3")
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
pub(crate) const fn native_sha512() -> bool {
    false
}

pub(crate) trait Word:
    Copy + BitAnd<Output = Self> + BitXor<Output = Self> + Not<Output = Self> + Shr<u32, Output = Self>
{
    fn plus(self, other: Self) -> Self;
    fn right(self, by: u32) -> Self;
}

impl Word for u32 {
    fn plus(self, other: Self) -> Self {
        self.wrapping_add(other)
    }

    fn right(self, by: u32) -> Self {
        self.rotate_right(by)
    }
}

impl Word for u64 {
    fn plus(self, other: Self) -> Self {
        self.wrapping_add(other)
    }

    fn right(self, by: u32) -> Self {
        self.rotate_right(by)
    }
}

pub(crate) struct Shifts {
    pub(crate) big0: [u32; 3],
    pub(crate) big1: [u32; 3],
    pub(crate) small0: [u32; 3],
    pub(crate) small1: [u32; 3],
}

fn big<W: Word>(x: W, [p, q, r]: [u32; 3]) -> W {
    x.right(p) ^ x.right(q) ^ x.right(r)
}

fn small<W: Word>(x: W, [p, q, r]: [u32; 3]) -> W {
    x.right(p) ^ x.right(q) ^ (x >> r)
}

pub(crate) fn sha2<W: Word, const R: usize>(
    state: &mut [[W; LANES]; 8],
    words: &[[W; LANES]; 16],
    constants: &[W; R],
    shifts: &Shifts,
) {
    let mut w = *words;
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (t, &constant) in constants.iter().enumerate() {
        let slot = t % 16;
        if t >= 16 {
            let (near, middle, far, old) =
                (w[(t + 14) % 16], w[(t + 9) % 16], w[(t + 1) % 16], w[slot]);
            w[slot] = from_fn(|lane| {
                small(near[lane], shifts.small1)
                    .plus(middle[lane])
                    .plus(small(far[lane], shifts.small0))
                    .plus(old[lane])
            });
        }
        let x = w[slot];
        let first: [W; LANES] = from_fn(|lane| {
            h[lane]
                .plus(big(e[lane], shifts.big1))
                .plus((e[lane] & f[lane]) ^ (!e[lane] & g[lane]))
                .plus(constant)
                .plus(x[lane])
        });
        let second: [W; LANES] = from_fn(|lane| {
            big(a[lane], shifts.big0)
                .plus((a[lane] & b[lane]) ^ (a[lane] & c[lane]) ^ (b[lane] & c[lane]))
        });
        h = g;
        g = f;
        f = e;
        e = from_fn(|lane| d[lane].plus(first[lane]));
        d = c;
        c = b;
        b = a;
        a = from_fn(|lane| first[lane].plus(second[lane]));
    }
    for (word, add) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *word = from_fn(|lane| word[lane].plus(add[lane]));
    }
}
