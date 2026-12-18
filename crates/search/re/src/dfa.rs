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

    fn past(&self) -> usize {
        0
    }

    fn prefix(&self) -> &[u8] {
        &[]
    }
}

/// The scan that never skips.
pub(crate) struct NoSkip;

impl Skip for NoSkip {
    const ACTIVE: bool = false;

    fn next(&mut self, at: usize) -> Result<Option<usize>, GaveUp> {
        Ok(Some(at))
    }
}

pub(crate) struct Prefixed<'a>(pub(crate) &'a [u8]);

impl Skip for Prefixed<'_> {
    const ACTIVE: bool = false;

    fn next(&mut self, at: usize) -> Result<Option<usize>, GaveUp> {
        Ok(Some(at))
    }

    fn prefix(&self) -> &[u8] {
        self.0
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

pub(crate) struct Past<F>(pub(crate) F, pub(crate) usize);

impl<F: FnMut(usize) -> Result<Option<(usize, usize)>, GaveUp>> Skip for Past<F> {
    const ACTIVE: bool = true;

    fn next(&mut self, at: usize) -> Result<Option<usize>, GaveUp> {
        let found = (self.0)(at)?;
        self.1 = found.map_or(0, |(_, end)| end);
        Ok(found.map(|(start, _)| start))
    }

    fn past(&self) -> usize {
        self.1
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
    after: [u32; Kind::COUNT],
    past: [u32; Kind::COUNT],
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
            after: [UNKNOWN; Kind::COUNT],
            past: [UNKNOWN; Kind::COUNT],
        };
        self.reset(&mut cache);
        cache
    }

    fn reset(&self, cache: &mut Cache) {
        cache.trans.clear();
        cache.keys.clear();
        cache.map.clear();
        cache.starts = [UNKNOWN; Kind::COUNT];
        cache.after = [UNKNOWN; Kind::COUNT];
        cache.past = [UNKNOWN; Kind::COUNT];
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

    #[cold]
    #[inline(never)]
    fn after(
        &self,
        nfa: &Nfa,
        cache: &mut Cache,
        ctx: Kind,
        start: u32,
        prefix: &[u8],
        past: bool,
    ) -> Result<u32, GaveUp> {
        let quit_id = self.stride as u32;
        let clears = cache.clears;
        let mut s = if past && self.looks.unicode_word {
            DEAD
        } else {
            start
        };
        for &b in prefix.iter().take(if s == DEAD { 0 } else { prefix.len() }) {
            let t = self.advance(nfa, cache, s, usize::from(self.classes[usize::from(b)]))?;
            if t & (MATCH | START) != 0 || t & MASK <= quit_id {
                s = DEAD;
                break;
            }
            s = t;
        }
        if cache.clears != clears {
            return Ok(DEAD);
        }
        if past {
            cache.past[ctx.index()] = s;
        } else {
            cache.after[ctx.index()] = s;
        }
        Ok(s)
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

    #[inline(never)]
    fn stay(&self, cache: &Cache, hay: &[u8], s: u32, t: u32, mut j: usize) -> usize {
        while j < hay.len()
            && cache.trans[s as usize + usize::from(self.classes[usize::from(hay[j])])] == t
        {
            j += 1;
        }
        j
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
        let ctx = self.context(i.checked_sub(1).map(|p| hay[p]))?;
        let mut s = self.start_state(nfa, cache, ctx)?;
        let prefix = skip.prefix();
        if !prefix.is_empty() {
            let after = match cache.after[ctx.index()] {
                UNKNOWN => self.after(nfa, cache, ctx, s, prefix, false)?,
                known => known,
            };
            if after != DEAD {
                s = after;
                i += prefix.len();
            }
        }
        if S::ACTIVE && skip.past() > i {
            let end = skip.past();
            let past = match cache.past[ctx.index()] {
                UNKNOWN => self.after(nfa, cache, ctx, s, &hay[i..end], true)?,
                known => known,
            };
            if past != DEAD {
                s = past;
                i = end;
            }
        }
        let mut last = None;
        let len = hay.len();
        'scan: while i < len {
            let trans = &cache.trans[..];
            let mut class = usize::from(self.classes[usize::from(hay[i])]);
            let mut t = trans[s as usize + class];
            while t < MASK && t > quit_id {
                s = t;
                i += 1;
                if i >= len {
                    break 'scan;
                }
                class = usize::from(self.classes[usize::from(hay[i])]);
                t = trans[s as usize + class];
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
            if n == s && (!S::ACTIVE || t & START == 0) {
                let j = self.stay(cache, hay, s, t, i + 1);
                if t & MATCH != 0 {
                    last = Some(j - 1);
                }
                i = j;
                continue;
            }
            i += 1;
            if S::ACTIVE && t & START != 0 && last.is_none() {
                match skip.next(i)? {
                    None => return Ok((None, hay.len())),
                    Some(c) if c > i => {
                        i = c;
                        let ctx = self.context(Some(hay[c - 1]))?;
                        s = self.start_state(nfa, cache, ctx)?;
                        let end = skip.past();
                        if end > i {
                            let past = match cache.past[ctx.index()] {
                                UNKNOWN => self.after(nfa, cache, ctx, s, &hay[i..end], true)?,
                                known => known,
                            };
                            if past != DEAD {
                                s = past;
                                i = end;
                            }
                        }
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
        earliest: bool,
    ) -> Result<Option<usize>, GaveUp> {
        cache.clears = 0;
        let quit_id = self.stride as u32;
        let mut s = self.start_state(nfa, cache, self.context(hay.get(end).copied())?)?;
        let mut last = None;
        let mut i = end;
        'scan: while i > at {
            let trans = &cache.trans[..];
            i -= 1;
            let mut class = usize::from(self.classes[usize::from(hay[i])]);
            let mut t = trans[s as usize + class];
            while t < MASK && t > quit_id {
                s = t;
                if i == at {
                    break 'scan;
                }
                i -= 1;
                class = usize::from(self.classes[usize::from(hay[i])]);
                t = trans[s as usize + class];
            }
            let t = if t == UNKNOWN {
                self.transition(nfa, cache, s, class)?
            } else {
                t
            };
            let n = t & MASK;
            if earliest && t & MATCH != 0 {
                return Ok(Some(i + 1));
            }
            if n == s {
                while i > at
                    && cache.trans[s as usize + usize::from(self.classes[usize::from(hay[i - 1])])]
                        == t
                {
                    i -= 1;
                }
            }
            if t & MATCH != 0 {
                last = Some(i + 1);
            }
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
