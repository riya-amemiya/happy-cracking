use std::collections::HashMap;

use super::hir::Kind;
use super::nfa::{Looks, Nfa, State};
use super::sparse::SparseSet;

const MATCH: u32 = 1 << 31;
const START: u32 = 1 << 30;
const MASK: u32 = START - 1;
const UNKNOWN: u32 = MASK;
const DEAD: u32 = 0;
const CLEAR_LIMIT: usize = 16;

pub(crate) struct GaveUp;

/// Finds the next position at or after `at` where a match can start, so
/// the forward scan can jump over input that a prefilter or an inner
/// literal rules out. Each implementation gets its own copy of the scan,
/// and `ACTIVE` lets the copy without a skip drop the calls entirely.
pub(crate) trait Skip {
    const ACTIVE: bool;

    fn next(&mut self, at: usize) -> Result<Option<usize>, GaveUp>;
}

/// The scan that never skips.
pub(crate) struct NoSkip;

impl Skip for NoSkip {
    const ACTIVE: bool = false;

    fn next(&mut self, at: usize) -> Result<Option<usize>, GaveUp> {
        Ok(Some(at))
    }
}

/// A skip given as a closure.
pub(crate) struct Jump<F>(pub(crate) F);

impl<F: FnMut(usize) -> Result<Option<usize>, GaveUp>> Skip for Jump<F> {
    const ACTIVE: bool = true;

    fn next(&mut self, at: usize) -> Result<Option<usize>, GaveUp> {
        (self.0)(at)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    ctx: Kind,
    set: Box<[u32]>,
    matched: Box<[u32]>,
}

/// The patterns of a set that a search has found so far: one flag for each
/// pattern, and the indices of the flagged patterns in the order in which
/// they were found. The list lets a caller read and reset the flags without
/// walking all of them.
pub(crate) struct Marks<'a> {
    pub(crate) seen: &'a mut [bool],
    pub(crate) list: &'a mut Vec<usize>,
}

impl Marks<'_> {
    pub(crate) fn add(&mut self, pattern: usize) {
        if !self.seen[pattern] {
            self.seen[pattern] = true;
            self.list.push(pattern);
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Dfa {
    start: u32,
    reverse: bool,
    classes: [u8; 256],
    reps: Vec<u8>,
    stride: usize,
    eoi: usize,
    quit: Vec<bool>,
    looks: Looks,
    kinds: [Kind; 256],
    start_flag: bool,
    all: bool,
    limit: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Cache {
    trans: Vec<u32>,
    keys: Vec<Key>,
    map: HashMap<Key, u32>,
    starts: [u32; Kind::COUNT],
    seen: SparseSet,
    stack: Vec<u32>,
    found: Vec<u32>,
    matched: Vec<u32>,
    next: SparseSet,
    clears: usize,
    memory: usize,
}

/// The context of each byte with the properties that no assertion of the
/// NFA reads dropped, so that the bytes it does not tell apart share one.
fn kinds(nfa: &Nfa) -> [Kind; 256] {
    let mut keep = 0;
    if nfa.looks.word {
        keep |= Kind::WORD;
    }
    if nfa.looks.line {
        keep |= Kind::LF | Kind::CR | Kind::TERM;
    }
    Kind::table(nfa.term, keep)
}

impl Dfa {
    pub(crate) fn new(
        nfa: &Nfa,
        anchored: bool,
        reverse: bool,
        start_flag: bool,
        limit: usize,
    ) -> Dfa {
        let classes = nfa.classes;
        let mut reps = vec![0u8; nfa.class_count];
        for b in (0..=255u8).rev() {
            reps[usize::from(classes[usize::from(b)])] = b;
        }
        let mut quit = vec![false; nfa.class_count + 1];
        if nfa.looks.unicode_word {
            for b in 0x80..=255u8 {
                quit[usize::from(classes[usize::from(b)])] = true;
            }
        }
        Dfa {
            start: if anchored || reverse {
                nfa.start
            } else {
                nfa.unanchored
            },
            reverse,
            classes,
            reps,
            stride: nfa.class_count + 1,
            eoi: nfa.class_count,
            quit,
            looks: nfa.looks,
            kinds: kinds(nfa),
            start_flag: start_flag && !anchored && !reverse,
            all: false,
            limit,
        }
    }

    /// A DFA over the NFA of a set that keeps every thread past a match, so
    /// that each state it reaches through a match lists the patterns that
    /// matched just before the byte that led to it.
    pub(crate) fn set(nfa: &Nfa, anchored: bool, reverse: bool, limit: usize) -> Dfa {
        Dfa {
            all: true,
            ..Dfa::new(nfa, anchored, reverse, false, limit)
        }
    }

    pub(crate) fn cache(&self, nfa: &Nfa) -> Cache {
        let mut cache = Cache {
            trans: Vec::new(),
            keys: Vec::new(),
            map: HashMap::new(),
            starts: [UNKNOWN; Kind::COUNT],
            seen: SparseSet::new(nfa.states.len()),
            stack: Vec::new(),
            found: Vec::new(),
            matched: Vec::new(),
            next: SparseSet::new(nfa.states.len()),
            clears: 0,
            memory: 0,
        };
        self.reset(&mut cache);
        cache
    }

    fn reset(&self, cache: &mut Cache) {
        cache.trans.clear();
        cache.keys.clear();
        cache.map.clear();
        cache.starts = [UNKNOWN; Kind::COUNT];
        cache.memory = 0;
        cache.trans.resize(self.stride, DEAD);
        cache.trans.resize(self.stride * 2, self.stride as u32);
        for ctx in [Kind::OTHER, Kind::EDGE] {
            cache.keys.push(Key {
                ctx,
                set: Box::new([]),
                matched: Box::new([]),
            });
        }
    }

    fn kind(&self, byte: u8) -> Kind {
        self.kinds[usize::from(byte)]
    }

    fn context(&self, byte: Option<u8>) -> Result<Kind, GaveUp> {
        match byte {
            None => Ok(Kind::EDGE),
            Some(b) if b >= 0x80 && self.looks.unicode_word => Err(GaveUp),
            Some(b) => Ok(self.kind(b)),
        }
    }

    fn intern(&self, nfa: &Nfa, cache: &mut Cache, key: Key) -> Result<u32, GaveUp> {
        if let Some(&id) = cache.map.get(&key) {
            return Ok(id);
        }
        let cost = self.stride * 4 + (key.set.len() + key.matched.len()) * 8 + 64;
        if cache.memory + cost > self.limit && cache.keys.len() > 2 {
            cache.clears += 1;
            if cache.clears > CLEAR_LIMIT {
                return Err(GaveUp);
            }
            self.reset(cache);
        }
        let _ = nfa;
        cache.memory += cost;
        let id = (cache.keys.len() * self.stride) as u32;
        if id >= MASK {
            return Err(GaveUp);
        }
        cache.trans.resize(cache.trans.len() + self.stride, UNKNOWN);
        cache.keys.push(key.clone());
        cache.map.insert(key, id);
        Ok(id)
    }

    #[inline]
    fn start_state(&self, nfa: &Nfa, cache: &mut Cache, ctx: Kind) -> Result<u32, GaveUp> {
        let id = cache.starts[ctx.index()];
        if id != UNKNOWN {
            return Ok(id);
        }
        self.new_start_state(nfa, cache, ctx)
    }

    #[cold]
    #[inline(never)]
    fn new_start_state(&self, nfa: &Nfa, cache: &mut Cache, ctx: Kind) -> Result<u32, GaveUp> {
        let index = ctx.index();
        let id = self.intern(
            nfa,
            cache,
            Key {
                ctx,
                set: Box::new([self.start]),
                matched: Box::new([]),
            },
        )?;
        cache.starts[index] = id;
        Ok(id)
    }

    fn closure(&self, nfa: &Nfa, cache: &mut Cache, state: usize, prev: Kind, next: Kind) -> bool {
        cache.seen.clear();
        cache.found.clear();
        cache.matched.clear();
        let mut matched = false;
        let set = std::mem::take(&mut cache.keys[state].set);
        'outer: for &s in &*set {
            cache.stack.push(s);
            while let Some(id) = cache.stack.pop() {
                if !cache.seen.insert(id) {
                    continue;
                }
                match &nfa.states[id as usize] {
                    State::Range { .. } | State::Sparse(_) => cache.found.push(id),
                    State::Split(alts) => {
                        for &a in alts.iter().rev() {
                            cache.stack.push(a);
                        }
                    }
                    State::Look { look, next: n } => {
                        if look.holds(prev, next) {
                            cache.stack.push(*n);
                        }
                    }
                    State::Save { next: n, .. } => cache.stack.push(*n),
                    State::Match(pattern) => {
                        matched = true;
                        if self.all {
                            cache.matched.push(*pattern);
                        } else if !self.reverse {
                            cache.stack.clear();
                            break 'outer;
                        }
                    }
                    State::Fail => {}
                }
            }
        }
        cache.keys[state].set = set;
        matched
    }

    #[cold]
    #[inline(never)]
    fn transition(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        from: u32,
        class: usize,
    ) -> Result<u32, GaveUp> {
        if self.quit[class] {
            cache.trans[from as usize + class] = self.stride as u32;
            return Ok(self.stride as u32);
        }
        let state = from as usize / self.stride;
        let ctx = cache.keys[state].ctx;
        let byte = (class != self.eoi).then(|| self.reps[class]);
        let here = byte.map_or(Kind::EDGE, |b| self.kind(b));
        let (prev, next) = if self.reverse {
            (here, ctx)
        } else {
            (ctx, here)
        };
        let matched = self.closure(nfa, cache, state, prev, next);
        let flag = if matched { MATCH } else { 0 };
        cache.next.clear();
        if let Some(byte) = byte {
            for &id in &cache.found {
                if let Some(n) = nfa.states[id as usize].step(byte) {
                    cache.next.insert(n);
                }
            }
        }
        if cache.next.is_empty() && !(self.all && matched) {
            cache.trans[from as usize + class] = DEAD | flag;
            return Ok(DEAD | flag);
        }
        let set: Box<[u32]> = cache.next.as_slice().into();
        cache.matched.sort_unstable();
        cache.matched.dedup();
        let matched: Box<[u32]> = cache.matched.as_slice().into();
        let start_like = self.start_flag && set.len() == 1 && set[0] == self.start;
        let clears = cache.clears;
        let target = self.intern(
            nfa,
            cache,
            Key {
                ctx: here,
                set,
                matched,
            },
        )?;
        let value = target | flag | if start_like { START } else { 0 };
        if cache.clears == clears {
            cache.trans[from as usize + class] = value;
        }
        Ok(value)
    }

    #[inline]
    fn advance(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        from: u32,
        class: usize,
    ) -> Result<u32, GaveUp> {
        let t = cache.trans[from as usize + class];
        if t == UNKNOWN {
            self.transition(nfa, cache, from, class)
        } else {
            Ok(t)
        }
    }

    pub(crate) fn find_fwd(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        earliest: bool,
        skip: impl Skip,
    ) -> Result<Option<usize>, GaveUp> {
        self.scan_fwd(nfa, cache, hay, at, earliest, skip)
            .map(|(end, _)| end)
    }

    pub(crate) fn scan_fwd<S: Skip>(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        earliest: bool,
        mut skip: S,
    ) -> Result<(Option<usize>, usize), GaveUp> {
        cache.clears = 0;
        let quit_id = self.stride as u32;
        let mut i = at;
        if S::ACTIVE {
            match skip.next(i)? {
                None => return Ok((None, hay.len())),
                Some(c) => i = c,
            }
        }
        let mut s =
            self.start_state(nfa, cache, self.context(i.checked_sub(1).map(|p| hay[p]))?)?;
        let mut last = None;
        let len = hay.len();
        while i < len {
            let class = usize::from(self.classes[usize::from(hay[i])]);
            let t = cache.trans[s as usize + class];
            if t < MASK && t > quit_id {
                s = t;
                i += 1;
                continue;
            }
            let t = if t == UNKNOWN {
                self.transition(nfa, cache, s, class)?
            } else {
                t
            };
            if t & MATCH != 0 {
                last = Some(i);
                if earliest {
                    return Ok((last, i));
                }
            }
            let n = t & MASK;
            if n == DEAD {
                return Ok((last, i));
            }
            if n == quit_id {
                return Err(GaveUp);
            }
            i += 1;
            if S::ACTIVE && t & START != 0 && last.is_none() {
                match skip.next(i)? {
                    None => return Ok((None, hay.len())),
                    Some(c) if c > i => {
                        i = c;
                        s = self.start_state(nfa, cache, self.context(Some(hay[c - 1]))?)?;
                        continue;
                    }
                    Some(_) => {}
                }
            }
            s = n;
        }
        let t = self.advance(nfa, cache, s, self.eoi)?;
        if t & MATCH != 0 {
            last = Some(len);
        }
        Ok((last, len))
    }

    /// Records in `marks` every pattern of a set DFA that matches somewhere
    /// in `hay` and returns whether any did. Without `marks`, it returns at
    /// the first match, and otherwise it stops once every pattern is
    /// recorded. A reverse set DFA scans from the end of `hay` to its start.
    pub(crate) fn scan_set(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        hay: &[u8],
        marks: Option<&mut Marks<'_>>,
    ) -> Result<bool, GaveUp> {
        if self.reverse {
            self.scan_set_from::<true>(nfa, cache, hay, marks)
        } else {
            self.scan_set_from::<false>(nfa, cache, hay, marks)
        }
    }

    fn scan_set_from<const REV: bool>(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        hay: &[u8],
        mut marks: Option<&mut Marks<'_>>,
    ) -> Result<bool, GaveUp> {
        cache.clears = 0;
        let quit_id = self.stride as u32;
        let mut left = marks.as_deref().map_or(0, |marks| marks.seen.len());
        let mut any = false;
        let len = hay.len();
        let mut s = self.start_state(nfa, cache, Kind::EDGE)?;
        let mut k = 0;
        while k < len {
            let byte = hay[if REV { len - 1 - k } else { k }];
            let class = usize::from(self.classes[usize::from(byte)]);
            let t = cache.trans[s as usize + class];
            if t < MASK && t > quit_id {
                s = t;
                k += 1;
                continue;
            }
            let t = if t == UNKNOWN {
                self.transition(nfa, cache, s, class)?
            } else {
                t
            };
            let n = t & MASK;
            if t & MATCH != 0 {
                let Some(marks) = marks.as_deref_mut() else {
                    return Ok(true);
                };
                any = true;
                left -= self.mark(cache, n, marks);
                if left == 0 {
                    return Ok(true);
                }
            }
            if n == DEAD {
                return Ok(any);
            }
            if n == quit_id {
                return Err(GaveUp);
            }
            s = n;
            k += 1;
        }
        let t = self.advance(nfa, cache, s, self.eoi)?;
        if t & MATCH != 0 {
            if let Some(marks) = marks {
                self.mark(cache, t & MASK, marks);
            }
            return Ok(true);
        }
        Ok(any)
    }

    fn mark(&self, cache: &Cache, state: u32, marks: &mut Marks<'_>) -> usize {
        let before = marks.list.len();
        for &p in &cache.keys[state as usize / self.stride].matched {
            marks.add(p as usize);
        }
        marks.list.len() - before
    }

    pub(crate) fn find_rev(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        end: usize,
    ) -> Result<Option<usize>, GaveUp> {
        cache.clears = 0;
        let quit_id = self.stride as u32;
        let mut s = self.start_state(nfa, cache, self.context(hay.get(end).copied())?)?;
        let mut last = None;
        let mut i = end;
        while i > at {
            i -= 1;
            let class = usize::from(self.classes[usize::from(hay[i])]);
            let t = cache.trans[s as usize + class];
            if t < MASK && t > quit_id {
                s = t;
                continue;
            }
            let t = if t == UNKNOWN {
                self.transition(nfa, cache, s, class)?
            } else {
                t
            };
            if t & MATCH != 0 {
                last = Some(i + 1);
            }
            let n = t & MASK;
            if n == DEAD {
                return Ok(last);
            }
            if n == quit_id {
                return Err(GaveUp);
            }
            s = n;
        }
        let class = if at == 0 {
            self.eoi
        } else {
            usize::from(self.classes[usize::from(hay[at - 1])])
        };
        let t = self.advance(nfa, cache, s, class)?;
        if t & MASK == quit_id {
            return Err(GaveUp);
        }
        if t & MATCH != 0 {
            last = Some(at);
        }
        Ok(last)
    }
}
