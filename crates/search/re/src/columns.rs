use super::prefilter::{Multi, frequency};

type Mask = u128;
type Flags = [u8; STEP];
type Scan = fn(&Columns, &[u8], usize, usize, &mut Flags) -> Option<usize>;

const STEP: usize = Mask::BITS as usize;
const SPAN: u64 = 32;
const MAX_TERMS: usize = 12;
const VERIFY: u64 = 80;

const PLAIN: [Scan; MAX_TERMS] = [
    scan::<1, false>,
    scan::<2, false>,
    scan::<3, false>,
    scan::<4, false>,
    scan::<5, false>,
    scan::<6, false>,
    scan::<7, false>,
    scan::<8, false>,
    scan::<9, false>,
    scan::<10, false>,
    scan::<11, false>,
    scan::<12, false>,
];

const FOLDED: [Scan; MAX_TERMS] = [
    scan::<1, true>,
    scan::<2, true>,
    scan::<3, true>,
    scan::<4, true>,
    scan::<5, true>,
    scan::<6, true>,
    scan::<7, true>,
    scan::<8, true>,
    scan::<9, true>,
    scan::<10, true>,
    scan::<11, true>,
    scan::<12, true>,
];

/// What a [`Columns`] filter learned from the block of positions that it
/// compared last in one haystack: bit `k` of `mask` is set when position
/// `base + k` is a candidate, and no other position from `base` up to `end`
/// is one. A later search that starts inside the block takes its candidates
/// from here instead of comparing the block again. After a scan that found
/// no candidate, `end` is the place where the scan had to stop, or
/// `usize::MAX` when that is the end of the haystack, so no later search
/// scans that range again. It belongs to one haystack and is reset before
/// every search call.
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    base: usize,
    end: usize,
    mask: Mask,
    flags: Flags,
}

impl Default for Seen {
    fn default() -> Seen {
        Seen {
            base: 0,
            end: 0,
            mask: 0,
            flags: [0; STEP],
        }
    }
}

impl Seen {
    pub(super) fn reset(&mut self) {
        self.end = 0;
    }
}

/// A prefilter for literals that have no rare byte. It reads two byte
/// offsets that every literal covers as columns. A term holds the two bytes
/// of one literal at those offsets, and a position is a candidate when both
/// columns of one term match there, so a set of literals yields no candidate
/// that mixes the bytes of two of them. `folds` holds `0x20` for a column in
/// which literals differ in ASCII case, and one term then covers both cases.
/// `scan` works through the haystack in blocks of up to 128 positions. Its
/// loop over the positions of a block has a length that is known only at run
/// time and a body without a branch, the form that the compiler turns into
/// vector instructions on every target and in every build profile without
/// code for one processor. A loop over an array of a fixed length is not
/// that form: with `lto = "fat"` the compiler unrolls it before it looks for
/// vectors and then compares one position at a time. `multi` confirms each
/// candidate.
#[derive(Clone, Debug)]
pub(crate) struct Columns {
    scan: Scan,
    offsets: [usize; 2],
    folds: [u8; 2],
    terms: [[u8; 2]; MAX_TERMS],
    rate: u64,
    multi: Multi,
    count: usize,
}

fn scan<const T: usize, const FOLD: bool>(
    columns: &Columns,
    hay: &[u8],
    from: usize,
    until: usize,
    flags: &mut Flags,
) -> Option<usize> {
    let [near, far] = columns.offsets;
    let folds = columns.folds;
    let terms: [[u8; 2]; T] = std::array::from_fn(|i| columns.terms[i]);
    let end = hay.len().checked_sub(far)?.min(until);
    let mut p = from;
    while p < end {
        let n = (end - p).min(STEP);
        let first = &hay[p + near..][..n];
        let second = &hay[p + far..][..n];
        let mut found = false;
        for ((slot, &a), &b) in flags[..n].iter_mut().zip(first).zip(second) {
            let bytes = if FOLD {
                [a | folds[0], b | folds[1]]
            } else {
                [a, b]
            };
            let mut hit = false;
            for term in &terms {
                let mut both = bytes[0] == term[0];
                both &= bytes[1] == term[1];
                hit |= both;
            }
            *slot = 0u8.wrapping_sub(u8::from(hit));
            found |= hit;
        }
        if found {
            if n < STEP {
                flags[n..].fill(0);
            }
            return Some(p);
        }
        p += n;
    }
    None
}

fn bits(flags: &Flags) -> Mask {
    flags
        .as_chunks::<8>()
        .0
        .iter()
        .rev()
        .fold(0, |mask, chunk| {
            let ones = u64::from_le_bytes(*chunk) & 0x0101_0101_0101_0101;
            mask << 8 | Mask::from(ones.wrapping_mul(0x0102_0408_1020_4080) >> 56)
        })
}

fn weight(value: u8, fold: u8) -> u64 {
    let other = if fold == 0 {
        0
    } else {
        frequency(value ^ fold)
    };
    u64::from(frequency(value) + other)
}

struct Plan {
    scan: Scan,
    offsets: [usize; 2],
    folds: [u8; 2],
    terms: [[u8; 2]; MAX_TERMS],
    rate: u64,
    cost: u64,
    count: usize,
}

impl Plan {
    fn new(lits: &[Vec<u8>], offsets: [usize; 2]) -> Option<Plan> {
        let folds = offsets.map(|offset| {
            let both = |byte: u8| {
                byte.is_ascii_alphabetic() && lits.iter().any(|lit| lit[offset] == byte ^ 0x20)
            };
            if lits.iter().any(|lit| both(lit[offset])) {
                0x20
            } else {
                0
            }
        });
        let mut terms = [[0u8; 2]; MAX_TERMS];
        let mut count = 0;
        for lit in lits {
            let key = [lit[offsets[0]] | folds[0], lit[offsets[1]] | folds[1]];
            if !terms[..count].contains(&key) {
                *terms.get_mut(count)? = key;
                count += 1;
            }
        }
        let scans = if folds == [0, 0] { &PLAIN } else { &FOLDED };
        let rate = terms[..count]
            .iter()
            .map(|term| weight(term[0], folds[0]) * weight(term[1], folds[1]))
            .sum::<u64>();
        let step = (16 + 17 * count) as u64;
        Some(Plan {
            scan: *scans.get(count.checked_sub(1)?)?,
            offsets,
            folds,
            terms,
            rate,
            cost: step * 1_000_000 + rate * SPAN * VERIFY,
            count,
        })
    }
}

impl Columns {
    pub(super) fn build(lits: &[Vec<u8>], shortest: usize) -> Option<Columns> {
        let plan = (0..shortest)
            .flat_map(|a| (a + 1..shortest).map(move |b| [a, b]))
            .filter_map(|offsets| Plan::new(lits, offsets))
            .min_by_key(|plan| plan.cost)?;
        Some(Columns {
            scan: plan.scan,
            offsets: plan.offsets,
            folds: plan.folds,
            terms: plan.terms,
            rate: plan.rate,
            multi: Multi::new(lits),
            count: plan.count,
        })
    }

    pub(super) fn score(&self) -> u32 {
        u32::try_from(self.rate).unwrap_or(u32::MAX)
    }

    /// The number of byte pairs that each position is compared with.
    pub(super) fn terms(&self) -> usize {
        self.count
    }

    /// The search that confirms the candidates, for a caller that reads too
    /// little of the haystack for the columns to pay.
    pub(super) fn multi(&self) -> &Multi {
        &self.multi
    }

    fn confirm(&self, hay: &[u8], seen: &mut Seen) -> Option<(usize, usize)> {
        while seen.mask != 0 {
            let start = seen.base + seen.mask.trailing_zeros() as usize;
            if let Some(len) = self.multi.matched(&hay[start..]) {
                return Some((start, len));
            }
            seen.mask &= seen.mask - 1;
        }
        None
    }

    /// The first literal that starts at or after `at` and before `until`,
    /// and its length. A search of the whole haystack passes its length as
    /// `until`, and a [`Rare`](super::prefilter::Rare) prefilter passes the
    /// end of the stretch of the haystack that it searches this way.
    pub(super) fn find(
        &self,
        hay: &[u8],
        at: usize,
        until: usize,
        seen: &mut Seen,
    ) -> Option<(usize, usize)> {
        let limit = hay.len().saturating_sub(self.offsets[1]).min(until);
        let mut from = at;
        if seen.base <= at && at < seen.end {
            if seen.mask != 0 {
                seen.mask &= Mask::MAX << (at - seen.base);
            }
            if let Some(found) = self.confirm(hay, seen) {
                return Some(found);
            }
            from = seen.end;
        }
        while let Some(base) = (self.scan)(self, hay, from, until, &mut seen.flags) {
            seen.base = base;
            seen.end = (base + STEP).min(limit);
            seen.mask = bits(&seen.flags);
            if let Some(found) = self.confirm(hay, seen) {
                return Some(found);
            }
            from = seen.end;
        }
        seen.base = at;
        seen.end = if until < hay.len() { until } else { usize::MAX };
        seen.mask = 0;
        None
    }
}
