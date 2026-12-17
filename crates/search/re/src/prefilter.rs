use hc_memchr::frequency;
use hc_memchr::memmem::Finder;

use super::columns::{BRIEF, Columns, Seen};
use super::hir::{Class, Hir};

const MAX_LITERALS: usize = 64;
const MAX_GATHERED: usize = 1024;
const MIN_KEPT: usize = 2;
const MAX_KEPT: usize = 4;
const MAX_LENGTH: usize = 16;
const MAX_CLASS: u32 = 16;
const MAX_SET: usize = 4;
const MIN_SET_LENGTH: usize = 3;
const AHEAD: usize = 32;
pub(crate) const WINDOW: usize = 32 << 10;

#[derive(Clone, Debug)]
pub(crate) enum Prefilter {
    Substring(Box<Finder>),
    Byte1(u8),
    Byte2(u8, u8),
    Byte3(u8, u8, u8),
    Multi(Box<Multi>),
    Set(Box<Set>),
    Rare(Rare),
    Columns(Box<Columns>),
}

/// The literals of a [`Prefilter::Set`], each with its substring search, and
/// the columns that look for all of them in a rest of the haystack of at
/// most [`BRIEF`] bytes, such as one line, where a search for each literal
/// costs more than one pass over that rest.
#[derive(Clone, Debug)]
pub(crate) struct Set {
    pub(crate) finders: Box<[Finder]>,
    columns: Option<Columns>,
}

impl Set {
    /// The first place at or after `at` where a literal starts.
    #[inline]
    fn start(&self, hay: &[u8], at: usize, memo: &mut Memo) -> Option<usize> {
        match &self.columns {
            Some(columns) if hay.len().saturating_sub(at) <= BRIEF => {
                memo.keep(columns.short(hay, at))
            }
            _ => set_start(&self.finders, hay, at, hay.len(), memo),
        }
    }

    /// The start of the first literal at or after `at` and its length,
    /// without a memo.
    #[inline]
    fn first(&self, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        match &self.columns {
            Some(columns) if hay.len().saturating_sub(at) <= BRIEF => columns.short(hay, at),
            _ => find_first(&self.finders, hay, at, hay.len()),
        }
    }
}

/// A prefilter for literals that all hold one of up to three bytes at
/// `offset`: `memchr` looks for those bytes, and `multi` checks each place
/// that it finds. No search is faster while the bytes are rare in the
/// haystack, and where they are common the check runs for nearly every one
/// of them and finds no literal. Which of the two holds differs from one
/// haystack to the next and from one part of a haystack to the next, so a
/// table of byte frequencies cannot tell, and with `dense` the search finds
/// out as it goes: in each stretch of `WINDOW` bytes it counts the
/// candidates that fail within the first `SAMPLE` bytes that it reads, and
/// at the quota of the dense search it leaves the rest of the stretch to
/// that search. Counting costs no pass of its own, and a haystack shorter
/// than `SAMPLE` is searched with `memchr` alone. The bytes and the offset
/// sit in the [`Prefilter`] itself and only `multi` behind a box, so
/// `memchr` starts without a pointer to load first: with all of it behind
/// one box, one search for each line of 35 bytes took 3% to 5% longer.
#[derive(Clone, Debug)]
pub(crate) struct Rare {
    bytes: [u8; 3],
    count: usize,
    offset: usize,
    multi: Box<Multi>,
    pub(crate) dense: Option<Dense>,
}

/// How a [`Rare`] searches a stretch of the haystack in which its bytes are
/// common: with one `memmem` scan for each of two or three literals of
/// three bytes or more, and by two byte offsets otherwise.
#[derive(Clone, Debug)]
pub(crate) enum Dense {
    Set(Box<[Finder]>),
    Columns(Box<Columns>),
}

/// What a search that chooses its way at run time knows about the stretch
/// of the haystack that it searched last: the stretch runs from `from`,
/// where a search entered it, to `until`, the next multiple of `WINDOW` or
/// the end of the haystack. What happens before `sampled` is counted down in
/// `left`, and at 0 the stretch is `crowded`. A [`Rare`] counts its
/// candidates that fail, and the rest of a crowded stretch goes to its dense
/// search. A [`Prefilter::Columns`] counts the search calls that start
/// there, and those that start in the rest of a crowded stretch go to
/// [`Multi::find`]. `hay` and `len` are the address and the length of the
/// haystack. Unlike the rest of a [`Memo`] this is kept from one search
/// call to the next, so a caller that searches one haystack line by line
/// counts in each stretch once. A different haystack at the same address
/// and of the same length takes over the verdict of one stretch, which
/// changes how fast that stretch is searched and not what is found there.
#[derive(Clone, Copy, Debug, Default)]
struct Stretch {
    hay: usize,
    len: usize,
    from: usize,
    until: usize,
    sampled: usize,
    left: usize,
    crowded: bool,
}

impl Stretch {
    /// Whether `at` lies in this stretch and `hay` is its haystack.
    fn holds(&self, hay: &[u8], at: usize) -> bool {
        self.hay == hay.as_ptr().addr()
            && self.len == hay.len()
            && self.from <= at
            && at < self.until
    }

    /// The stretch that a search enters at `at`, which counts down from
    /// `quota`. With less than `SAMPLE` bytes up to its end it counts
    /// nothing.
    fn enter(hay: &[u8], at: usize, quota: usize) -> Stretch {
        let until = ((at / WINDOW + 1) * WINDOW).min(hay.len());
        Stretch {
            hay: hay.as_ptr().addr(),
            len: hay.len(),
            from: at,
            until,
            sampled: if until - at >= SAMPLE {
                at + SAMPLE
            } else {
                at
            },
            left: quota,
            crowded: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Ahead {
    found: [usize; AHEAD],
    next: usize,
    len: usize,
    from: usize,
    done: usize,
    asked: bool,
}

impl Ahead {
    fn reset(&mut self) {
        self.asked = false;
        self.from = usize::MAX;
    }

    #[inline]
    pub(crate) fn find(&mut self, finder: &Finder, hay: &[u8], at: usize) -> Option<usize> {
        if self.from <= at
            && let Some(&q) = self.found[..self.len].get(self.next)
            && q >= at
            && self
                .next
                .checked_sub(1)
                .is_none_or(|back| self.found[back] < at)
        {
            self.next += 1;
            return Some(q);
        }
        self.refill(finder, hay, at)
    }

    #[inline(never)]
    fn refill(&mut self, finder: &Finder, hay: &[u8], at: usize) -> Option<usize> {
        if !self.asked {
            self.asked = true;
            self.from = usize::MAX;
            return hay
                .get(at..)
                .and_then(|rest| finder.find(rest))
                .map(|i| at + i);
        }
        let mut from = at;
        if self.from <= at && at <= self.done {
            while let Some(back) = self.next.checked_sub(1)
                && self.found[back] >= at
            {
                self.next = back;
            }
            while let Some(&q) = self.found[..self.len].get(self.next) {
                self.next += 1;
                if q >= at {
                    return Some(q);
                }
            }
            if self.done >= hay.len() {
                return None;
            }
            from = self.done;
        }
        let (len, done) = finder.find_many(hay, from, &mut self.found);
        self.next = usize::from(len > 0);
        self.len = len;
        self.from = from;
        self.done = done;
        self.found[..len].first().copied()
    }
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

/// What a prefilter learned during one search. `set` holds what each
/// literal of a [`Prefilter::Set`] or a [`Dense::Set`] learned, so a search
/// that moves forward scans each literal about once, and `seen` holds the
/// block that a [`Columns`] compared last. Both belong to one haystack and
/// are reset before every search call and before the first match of a match
/// iterator. `fresh` holds from that reset until a [`Prefilter::Columns`]
/// searches, which so knows the first search of a call. `stretch` is what a
/// search that chooses its way at run time counted, and a reset keeps it.
/// `len` is the length of the literal that the last search of a
/// [`Prefilter::Multi`], a [`Prefilter::Columns`], or a [`Prefilter::Rare`]
/// found, which the check of the candidate knows and [`Prefilter::len`]
/// hands to a pattern that is only literals.
#[derive(Clone, Debug, Default)]
pub(crate) struct Memo {
    pub(crate) ahead: Ahead,
    set: Vec<Known>,
    phase: Phase,
    seen: Seen,
    fresh: bool,
    stretch: Stretch,
    len: usize,
}

impl Memo {
    pub(crate) fn reset(&mut self) {
        self.ahead.reset();
        self.phase = Phase::First;
        self.seen.reset();
        self.fresh = true;
    }

    /// Notes that the search found its first candidate with
    /// [`Prefilter::first`], so the candidates of a set after it are looked
    /// for as they are after a first candidate that the memo saw.
    pub(crate) fn passed(&mut self) {
        self.phase = Phase::Second;
    }

    /// The start of `span`, a literal and its length, with the length kept
    /// for [`Prefilter::len`].
    #[inline]
    fn keep(&mut self, span: Option<(usize, usize)>) -> Option<usize> {
        let (start, len) = span?;
        self.len = len;
        Some(start)
    }
}

/// One literal, or every ASCII case form of one, as a mask and a value over
/// its first 16 bytes: a position holds it when the masked bytes there equal
/// the value. A letter of which the literals hold both cases in every
/// combination has `0xdf` in the mask, so the forms of a case-insensitive
/// word take one entry and one comparison instead of one for each form.
#[derive(Clone, Debug)]
struct Entry {
    value: u128,
    mask: u128,
    len: usize,
    tail: Vec<u8>,
}

impl Entry {
    fn new(lit: &[u8], folded: impl Fn(usize) -> bool) -> Entry {
        let mut value = [0u8; 16];
        let mut mask = [0u8; 16];
        for (k, ((v, m), &byte)) in value.iter_mut().zip(&mut mask).zip(lit).enumerate() {
            *m = if folded(k) { 0xdf } else { 0xff };
            *v = byte & *m;
        }
        Entry {
            value: u128::from_le_bytes(value),
            mask: u128::from_le_bytes(mask),
            len: lit.len(),
            tail: lit.get(16..).unwrap_or_default().to_vec(),
        }
    }
}

fn entries(lits: &[Vec<u8>]) -> Vec<Entry> {
    let mut groups: Vec<(Vec<u8>, Vec<&[u8]>)> = Vec::new();
    for lit in lits {
        let key = lit.to_ascii_uppercase();
        match groups.iter_mut().find(|group| group.0 == key) {
            Some(group) => group.1.push(lit),
            None => groups.push((key, vec![lit])),
        }
    }
    let mut out = Vec::new();
    for (key, forms) in groups {
        let folded = |k: usize| forms.iter().any(|form| form[k] != forms[0][k]);
        let count = (0..key.len()).filter(|&k| folded(k)).count();
        if count > 0 && key.len() <= 16 && forms.len() == 1 << count {
            out.push(Entry::new(forms[0], folded));
        } else {
            out.extend(forms.iter().map(|form| Entry::new(form, |_| false)));
        }
    }
    out
}

#[derive(Clone, Debug)]
pub(crate) struct Multi {
    tables: [[u64; 256]; 3],
    entries: Vec<Entry>,
    width: usize,
}

impl Multi {
    pub(super) fn new(lits: &[Vec<u8>]) -> Multi {
        let width = lits.iter().map(Vec::len).min().unwrap_or(1).min(3);
        let entries = entries(lits);
        let mut tables = [[0u64; 256]; 3];
        for (i, entry) in entries.iter().enumerate() {
            let (value, mask) = (entry.value.to_le_bytes(), entry.mask.to_le_bytes());
            for (j, table) in tables.iter_mut().enumerate() {
                for (byte, slot) in (0..=u8::MAX).zip(table.iter_mut()) {
                    if j >= width || byte & mask[j] == value[j] {
                        *slot |= 1 << i;
                    }
                }
            }
        }
        Multi {
            tables,
            entries,
            width,
        }
    }

    /// The length of the first literal among `bits` that `rest` starts with.
    #[inline]
    fn hit(&self, mut bits: u64, rest: &[u8]) -> Option<usize> {
        let word = if let Some(chunk) = rest.first_chunk::<16>() {
            u128::from_le_bytes(*chunk)
        } else {
            let mut padded = [0u8; 16];
            padded[..rest.len()].copy_from_slice(rest);
            u128::from_le_bytes(padded)
        };
        while bits != 0 {
            let entry = &self.entries[bits.trailing_zeros() as usize];
            if word & entry.mask == entry.value
                && entry.len <= rest.len()
                && (entry.len <= 16 || rest[16..].starts_with(&entry.tail))
            {
                return Some(entry.len);
            }
            bits &= bits - 1;
        }
        None
    }

    /// [`Multi::hit`] as a call. With the check inlined into the loop of
    /// [`Multi::find`], that loop takes one more instruction for each
    /// position.
    #[inline(never)]
    fn check(&self, bits: u64, rest: &[u8]) -> Option<usize> {
        self.hit(bits, rest)
    }

    /// [`Multi::starts`] as a call, for the searches that check a candidate
    /// now and then: the columns, and the `memchr` search of a haystack
    /// that is long enough to count in.
    #[inline(never)]
    pub(super) fn matched(&self, rest: &[u8]) -> Option<usize> {
        self.starts(rest)
    }

    /// The length of the literal that `rest` starts with. The `memchr` loop
    /// of [`Rare::span`] inlines it: a caller that searches line by line
    /// runs that loop for a few candidates with every call, and with the
    /// check as a call one search for each line of 35 bytes took 4% longer.
    #[inline]
    fn starts(&self, rest: &[u8]) -> Option<usize> {
        let [t0, t1, t2] = &self.tables;
        let bits = match rest.first_chunk::<3>() {
            Some(&[a, b, c]) => t0[usize::from(a)] & t1[usize::from(b)] & t2[usize::from(c)],
            None if rest.len() < self.width => 0,
            None => self
                .tables
                .iter()
                .zip(rest)
                .fold(u64::MAX, |bits, (table, &byte)| {
                    bits & table[usize::from(byte)]
                }),
        };
        match bits {
            0 => None,
            bits => self.hit(bits, rest),
        }
    }

    fn find(&self, hay: &[u8], at: usize) -> Option<(usize, usize)> {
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
                        if bits != 0
                            && let Some(len) = self.check(bits, &hay[p + k..])
                        {
                            return Some((p + k, len));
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
            if bits != 0
                && let Some(len) = self.check(bits, &hay[p..])
            {
                return Some((p, len));
            }
            p += 1;
        }
        None
    }
}

/// The first place at or after `at` and before `until` where a literal of a
/// set starts, for the second and the later candidates of a search. The
/// search cuts the haystack into windows of `WINDOW` bytes at fixed
/// positions and looks for every literal in one window before it moves to
/// the next, so the scans of the later literals read bytes that the first
/// scan left in the cache, instead of each literal running ahead to its own
/// next occurrence.
fn find_set(
    finders: &[Finder],
    hay: &[u8],
    at: usize,
    until: usize,
    memo: &mut Memo,
) -> Option<usize> {
    let mut lo = at;
    while lo < until {
        let hi = ((lo / WINDOW + 1) * WINDOW).min(until);
        let mut start = usize::MAX;
        let mut len = 0;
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
            if slot.found < start {
                start = slot.found;
                len = finder.needle().len();
            }
        }
        if start != usize::MAX {
            memo.len = len;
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

/// The first place at or after `at` and before `until` where a literal of a
/// set starts, for the first candidate of a search. It searches one chunk
/// after another, and in a chunk the scan of a literal stops where an
/// earlier literal of the set was found, so a search whose first candidate
/// matches reads each literal up to that candidate and no further. The
/// chunks start small because the scan of the first literal has no hit to
/// stop at.
fn find_first(finders: &[Finder], hay: &[u8], at: usize, until: usize) -> Option<(usize, usize)> {
    let mut lo = at;
    let mut step = FIRST;
    while lo < until {
        let hi = lo.saturating_add(step).min(until);
        let mut start = hi;
        let mut len = 0;
        for finder in finders {
            let end = (start + finder.needle().len() - 1).min(hay.len());
            if let Some(p) = finder.find(&hay[lo..end]) {
                start = lo + p;
                len = finder.needle().len();
            }
        }
        if start < hi {
            return Some((start, len));
        }
        lo = hi;
        step = (step * GROWTH).min(WINDOW);
    }
    None
}

/// The first place at or after `at` and before `until` where a literal of a
/// set starts. [`find_first`] looks for it until the search has a
/// candidate, and [`find_set`] looks for the candidates after that one.
#[inline]
fn set_start(
    finders: &[Finder],
    hay: &[u8],
    at: usize,
    until: usize,
    memo: &mut Memo,
) -> Option<usize> {
    match memo.phase {
        Phase::First => {
            let found = find_first(finders, hay, at, until);
            if found.is_some() {
                memo.phase = Phase::Second;
            }
            return memo.keep(found);
        }
        Phase::Second => {
            memo.set.fill(UNKNOWN);
            memo.phase = Phase::Windows;
        }
        Phase::Windows => {}
    }
    find_set(finders, hay, at, until, memo)
}

/// The length of the first literal of a set that `rest` starts with. The
/// scans of a set return a place and not a literal, so the length is looked
/// up only for a search that has a use for it.
fn set_len(finders: &[Finder], rest: &[u8]) -> usize {
    finders
        .iter()
        .map(Finder::needle)
        .find(|needle| rest.starts_with(needle))
        .map_or(0, <[u8]>::len)
}

/// The first literal of `columns` at or after `at` and its length. The
/// columns compare a block of positions at once, which pays for a search
/// that reads `SHORT` bytes or more before it finds a literal. A rest of
/// the haystack of at most [`BRIEF`] bytes is compared in one pass by
/// [`Columns::short`], and a longer one below `SHORT` goes to
/// [`Multi::find`]. So do the calls of a
/// caller that searches line by line through a part of the haystack with a
/// literal every few lines, because each of them compares a block and uses
/// a few positions of it: the calls that start within the first `SAMPLE`
/// bytes of a stretch are counted, and once they are `SHORT` bytes apart or
/// less on average, those that start in the rest of the stretch run
/// [`Multi::find`]. Only the first search of a call is counted and sent
/// there. A match iterator resets the memo once, so it keeps the blocks
/// that it compared and stays with the columns.
fn columns_span(
    columns: &Columns,
    hay: &[u8],
    at: usize,
    memo: &mut Memo,
) -> Option<(usize, usize)> {
    let rest = hay.len() - at;
    if rest <= BRIEF {
        return columns.short(hay, at);
    }
    if rest < SHORT {
        return columns.multi().find(hay, at);
    }
    if std::mem::take(&mut memo.fresh) && hay.len() - at >= SAMPLE {
        if !memo.stretch.holds(hay, at) {
            memo.stretch = Stretch::enter(hay, at, SAMPLE / SHORT);
        } else if !memo.stretch.crowded && at < memo.stretch.sampled {
            memo.stretch.left -= 1;
            memo.stretch.crowded = memo.stretch.left == 0;
        }
        if memo.stretch.crowded {
            return columns.multi().find(hay, at);
        }
    }
    columns.find(hay, at, hay.len(), &mut memo.seen)
}

impl Dense {
    /// The dense search for `lits`, the shortest of which has `shortest`
    /// bytes. A set of four literals goes to the columns, because it scans
    /// the haystack four times and a caller that searches line by line
    /// starts those scans again with every call. So do literals that share
    /// both bytes of the columns, such as `i32`, `u32`, and `f32`: one
    /// comparison finds them all.
    fn build(lits: &[Vec<u8>], shortest: usize) -> Option<Dense> {
        let columns = Columns::build(lits, shortest);
        let shared = columns.as_ref().is_some_and(|found| found.terms() == 1);
        if lits.len() <= MAX_DENSE_SET && shortest >= MIN_SET_LENGTH && !shared {
            return Some(Dense::Set(finders(lits)));
        }
        columns.map(|found| Dense::Columns(Box::new(found)))
    }

    /// The candidates of a [`Rare`] that fail within the first `SAMPLE`
    /// bytes of a stretch before the dense search takes the stretch over.
    pub(crate) fn quota(&self) -> usize {
        match self {
            Dense::Set(finders) => SAMPLE * finders.len() / SET_GAP,
            Dense::Columns(columns) => SAMPLE * columns.terms() / COLUMNS_GAP,
        }
    }
}

impl Rare {
    /// The first place at or after `at` where a literal can start, which is
    /// one that holds one of `bytes` at `offset`.
    #[inline]
    fn candidate(&self, hay: &[u8], at: usize) -> Option<usize> {
        let [a, b, c] = self.bytes;
        let tail = hay.get(at + self.offset..)?;
        let i = match self.count {
            1 => hc_memchr::memchr(a, tail),
            2 => hc_memchr::memchr2(a, b, tail),
            _ => hc_memchr::memchr3(a, b, c, tail),
        }?;
        Some(at + i)
    }

    /// The start of the first literal at or after `at` and its length. With
    /// less than `SAMPLE` bytes left there is nothing to count in, so a
    /// caller that searches one short line with each call runs the `memchr`
    /// search alone and pays nothing for the dense one.
    #[inline]
    fn span(&self, hay: &[u8], at: usize, memo: &mut Memo) -> Option<(usize, usize)> {
        if hay.len() - at >= SAMPLE
            && let Some(dense) = &self.dense
        {
            return self.adapt(dense, hay, at, memo);
        }
        self.plain(hay, at)
    }

    /// [`Rare::span`] with `memchr` alone, which keeps nothing in a memo.
    #[inline]
    fn plain(&self, hay: &[u8], mut at: usize) -> Option<(usize, usize)> {
        loop {
            let start = self.candidate(hay, at)?;
            if let Some(len) = self.multi.starts(&hay[start..]) {
                return Some((start, len));
            }
            at = start + 1;
        }
    }

    /// [`Rare::span`] for a haystack that is long enough to count in. Each
    /// turn of the outer loop searches up to the end of one stretch, with
    /// `dense` once the stretch is crowded and with `memchr` before that. A
    /// candidate that `memchr` finds past the stretch opens the next stretch
    /// where it lies, so a part of the haystack without candidates is read
    /// once and never counted.
    #[inline(never)]
    fn adapt(
        &self,
        dense: &Dense,
        hay: &[u8],
        mut at: usize,
        memo: &mut Memo,
    ) -> Option<(usize, usize)> {
        loop {
            if !memo.stretch.holds(hay, at) {
                memo.stretch = Stretch::enter(hay, at, dense.quota());
            }
            let until = memo.stretch.until;
            if memo.stretch.crowded {
                let found = match dense {
                    Dense::Set(finders) => {
                        set_start(finders, hay, at, until, memo).map(|start| (start, memo.len))
                    }
                    Dense::Columns(columns) => columns.find(hay, at, until, &mut memo.seen),
                };
                if found.is_some() || until == hay.len() {
                    return found;
                }
                at = until;
                continue;
            }
            loop {
                let start = self.candidate(hay, at)?;
                if start >= until {
                    at = start;
                    break;
                }
                if let Some(len) = self.multi.matched(&hay[start..]) {
                    return Some((start, len));
                }
                at = start + 1;
                if start < memo.stretch.sampled {
                    memo.stretch.left -= 1;
                    if memo.stretch.left == 0 {
                        memo.stretch.crowded = true;
                        break;
                    }
                }
            }
        }
    }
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
            Prefilter::Rare(rare) => {
                let bytes = &rare.bytes[..rare.count];
                Some(bytes.iter().map(|&b| frequency(b)).sum::<u32>() * 1000)
            }
            Prefilter::Columns(columns) => Some(columns.score()),
            Prefilter::Multi(_) => Some(u32::MAX),
            Prefilter::Set(_) => None,
        }
    }

    pub(crate) fn memo(&self) -> Memo {
        let literals = match self {
            Prefilter::Set(set) => set.finders.len(),
            Prefilter::Rare(rare) => match &rare.dense {
                Some(Dense::Set(finders)) => finders.len(),
                _ => 0,
            },
            _ => 0,
        };
        Memo {
            set: vec![UNKNOWN; literals],
            ..Memo::default()
        }
    }

    /// The length of the literal at `start`, the place that the last
    /// [`Prefilter::find`] returned.
    pub(crate) fn len(&self, hay: &[u8], start: usize, memo: &Memo) -> usize {
        match self {
            Prefilter::Substring(f) => f.needle().len(),
            Prefilter::Set(set) => match memo.len {
                0 => set_len(&set.finders, &hay[start..]),
                len => len,
            },
            Prefilter::Byte1(_) | Prefilter::Byte2(..) | Prefilter::Byte3(..) => 1,
            Prefilter::Multi(_) | Prefilter::Columns(_) | Prefilter::Rare(_) => memo.len,
        }
    }

    /// Whether [`Prefilter::first`] searches the haystack from `at` on the
    /// way [`Prefilter::find`] does. That holds for every search that keeps
    /// nothing in a memo. A set keeps the next place of each literal for a
    /// row of calls, which `ahead` tells of, and looks for the first
    /// candidate of a single call without the memo. A [`Rare`] that counts
    /// its failed candidates and the columns keep what they learned of a
    /// rest of the haystack that is long enough for them.
    #[inline]
    pub(crate) fn direct(&self, hay: &[u8], at: usize, ahead: bool) -> bool {
        let rest = hay.len().saturating_sub(at);
        match self {
            Prefilter::Set(set) => !ahead || (rest <= BRIEF && set.columns.is_some()),
            Prefilter::Rare(rare) => rest < SAMPLE || rare.dense.is_none(),
            Prefilter::Columns(_) => rest < SHORT,
            _ => true,
        }
    }

    /// The start of the first literal at or after `at` and its length,
    /// found without a memo, for a caller that [`Prefilter::direct`] lets
    /// search this way. A search call looks for its first candidate here
    /// before it takes a cache, so a haystack without a literal costs this
    /// search and nothing else.
    #[inline]
    pub(crate) fn first(&self, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        let rest = hay.get(at..)?;
        let found = match self {
            Prefilter::Substring(f) => f.find(rest).map(|i| (i, f.needle().len())),
            Prefilter::Byte1(a) => hc_memchr::memchr(*a, rest).map(|i| (i, 1)),
            Prefilter::Byte2(a, b) => hc_memchr::memchr2(*a, *b, rest).map(|i| (i, 1)),
            Prefilter::Byte3(a, b, c) => hc_memchr::memchr3(*a, *b, *c, rest).map(|i| (i, 1)),
            Prefilter::Multi(m) => return m.find(hay, at),
            Prefilter::Set(set) => return set.first(hay, at),
            Prefilter::Rare(rare) => return rare.plain(hay, at),
            Prefilter::Columns(columns) if rest.len() <= BRIEF => return columns.short(hay, at),
            Prefilter::Columns(columns) => return columns.multi().find(hay, at),
        };
        found.map(|(i, len)| (at + i, len))
    }

    /// The start of the first literal at or after `at`. The length of that
    /// literal is left for [`Prefilter::len`] and not returned beside the
    /// start: with both returned, one search for each line of 35 bytes took
    /// 2% longer. A set is taken out before the call of
    /// [`Prefilter::search`], so its search is called from the search loop
    /// of the regex and not through the frame that the other kinds need,
    /// which costs a set 34 instructions for each call.
    #[inline]
    pub(crate) fn find(&self, hay: &[u8], at: usize, memo: &mut Memo) -> Option<usize> {
        match self {
            Prefilter::Set(set) => set.start(hay, at, memo),
            Prefilter::Substring(f) => memo.ahead.find(f, hay, at),
            _ => self.search(hay, at, memo),
        }
    }

    /// [`Prefilter::find`] as one function for every kind of prefilter.
    fn search(&self, hay: &[u8], at: usize, memo: &mut Memo) -> Option<usize> {
        let rest = hay.get(at..)?;
        let found = match self {
            Prefilter::Substring(f) => return memo.ahead.find(f, hay, at),
            Prefilter::Set(set) => return set.start(hay, at, memo),
            Prefilter::Byte1(a) => hc_memchr::memchr(*a, rest),
            Prefilter::Byte2(a, b) => hc_memchr::memchr2(*a, *b, rest),
            Prefilter::Byte3(a, b, c) => hc_memchr::memchr3(*a, *b, *c, rest),
            Prefilter::Multi(m) => return memo.keep(m.find(hay, at)),
            Prefilter::Columns(columns) => {
                let span = columns_span(columns, hay, at, memo);
                return memo.keep(span);
            }
            Prefilter::Rare(rare) => {
                let span = rare.span(hay, at, memo);
                return memo.keep(span);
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
                if lits.len() > MAX_GATHERED {
                    return Seq::unknown();
                }
            }
            if lits.len() <= MAX_LITERALS {
                return Seq { lits, exact };
            }
            (MIN_KEPT..=MAX_KEPT)
                .rev()
                .find_map(|keep| {
                    let mut cut: Vec<Vec<u8>> = lits
                        .iter()
                        .map(|lit| lit[..lit.len().min(keep)].to_vec())
                        .collect();
                    cut.sort();
                    cut.dedup();
                    (cut.len() <= MAX_LITERALS).then_some(Seq {
                        lits: cut,
                        exact: false,
                    })
                })
                .unwrap_or_else(Seq::unknown)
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

/// The prefilter of a pattern, built from the literals that every match
/// starts with. With `narrow`, a literal that starts with another one is
/// left out, because the shorter one occurs wherever it does, so it adds no
/// candidate. That takes no literal from a pattern for which [`exact`]
/// holds, whose matches are the literals that the prefilter finds. A pattern
/// that can also be searched from a literal after its prefix is built
/// without `narrow`, because its prefilter is rated against that search and
/// the rating depends on the literals. Without `errors`,
/// `(?:error|errors)[^:]*: \d+` was searched from `error` in place of `: `
/// and ran at 0.03 to 0.04 of the speed on a log that holds `error` on a
/// third of its lines and no match.
pub(crate) fn build(hir: &Hir, narrow: bool) -> Option<Prefilter> {
    let s = seq(hir);
    if s.lits.iter().any(Vec::is_empty) {
        return None;
    }
    let mut lits = s.lits;
    lits.sort();
    lits.dedup();
    if narrow {
        lits.dedup_by(|lit, kept| lit.starts_with(kept));
    }
    if lits.len() == 1 {
        let lit = &lits[0];
        return Some(if lit.len() == 1 {
            Prefilter::Byte1(lit[0])
        } else {
            Prefilter::Substring(Box::new(Finder::new(lit)))
        });
    }
    if lits.iter().all(|l| l.len() == 1) {
        return match lits[..] {
            [ref a, ref b] => Some(Prefilter::Byte2(a[0], b[0])),
            [ref a, ref b, ref c] => Some(Prefilter::Byte3(a[0], b[0], c[0])),
            _ => Some(Prefilter::Multi(Box::new(Multi::new(&lits)))),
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
        Some((score, offset, bytes)) if score <= RARE => Some(Prefilter::Rare(Rare {
            bytes: [
                bytes[0],
                bytes[bytes.len().min(2) - 1],
                bytes[bytes.len() - 1],
            ],
            count: bytes.len(),
            offset,
            multi: Box::new(Multi::new(&lits)),
            dense: if score > COMMON {
                Dense::build(&lits, shortest)
            } else {
                None
            },
        })),
        _ if lits.len() <= MAX_SET && shortest >= MIN_SET_LENGTH => {
            Some(Prefilter::Set(Box::new(Set {
                finders: finders(&lits),
                columns: Columns::build(&lits, shortest),
            })))
        }
        _ => Some(Columns::build(&lits, shortest).map_or_else(
            || Prefilter::Multi(Box::new(Multi::new(&lits))),
            |found| Prefilter::Columns(Box::new(found)),
        )),
    }
}

fn finders(lits: &[Vec<u8>]) -> Box<[Finder]> {
    lits.iter().map(|lit| Finder::new(lit)).collect()
}

pub(crate) const RARE: u32 = 60;

/// A [`Rare`] whose bytes rate above this gets a dense search.
const COMMON: u32 = 4;

/// The bytes from where a search enters a stretch within which a [`Rare`]
/// counts the candidates that fail.
pub(crate) const SAMPLE: usize = 2048;

/// A stretch is crowded for a [`Dense::Set`] when its sample holds a failed
/// candidate in every `SET_GAP` bytes for each literal of the set, and for
/// a [`Dense::Columns`] when it holds one in every `COLUMNS_GAP` bytes for
/// each term of the columns. Measured against the `memchr` search on
/// source code, prose, and log text, a set of two literals is the faster
/// one below about 200 bytes for each failed candidate and a set of three
/// below about 130, and the columns are still the faster one at 177. The
/// loop of the columns compares two bytes for each term, so the quota
/// grows with the terms: columns of one term ran 0.98 to 1.52 times as
/// fast with 2 failed candidates in the sample as with 10, and columns of
/// two terms 0.96 to 1.08 times as fast with 5.
const SET_GAP: usize = 400;
const COLUMNS_GAP: usize = 800;

/// The most literals of a [`Dense::Set`].
const MAX_DENSE_SET: usize = 3;

/// The bytes that a search with [`Prefilter::Columns`] has to read before
/// it finds a literal for the columns to pay. Measured on source code with
/// one search call for each line, the columns ran `in|at|on|or`, a set of
/// eleven keywords, and the names of the months at 0.68 to 0.89 of the
/// speed of [`Multi::find`] on lines of 65 to 256 bytes, and all of them
/// and the names of the weekdays at 1.2 to 2.4 times its speed on lines of
/// 257 bytes and more. With one call for each line that holds a word, which
/// start 85 and 165 bytes apart for the first two sets, they ran at 0.92
/// and 0.93. A rest of at most [`BRIEF`] bytes is left to neither of the
/// two: [`Columns::short`] compares it in one pass.
pub(crate) const SHORT: usize = 256;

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
