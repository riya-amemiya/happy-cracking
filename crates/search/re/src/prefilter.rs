use memchr::memmem::Finder;

use super::hir::{Class, Hir};

const MAX_LITERALS: usize = 64;
const MAX_LENGTH: usize = 16;
const MAX_CLASS: u32 = 16;
const MAX_SET: usize = 4;
const MIN_SET_LENGTH: usize = 3;
pub(crate) const WINDOW: usize = 32 << 10;

#[derive(Clone, Debug)]
pub(crate) enum Prefilter {
    Substring(Box<Finder<'static>>),
    Byte1(u8),
    Byte2(u8, u8),
    Byte3(u8, u8, u8),
    Multi(Box<Multi>),
    Set(Box<[Finder<'static>]>),
    Rare {
        bytes: [u8; 3],
        count: usize,
        offset: usize,
        multi: Box<Multi>,
    },
}

/// What one literal of a [`Prefilter::Set`] learned from its last scan,
/// which started at `from` and ended with its window: `found` is the first
/// place from there on where the literal starts, or `usize::MAX` when the
/// rest of the window holds none, and that answer stands for every start
/// from `from` up to `last`.
#[derive(Clone, Copy, Debug)]
struct Known {
    from: usize,
    last: usize,
    found: usize,
}

const UNKNOWN: Known = Known {
    from: usize::MAX,
    last: 0,
    found: usize::MAX,
};

/// How far a search has come with a [`Prefilter::Set`]. [`find_first`]
/// looks for the first candidate without the memo, and the memo is cleared
/// only when the search asks for a second one, so a search whose first
/// candidate matches never writes it.
#[derive(Clone, Copy, Debug, Default)]
enum Phase {
    #[default]
    First,
    Second,
    Windows,
}

/// What each literal of a [`Prefilter::Set`] learned during one search, so
/// a search that moves forward scans each literal about once. A memo
/// belongs to one haystack and is reset before every search call and before
/// the first match of a match iterator.
#[derive(Clone, Debug, Default)]
pub(crate) struct Memo {
    set: Vec<Known>,
    phase: Phase,
}

impl Memo {
    pub(crate) fn reset(&mut self) {
        self.phase = Phase::First;
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Multi {
    tables: [[u64; 256]; 3],
    lits: Vec<Vec<u8>>,
    heads: Vec<(u64, u64)>,
    width: usize,
}

fn head(lit: &[u8]) -> (u64, u64) {
    let mut value = [0u8; 8];
    let mut mask = [0u8; 8];
    for (k, &byte) in lit.iter().take(8).enumerate() {
        value[k] = byte;
        mask[k] = 0xff;
    }
    (u64::from_le_bytes(value), u64::from_le_bytes(mask))
}

impl Multi {
    fn new(lits: Vec<Vec<u8>>) -> Multi {
        let width = lits.iter().map(Vec::len).min().unwrap_or(1).min(3);
        let mut tables = [[0u64; 256]; 3];
        for (i, lit) in lits.iter().enumerate() {
            for (j, table) in tables.iter_mut().enumerate() {
                if j < width {
                    table[usize::from(lit[j])] |= 1 << i;
                } else {
                    for entry in table.iter_mut() {
                        *entry |= 1 << i;
                    }
                }
            }
        }
        let heads = lits.iter().map(|lit| head(lit)).collect();
        Multi {
            tables,
            lits,
            heads,
            width,
        }
    }

    #[inline]
    fn hit(&self, mut bits: u64, rest: &[u8]) -> Option<usize> {
        if let Some(word) = rest.first_chunk::<8>() {
            let word = u64::from_le_bytes(*word);
            while bits != 0 {
                let i = bits.trailing_zeros() as usize;
                let (value, mask) = self.heads[i];
                let lit = &self.lits[i];
                if word & mask == value && (lit.len() <= 8 || rest.starts_with(lit)) {
                    return Some(i);
                }
                bits &= bits - 1;
            }
            return None;
        }
        while bits != 0 {
            let i = bits.trailing_zeros() as usize;
            if rest.starts_with(&self.lits[i]) {
                return Some(i);
            }
            bits &= bits - 1;
        }
        None
    }

    #[inline]
    fn verify(&self, bits: u64, rest: &[u8]) -> bool {
        self.hit(bits, rest).is_some()
    }

    #[inline]
    fn candidates(&self, rest: &[u8]) -> u64 {
        let mut bits = u64::MAX;
        for (table, &byte) in self.tables.iter().zip(rest).take(self.width) {
            bits &= table[usize::from(byte)];
        }
        bits
    }

    fn matched_len(&self, rest: &[u8]) -> usize {
        self.hit(self.candidates(rest), rest)
            .map_or(0, |i| self.lits[i].len())
    }

    #[inline]
    fn check(&self, rest: &[u8]) -> bool {
        if rest.len() < self.width {
            return false;
        }
        let bits = self.candidates(rest);
        bits != 0 && self.verify(bits, rest)
    }

    /// The first place at or after `at` where one of the literals starts.
    /// It stays a call: inlined into [`Prefilter::find`] next to the window
    /// search of [`find_set`], its loop takes two more instructions for
    /// each block of eight positions.
    #[inline(never)]
    fn find(&self, hay: &[u8], at: usize) -> Option<usize> {
        let [t0, t1, t2] = &self.tables;
        let last = hay.len().checked_sub(self.width)?;
        let mut p = at;
        if self.width == 3 {
            while p + 8 <= last {
                let w = &hay[p..p + 10];
                let mut any = 0u64;
                let mut each = [0u64; 8];
                for (k, slot) in each.iter_mut().enumerate() {
                    *slot = t0[usize::from(w[k])]
                        & t1[usize::from(w[k + 1])]
                        & t2[usize::from(w[k + 2])];
                    any |= *slot;
                }
                if any != 0 {
                    for (k, &bits) in each.iter().enumerate() {
                        if bits != 0 && self.verify(bits, &hay[p + k..]) {
                            return Some(p + k);
                        }
                    }
                }
                p += 8;
            }
        }
        while p <= last {
            let mut bits = t0[usize::from(hay[p])];
            if self.width > 1 {
                bits &= t1[usize::from(hay[p + 1])];
            }
            if self.width > 2 {
                bits &= t2[usize::from(hay[p + 2])];
            }
            if bits != 0 && self.verify(bits, &hay[p..]) {
                return Some(p);
            }
            p += 1;
        }
        None
    }
}

/// The first place at or after `at` where a literal of a set starts, for
/// the second and the later candidates of a search. The search cuts the
/// haystack into windows of `WINDOW` bytes at fixed positions and looks for
/// every literal in one window before it moves to the next, so the scans of
/// the later literals read bytes that the first scan left in the cache,
/// instead of each literal running ahead to its own next occurrence.
fn find_set(finders: &[Finder<'static>], hay: &[u8], at: usize, memo: &mut Memo) -> Option<usize> {
    let mut lo = at;
    while lo < hay.len() {
        let hi = ((lo / WINDOW + 1) * WINDOW).min(hay.len());
        let mut start = usize::MAX;
        for (finder, slot) in finders.iter().zip(&mut memo.set) {
            if lo < slot.from || slot.last < lo {
                let end = (hi + finder.needle().len() - 1).min(hay.len());
                let found = finder.find(&hay[lo..end]).map_or(usize::MAX, |p| p + lo);
                *slot = Known {
                    from: lo,
                    last: found.min(hi - 1),
                    found,
                };
            }
            start = start.min(slot.found);
        }
        if start != usize::MAX {
            return Some(start);
        }
        lo = hi;
    }
    None
}

/// The first chunk that [`find_first`] searches. Each chunk after it is
/// `GROWTH` times as long, up to `WINDOW`.
const FIRST: usize = 256;
const GROWTH: usize = 4;

/// The first place at or after `at` where a literal of a set starts, for
/// the first candidate of a search. It searches one chunk after another,
/// and in a chunk the scan of a literal stops where an earlier literal of
/// the set was found, so a search whose first candidate matches reads each
/// literal up to that candidate and no further. The chunks start small
/// because the scan of the first literal has no hit to stop at.
fn find_first(finders: &[Finder<'static>], hay: &[u8], at: usize) -> Option<usize> {
    let mut lo = at;
    let mut step = FIRST;
    while lo < hay.len() {
        let hi = lo.saturating_add(step).min(hay.len());
        let mut start = hi;
        for finder in finders {
            let end = (start + finder.needle().len() - 1).min(hay.len());
            if let Some(p) = finder.find(&hay[lo..end]) {
                start = lo + p;
            }
        }
        if start < hi {
            return Some(start);
        }
        lo = hi;
        step = (step * GROWTH).min(WINDOW);
    }
    None
}

impl Prefilter {
    pub(crate) fn score(&self) -> Option<u32> {
        match self {
            Prefilter::Substring(finder) => Some(rate(finder.needle())),
            Prefilter::Byte1(a) => Some(frequency(*a) * 1000),
            Prefilter::Byte2(a, b) => Some((frequency(*a) + frequency(*b)) * 1000),
            Prefilter::Byte3(a, b, c) => {
                Some((frequency(*a) + frequency(*b) + frequency(*c)) * 1000)
            }
            Prefilter::Rare { bytes, count, .. } => {
                Some(bytes[..*count].iter().map(|&b| frequency(b)).sum::<u32>() * 1000)
            }
            Prefilter::Multi(_) => Some(u32::MAX),
            Prefilter::Set(_) => None,
        }
    }

    pub(crate) fn memo(&self) -> Memo {
        match self {
            Prefilter::Set(finders) => Memo {
                set: vec![UNKNOWN; finders.len()],
                ..Memo::default()
            },
            _ => Memo::default(),
        }
    }

    pub(crate) fn matched_len(&self, hay: &[u8], start: usize) -> usize {
        match self {
            Prefilter::Substring(f) => f.needle().len(),
            Prefilter::Set(finders) => finders
                .iter()
                .map(Finder::needle)
                .find(|needle| hay[start..].starts_with(needle))
                .map_or(0, <[u8]>::len),
            Prefilter::Byte1(_) | Prefilter::Byte2(..) | Prefilter::Byte3(..) => 1,
            Prefilter::Multi(multi) | Prefilter::Rare { multi, .. } => {
                multi.matched_len(&hay[start..])
            }
        }
    }

    #[inline]
    pub(crate) fn find(&self, hay: &[u8], at: usize, memo: &mut Memo) -> Option<usize> {
        let rest = hay.get(at..)?;
        let found = match self {
            Prefilter::Substring(f) => f.find(rest),
            Prefilter::Set(finders) => {
                match memo.phase {
                    Phase::First => {
                        memo.phase = Phase::Second;
                        return find_first(finders, hay, at);
                    }
                    Phase::Second => {
                        memo.set.fill(UNKNOWN);
                        memo.phase = Phase::Windows;
                    }
                    Phase::Windows => {}
                }
                return find_set(finders, hay, at, memo);
            }
            Prefilter::Byte1(a) => memchr::memchr(*a, rest),
            Prefilter::Byte2(a, b) => memchr::memchr2(*a, *b, rest),
            Prefilter::Byte3(a, b, c) => memchr::memchr3(*a, *b, *c, rest),
            Prefilter::Multi(m) => return m.find(hay, at),
            Prefilter::Rare {
                bytes: [a, b, c],
                count,
                offset,
                multi,
            } => {
                let mut from = at + offset;
                loop {
                    let tail = hay.get(from..)?;
                    let i = match count {
                        1 => memchr::memchr(*a, tail),
                        2 => memchr::memchr2(*a, *b, tail),
                        _ => memchr::memchr3(*a, *b, *c, tail),
                    }?;
                    let start = from + i - offset;
                    if multi.check(&hay[start..]) {
                        return Some(start);
                    }
                    from += i + 1;
                }
            }
        };
        found.map(|i| at + i)
    }
}

struct Seq {
    lits: Vec<Vec<u8>>,
    exact: bool,
}

impl Seq {
    fn unknown() -> Seq {
        Seq {
            lits: vec![Vec::new()],
            exact: false,
        }
    }

    fn empty() -> Seq {
        Seq {
            lits: vec![Vec::new()],
            exact: true,
        }
    }
}

fn encode(c: u32) -> Option<Vec<u8>> {
    let mut buf = [0u8; 4];
    char::from_u32(c).map(|ch| ch.encode_utf8(&mut buf).as_bytes().to_vec())
}

fn class_seq(class: &Class) -> Seq {
    let lits: Option<Vec<Vec<u8>>> = match class {
        Class::Bytes(ranges) => {
            let count: u32 = ranges
                .iter()
                .map(|&(a, b)| u32::from(b) - u32::from(a) + 1)
                .sum();
            (count <= MAX_CLASS).then(|| {
                ranges
                    .iter()
                    .flat_map(|&(a, b)| (a..=b).map(|x| vec![x]))
                    .collect()
            })
        }
        Class::Unicode(ranges) => {
            let count: u32 = ranges.iter().map(|&(a, b)| b - a + 1).sum();
            if count <= MAX_CLASS {
                ranges
                    .iter()
                    .flat_map(|&(a, b)| (a..=b).filter_map(encode))
                    .map(Some)
                    .collect()
            } else {
                None
            }
        }
    };
    match lits {
        Some(lits) if !lits.is_empty() => Seq { lits, exact: true },
        _ => Seq::unknown(),
    }
}

fn seq(hir: &Hir) -> Seq {
    match hir {
        Hir::Empty | Hir::Look(_) => Seq::empty(),
        Hir::Literal(bytes) => Seq {
            lits: vec![bytes.clone()],
            exact: true,
        },
        Hir::Class(class) => class_seq(class),
        Hir::Capture { sub, .. } => seq(sub),
        Hir::Repeat { min, max, sub, .. } => {
            if *min == 0 {
                return Seq::unknown();
            }
            let inner = seq(sub);
            Seq {
                lits: inner.lits,
                exact: inner.exact && *min == 1 && *max == Some(1),
            }
        }
        Hir::Alt(items) => {
            let mut lits = Vec::new();
            let mut exact = true;
            for item in items {
                let s = seq(item);
                exact &= s.exact;
                lits.extend(s.lits);
                if lits.len() > MAX_LITERALS {
                    return Seq::unknown();
                }
            }
            Seq { lits, exact }
        }
        Hir::Concat(items) => {
            let mut acc = Seq::empty();
            for item in items {
                if !acc.exact {
                    break;
                }
                let s = seq(item);
                if acc.lits.len() * s.lits.len() > MAX_LITERALS {
                    acc.exact = false;
                    break;
                }
                let mut next = Vec::with_capacity(acc.lits.len() * s.lits.len());
                for a in &acc.lits {
                    for b in &s.lits {
                        let mut lit = a.clone();
                        lit.extend_from_slice(b);
                        next.push(lit);
                    }
                }
                acc = Seq {
                    lits: next,
                    exact: s.exact,
                };
                if acc.lits.iter().any(|l| l.len() > MAX_LENGTH) {
                    for lit in &mut acc.lits {
                        lit.truncate(MAX_LENGTH);
                    }
                    acc.exact = false;
                }
            }
            acc
        }
    }
}

pub(crate) fn build(hir: &Hir) -> Option<Prefilter> {
    let s = seq(hir);
    if s.lits.iter().any(Vec::is_empty) {
        return None;
    }
    let mut lits = s.lits;
    lits.sort();
    lits.dedup();
    if lits.len() == 1 {
        let lit = &lits[0];
        return Some(if lit.len() == 1 {
            Prefilter::Byte1(lit[0])
        } else {
            Prefilter::Substring(Box::new(Finder::new(lit).into_owned()))
        });
    }
    if lits.iter().all(|l| l.len() == 1) {
        return match lits[..] {
            [ref a, ref b] => Some(Prefilter::Byte2(a[0], b[0])),
            [ref a, ref b, ref c] => Some(Prefilter::Byte3(a[0], b[0], c[0])),
            _ => Some(Prefilter::Multi(Box::new(Multi::new(lits)))),
        };
    }
    let shortest = lits.iter().map(Vec::len).min().unwrap_or(0);
    let mut best: Option<(u32, usize, Vec<u8>)> = None;
    for offset in 0..shortest {
        let mut bytes: Vec<u8> = lits.iter().map(|l| l[offset]).collect();
        bytes.sort_unstable();
        bytes.dedup();
        if bytes.len() > 3 {
            continue;
        }
        let score: u32 = bytes.iter().map(|&b| frequency(b)).sum();
        if best.as_ref().is_none_or(|b| score < b.0) {
            best = Some((score, offset, bytes));
        }
    }
    match best {
        Some((score, offset, bytes)) if score <= RARE => Some(Prefilter::Rare {
            bytes: [
                bytes[0],
                bytes[bytes.len().min(2) - 1],
                bytes[bytes.len() - 1],
            ],
            count: bytes.len(),
            offset,
            multi: Box::new(Multi::new(lits)),
        }),
        _ if lits.len() <= MAX_SET && shortest >= MIN_SET_LENGTH => Some(Prefilter::Set(
            lits.iter()
                .map(|lit| Finder::new(lit).into_owned())
                .collect(),
        )),
        _ => Some(Prefilter::Multi(Box::new(Multi::new(lits)))),
    }
}

pub(crate) const RARE: u32 = 60;

pub(crate) fn rate(needle: &[u8]) -> u32 {
    let mut low = [u32::MAX; 2];
    for &b in needle {
        let f = frequency(b);
        if f < low[0] {
            low = [f, low[0]];
        } else if f < low[1] {
            low[1] = f;
        }
    }
    match low {
        [u32::MAX, _] => u32::MAX,
        [f, u32::MAX] => f * 1000,
        [a, b] => a * b,
    }
}

pub(crate) fn frequency(byte: u8) -> u32 {
    match byte {
        b' ' => 150,
        b'e' => 90,
        b't' => 65,
        b'a' => 60,
        b'o' | b'i' | b'n' => 55,
        b's' | b'r' => 50,
        b'h' => 35,
        b'l' => 32,
        b'd' => 30,
        b'c' => 25,
        b'u' => 22,
        b'm' | b'\n' => 20,
        b'f' => 18,
        b'p' => 16,
        b'g' => 15,
        b'w' => 13,
        b'y' => 12,
        b'b' => 11,
        b'0'..=b'9' => 10,
        b'v' => 8,
        b'A'..=b'Z' => frequency(byte.to_ascii_lowercase()) / 10 + 1,
        b'k' | b'.' | b',' | b'_' | b'-' | b'/' | b':' | b'(' | b')' | b'=' => 5,
        b'!'..=b'~' => 2,
        _ => 1,
    }
}

pub(crate) fn exact(hir: &Hir) -> bool {
    let s = seq(hir);
    let mut looks = Vec::new();
    hir.looks(&mut looks);
    if !s.exact || !looks.is_empty() || s.lits.iter().any(Vec::is_empty) {
        return false;
    }
    let mut lits = s.lits;
    lits.sort();
    lits.dedup();
    lits.windows(2).all(|pair| !pair[1].starts_with(&pair[0]))
}

pub(crate) fn literal(hir: &Hir) -> Option<Vec<u8>> {
    match hir {
        Hir::Literal(bytes) if !bytes.is_empty() => Some(bytes.clone()),
        _ => None,
    }
}
