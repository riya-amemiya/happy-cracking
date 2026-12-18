//! A regex engine for byte haystacks that accepts the syntax of the `regex`
//! crate and returns the same leftmost-first matches.
//!
//! A pattern is parsed into a small HIR, compiled into a forward and a
//! reverse Thompson NFA over bytes, and searched with lazy DFAs. A pattern
//! that is a plain literal is searched with `memmem` alone. When every match
//! starts with one of a few literals, a prefilter finds the next place where
//! one of them starts and an anchored forward DFA runs from there, so the
//! start of the match is known without a reverse scan. A literal that starts
//! with another one is left out of that search, because the shorter one
//! occurs wherever it does, unless the pattern can also be searched from a
//! literal after its prefix, where all of its literals take part in the
//! choice between the two searches. Up to four literals of
//! three bytes or more are each searched with `memmem`. For the first
//! candidate of a search call or of a match iterator, the scans read chunks
//! that grow from 256 bytes to 32 KiB, and the scan of a literal ends at the
//! first place where another literal was found, so a search whose first
//! candidate matches reads no further than that match. For the candidates
//! after it, the search goes through one window of 32 KiB after another and
//! looks for every literal in a window before the next window, so the later
//! scans read bytes that the first one left in the cache, and it keeps the
//! next place of each literal until it moves past it, so it scans each
//! literal about once. A rest of the haystack of at most 64 bytes, such as
//! one line, is searched by two byte offsets of these literals instead, as
//! described next, because one pass over the line costs less than a
//! `memmem` call for each literal. More literals, or shorter ones, are
//! searched by two
//! of their byte offsets: the byte pairs that the literals hold there, up
//! to twelve of them, are compared with a block of up to 128 haystack
//! positions in one loop whose length is known only at run time, a form
//! that the compiler vectorizes for `x86_64` and `aarch64` with and without
//! `lto = "fat"`, the two cases of a letter count as one byte, only the
//! positions where both offsets of one literal match are checked against
//! the literals, and a search keeps the candidates of its last block, so it
//! compares each block once. A block pays for a search that reads 256 bytes
//! or more before it finds a literal, so a rest of the haystack of 65 to
//! 255 bytes is searched one position at a time, and so are the calls of a
//! caller that searches line by line, once those that start within the
//! first 2 KiB of a 32 KiB stretch are 256 bytes apart or less. A rest of at
//! most 64 bytes is compared in one pass over a copy that zeros follow, in
//! whole lanes of 16 positions, so none of its positions is left to a loop
//! that compares them one at a time. Literals that all hold
//! one of up to three uncommon bytes at one offset are searched with
//! `memchr` for those bytes instead, and each place that it finds is checked
//! against the literals. How often that check fails depends on the haystack,
//! so unless the bytes are among the rarest, the search counts the failures
//! within the first 2 KiB that it reads of each 32 KiB stretch, and once
//! they reach a quota that grows with the literals of a `memmem` search or
//! with the byte pairs of the two offsets, it searches the rest of the
//! stretch with `memmem` or by two byte offsets. A haystack of less than
//! 2 KiB is searched with `memchr` alone. An alternation of more
//! literals than a prefilter keeps is searched by their first two to four
//! bytes. A pattern that is only a set of literals, none of which starts
//! another, returns the literal that the prefilter found. A literal that
//! every match holds after its prefix
//! gives the leftmost place where a match can start, and the anchored
//! forward DFA runs from there; this literal takes the place of a prefilter
//! on the start of the match when its two rarest bytes are much rarer than
//! those of the prefilter, because each of its candidates costs a reverse
//! scan. Otherwise the unanchored forward DFA finds where the match ends and
//! the reverse DFA, run back from there, finds where it starts, and the same
//! literal lets the forward DFA jump to the next place where a match can
//! start. A `PikeVM`
//! resolves capture groups and takes over when a DFA gives up, which happens
//! when its cache fills too often or when a Unicode word boundary meets a
//! non-ASCII byte.
//!
//! The DFAs and the prefilter work on a search cache, of which a thread
//! keeps one for each of the regexes that it used last. A search call that
//! no later call continues looks for the first literal that a match needs,
//! the one of the prefilter or the one inside the match, before it touches
//! that cache, so a haystack without the literal costs one literal search
//! and nothing else, and a pattern that is only a set of literals is found
//! without a cache. Only a prefilter that learns from a long haystack as it
//! goes takes the cache first. When the call does need the cache, it
//! borrows the cache where the thread keeps it. A match iterator takes the
//! cache out from its first search that needs one until it is dropped,
//! because a search inside its loop would otherwise overwrite what the
//! prefilter remembers of the haystack.
//!
//! `\p{...}` takes the properties and the names that the `regex` crate takes,
//! with the data of Unicode 17.0.0. General categories, scripts, script
//! extensions, and most binary properties come from the tables of hc-ucd,
//! and `tables.rs` holds `Age`, `Grapheme_Cluster_Break`, `Sentence_Break`,
//! `Word_Break`, and the binary properties that hc-ucd lacks.

mod columns;
mod dfa;
mod hir;
mod nfa;
mod parse;
mod pike;
mod prefilter;
mod set;
mod sparse;
mod split;
mod tables;
#[cfg(test)]
mod tests;
mod unicode;
mod utf8;

use std::cell::RefCell;
use std::fmt;
use std::ops::{Deref, DerefMut, Range};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread::LocalKey;

use hc_memchr::memmem::Finder;

use dfa::{Jump, NoSkip, Past, Prefixed};
use hir::{Hir, Look};
use parse::{Flags, Options};
use prefilter::Prefilter;

pub use set::{RegexSet, RegexSetBuilder, SetMatches, SetMatchesIter};

/// An error from building a [`Regex`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The pattern is not valid syntax. The message points at the offending
    /// part of the pattern.
    Syntax(String),
    /// The compiled program is larger than the configured size limit.
    CompiledTooBig(usize),
}

impl std::error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Syntax(msg) => write!(f, "{msg}"),
            Error::CompiledTooBig(limit) => {
                write!(f, "Compiled regex exceeds size limit of {limit} bytes.")
            }
        }
    }
}

/// Configures and builds a [`Regex`], with the same options as
/// `regex::bytes::RegexBuilder`.
#[derive(Clone, Debug)]
pub struct RegexBuilder {
    pattern: String,
    options: Options,
    size_limit: usize,
    dfa_size_limit: usize,
}

impl RegexBuilder {
    /// Starts a builder for `pattern` with Unicode mode on and every other
    /// flag off.
    #[must_use]
    pub fn new(pattern: &str) -> RegexBuilder {
        RegexBuilder {
            pattern: pattern.to_string(),
            options: Options {
                flags: Flags(Flags::UNICODE),
                octal: false,
                nest_limit: 250,
                line_terminator: b'\n',
            },
            size_limit: 10 * (1 << 20),
            dfa_size_limit: 2 * (1 << 20),
        }
    }

    /// Compiles the pattern.
    pub fn build(&self) -> Result<Regex, Error> {
        Regex::compile(
            &self.pattern,
            self.options,
            self.size_limit,
            self.dfa_size_limit,
        )
    }

    /// Sets the initial value of the `i` flag.
    pub fn case_insensitive(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::CASE_INSENSITIVE, yes);
        self
    }

    /// Sets the initial value of the `m` flag.
    pub fn multi_line(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::MULTI_LINE, yes);
        self
    }

    /// Sets the initial value of the `s` flag.
    pub fn dot_matches_new_line(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::DOT_MATCHES_NEW_LINE, yes);
        self
    }

    /// Sets the byte that ends a line for `(?m:^)`, `(?m:$)`, and `.`, which
    /// is `\n` unless set. Where the `R` flag is on, `\r` and `\n` end lines
    /// instead.
    pub fn line_terminator(&mut self, byte: u8) -> &mut RegexBuilder {
        self.options.line_terminator = byte;
        self
    }

    /// Sets the initial value of the `R` flag.
    pub fn crlf(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::CRLF, yes);
        self
    }

    /// Sets the initial value of the `U` flag.
    pub fn swap_greed(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::SWAP_GREED, yes);
        self
    }

    /// Sets the initial value of the `x` flag.
    pub fn ignore_whitespace(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::IGNORE_WHITESPACE, yes);
        self
    }

    /// Sets the initial value of the `u` flag.
    pub fn unicode(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.flags.set(Flags::UNICODE, yes);
        self
    }

    /// Lets `\1` to `\777` stand for octal escapes.
    pub fn octal(&mut self, yes: bool) -> &mut RegexBuilder {
        self.options.octal = yes;
        self
    }

    /// Sets how deeply groups and classes may nest.
    pub fn nest_limit(&mut self, limit: u32) -> &mut RegexBuilder {
        self.options.nest_limit = limit;
        self
    }

    /// Sets the largest compiled program, in bytes.
    pub fn size_limit(&mut self, bytes: usize) -> &mut RegexBuilder {
        self.size_limit = bytes;
        self
    }

    /// Sets how many bytes each lazy DFA cache may grow to before it is
    /// cleared.
    pub fn dfa_size_limit(&mut self, bytes: usize) -> &mut RegexBuilder {
        self.dfa_size_limit = bytes;
        self
    }
}

/// One match in a haystack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match<'h> {
    hay: &'h [u8],
    start: usize,
    end: usize,
}

impl<'h> Match<'h> {
    /// The offset where the match starts.
    #[must_use]
    pub fn start(&self) -> usize {
        self.start
    }

    /// The offset just past the match.
    #[must_use]
    pub fn end(&self) -> usize {
        self.end
    }

    /// The span of the match.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// The length of the match in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    /// Whether the match is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// The matched bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &'h [u8] {
        &self.hay[self.start..self.end]
    }
}

/// The spans of the capture groups of one match, filled by
/// [`Regex::captures_read_at`].
#[derive(Clone, Debug)]
pub struct CaptureLocations(Vec<Option<usize>>);

impl CaptureLocations {
    /// The span of group `i`, if it took part in the match.
    #[must_use]
    pub fn get(&self, i: usize) -> Option<(usize, usize)> {
        match (self.0.get(i * 2)?, self.0.get(i * 2 + 1)?) {
            (Some(s), Some(e)) => Some((*s, *e)),
            _ => None,
        }
    }

    /// The number of groups, the whole match included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len() / 2
    }

    /// Whether there are no groups, which never holds.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

struct Parts {
    split: Option<dfa::Cache>,
    fwd: dfa::Cache,
    afwd: dfa::Cache,
    rev: dfa::Cache,
    pike: pike::Cache,
    slots: Vec<Option<usize>>,
    memo: prefilter::Memo,
}

/// The search state of one thread, boxed so that the pool and the
/// thread-local slot move a pointer instead of the caches themselves.
struct Cache(Box<Parts>);

impl Deref for Cache {
    type Target = Parts;

    fn deref(&self) -> &Parts {
        &self.0
    }
}

impl DerefMut for Cache {
    fn deref_mut(&mut self) -> &mut Parts {
        &mut self.0
    }
}

const BUDGET: usize = 1024;

struct Inner {
    pattern: String,
    names: Vec<Option<String>>,
    nfa: nfa::Nfa,
    rnfa: nfa::Nfa,
    fwd: dfa::Dfa,
    afwd: dfa::Dfa,
    rev: dfa::Dfa,
    anchored: bool,
    exact: bool,
    prefilter: Option<Prefilter>,
    split: Option<split::Split>,
    literal: Option<Finder>,
    pool: Mutex<Vec<Cache>>,
}

/// A compiled regex that searches byte slices.
///
/// Clones share the compiled program and the pool of search caches, so a
/// clone is cheap and every clone may search from its own thread. Each
/// thread keeps the caches of up to eight regexes it searched with until
/// those regexes are dropped, so a thread that searches with a few regexes
/// in turn takes no lock.
#[derive(Clone)]
pub struct Regex {
    inner: Arc<Inner>,
}

impl fmt::Debug for Regex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Regex").field(&self.inner.pattern).finish()
    }
}

impl fmt::Display for Regex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.inner.pattern)
    }
}

const SLOTS: usize = 8;

/// The caches that one thread keeps, each with the regex or set that owns
/// it.
///
/// `keys` holds the address of each owner, and zero for a slot that was never
/// taken, so a search finds its slot without reading the slots of the other
/// owners. The weak reference of a slot keeps the address of its owner from
/// going to another regex or set while the slot holds it.
struct Slots<T, C> {
    keys: [usize; SLOTS],
    held: [Option<(Weak<T>, Option<C>)>; SLOTS],
}

impl<T, C> Slots<T, C> {
    const EMPTY: Slots<T, C> = Slots {
        keys: [0; SLOTS],
        held: [const { None }; SLOTS],
    };
}

thread_local! {
    static LOCAL: RefCell<Slots<Inner, Cache>> = const { RefCell::new(Slots::EMPTY) };
}

fn take_local<T, C>(local: &'static LocalKey<RefCell<Slots<T, C>>>, inner: &Arc<T>) -> Option<C> {
    local
        .try_with(|slots| {
            let mut slots = slots.try_borrow_mut().ok()?;
            let at = slots
                .keys
                .iter()
                .position(|&key| key == Arc::as_ptr(inner).addr())?;
            slots.held[at].as_mut()?.1.take()
        })
        .ok()
        .flatten()
}

fn put_local<T, C>(
    local: &'static LocalKey<RefCell<Slots<T, C>>>,
    inner: &Arc<T>,
    cache: C,
) -> Option<C> {
    let mut cache = Some(cache);
    let _ = local.try_with(|slots| {
        let Ok(mut slots) = slots.try_borrow_mut() else {
            return;
        };
        let key = Arc::as_ptr(inner).addr();
        if let Some(at) = slots.keys.iter().position(|&taken| taken == key) {
            if let Some((_, held)) = &mut slots.held[at]
                && held.is_none()
            {
                *held = cache.take();
            }
        } else if let Some(at) = slots.held.iter().position(|slot| {
            slot.as_ref()
                .is_none_or(|(owner, _)| owner.strong_count() == 0)
        }) {
            slots.keys[at] = key;
            slots.held[at] = Some((Arc::downgrade(inner), cache.take()));
        }
    });
    cache
}

struct Guard<'r> {
    inner: &'r Arc<Inner>,
    cache: Option<Cache>,
}

impl Guard<'_> {
    /// The cache that this guard keeps until it is dropped. The first call
    /// takes it from the slot of this thread or from the pool, or builds it.
    fn get(&mut self) -> &mut Cache {
        self.cache.get_or_insert_with(|| {
            let mut cache = take_local(&LOCAL, self.inner)
                .or_else(|| {
                    self.inner
                        .pool
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .pop()
                })
                .unwrap_or_else(|| self.inner.new_cache());
            cache.memo.reset();
            cache
        })
    }

    /// Runs `search` with the cache of this thread, for a search call that
    /// no later call continues. It borrows the cache where the slot of the
    /// thread holds it, which costs less than taking it out and putting it
    /// back. A match iterator calls [`Guard::get`] instead and keeps the
    /// cache, because a search that runs between two of its calls would
    /// reset what the prefilter remembers of the haystack.
    #[inline]
    fn with<R>(&mut self, mut search: impl FnMut(&mut Cache) -> R) -> R {
        if self.cache.is_none()
            && let Ok(Some(found)) = LOCAL.try_with(|slots| {
                let mut slots = slots.try_borrow_mut().ok()?;
                let at = slots
                    .keys
                    .iter()
                    .position(|&key| key == Arc::as_ptr(self.inner).addr())?;
                let cache = slots.held[at].as_mut()?.1.as_mut()?;
                cache.memo.reset();
                Some(search(cache))
            })
        {
            return found;
        }
        search(self.get())
    }

    #[inline(never)]
    fn put(&self, cache: Cache) {
        if let Some(cache) = put_local(&LOCAL, self.inner, cache) {
            self.inner
                .pool
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(cache);
        }
    }
}

impl Drop for Guard<'_> {
    #[inline]
    fn drop(&mut self) {
        if let Some(cache) = self.cache.take() {
            self.put(cache);
        }
    }
}

fn anchored_start(hir: &Hir) -> bool {
    match hir {
        Hir::Look(Look::Start) => true,
        Hir::Capture { sub, .. } => anchored_start(sub),
        Hir::Concat(items) => items.first().is_some_and(anchored_start),
        Hir::Alt(items) => items.iter().all(anchored_start),
        Hir::Repeat { min, sub, .. } => *min > 0 && anchored_start(sub),
        _ => false,
    }
}

impl Inner {
    fn new_cache(&self) -> Cache {
        Cache(Box::new(Parts {
            split: self.split.as_ref().map(split::Split::cache),
            fwd: self.fwd.cache(&self.nfa),
            afwd: self.afwd.cache(&self.nfa),
            rev: self.rev.cache(&self.rnfa),
            pike: pike::Cache::new(&self.nfa),
            slots: vec![None; self.nfa.slots],
            memo: self
                .prefilter
                .as_ref()
                .map_or_else(prefilter::Memo::default, Prefilter::memo),
        }))
    }

    fn pike(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        earliest: bool,
    ) -> Option<(usize, usize)> {
        let Parts { pike, slots, .. } = &mut **cache;
        slots.fill(None);
        let input = pike::Search {
            hay,
            at,
            end: hay.len(),
            anchored: self.anchored,
            earliest,
        };
        if !pike::search(&self.nfa, pike, &input, slots) {
            return None;
        }
        match (slots[0], slots[1]) {
            (Some(s), Some(e)) => Some((s, e)),
            _ => None,
        }
    }

    /// The leftmost match at or after `at`, for a search call that no later
    /// call continues. It looks for the first literal that a match needs,
    /// the one of the prefilter or the one inside the match, before it
    /// borrows a cache, so a haystack without that literal costs one literal
    /// search and nothing else.
    fn find(&self, guard: &mut Guard<'_>, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        if at > hay.len() {
            return None;
        }
        if let Some(lit) = &self.literal {
            return lit
                .find(&hay[at..])
                .map(|i| (at + i, at + i + lit.needle().len()));
        }
        if self.anchored && at > 0 {
            return None;
        }
        let first = match (&self.prefilter, &self.split) {
            (Some(pf), _) if pf.direct(hay, at, false) => {
                let (start, len) = pf.first(hay, at)?;
                if self.exact {
                    return Some((start, start + len));
                }
                Some(start)
            }
            (None, Some(inner)) => Some(inner.literal(hay, at)?),
            _ => None,
        };
        guard.with(|cache| self.find_with(cache, hay, at, first))
    }

    /// [`Inner::find`] for a match iterator, whose guard keeps the cache
    /// from the first search that needs one. It stays small, so that it is
    /// inlined into the loop of the iterator.
    #[inline]
    fn find_next(&self, guard: &mut Guard<'_>, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        if at > hay.len() {
            return None;
        }
        if let Some(lit) = &self.literal {
            return lit
                .find(&hay[at..])
                .map(|i| (at + i, at + i + lit.needle().len()));
        }
        if self.anchored && at > 0 {
            return None;
        }
        match &mut guard.cache {
            Some(cache) => self.find_with(cache, hay, at, None),
            None => self.find_first(guard, hay, at),
        }
    }

    /// [`Inner::find_next`] for a guard that holds no cache yet. Like
    /// [`Inner::find`], it looks for the first literal before it takes the
    /// cache.
    #[inline(never)]
    fn find_first(&self, guard: &mut Guard<'_>, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        let first = match (&self.prefilter, &self.split) {
            (Some(pf), _) if pf.direct(hay, at, true) => {
                let (start, len) = pf.first(hay, at)?;
                if self.exact {
                    return Some((start, start + len));
                }
                Some(start)
            }
            (None, Some(inner)) => Some(inner.literal(hay, at)?),
            _ => None,
        };
        self.find_with(guard.get(), hay, at, first)
    }

    /// [`Inner::find`] with a cache, for a pattern that is no plain literal
    /// and an `at` at which a match can start. `first` is what the caller
    /// found without the cache. It is a call, because a search with the
    /// cache that a guard keeps, one with the cache that it takes, and one
    /// with the cache that it borrows all end here.
    #[inline(never)]
    fn find_with(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        first: Option<usize>,
    ) -> Option<(usize, usize)> {
        match (&self.prefilter, &self.split) {
            (Some(pf), _) => self.find_prefixed(cache, pf, hay, at, first),
            (None, Some(inner)) => self.find_split(cache, inner, hay, at, first),
            (None, None) => self.find_within(cache, hay, at),
        }
    }

    /// [`Inner::find`] from the inner literal of `inner`. `found` is the
    /// first place of that literal at or after `at` when the caller found it
    /// without the cache.
    fn find_split(
        &self,
        cache: &mut Cache,
        inner: &split::Split,
        hay: &[u8],
        at: usize,
        found: Option<usize>,
    ) -> Option<(usize, usize)> {
        let Parts {
            split: Some(scache),
            afwd,
            memo,
            ..
        } = &mut **cache
        else {
            return self.find_unanchored(cache, hay, at);
        };
        let found = found.or_else(|| inner.first(hay, at, &mut memo.ahead));
        let start = match inner.after(scache, hay, at, found, &mut None, &mut memo.ahead) {
            Ok(Some(start)) => start,
            Ok(None) => return None,
            Err(dfa::GaveUp) => return self.find_unanchored(cache, hay, at),
        };
        match self
            .afwd
            .scan_fwd(&self.nfa, afwd, hay, start, false, NoSkip)
        {
            Ok((Some(end), _)) => Some((start, end)),
            Ok((None, _)) => self.find_unanchored(cache, hay, start + 1),
            Err(dfa::GaveUp) => self.pike(cache, hay, start, false),
        }
    }

    /// [`Inner::find`] from the literals of `pf`. `first` is the start of
    /// the first of them at or after `at` when the caller found it without
    /// the cache.
    fn find_prefixed(
        &self,
        cache: &mut Cache,
        pf: &Prefilter,
        hay: &[u8],
        at: usize,
        first: Option<usize>,
    ) -> Option<(usize, usize)> {
        if self.exact {
            let start = pf.find(hay, at, &mut cache.memo)?;
            return Some((start, start + pf.len(hay, start, &cache.memo)));
        }
        let prefix: &[u8] = match pf {
            Prefilter::Substring(f) => f.needle(),
            _ => &[],
        };
        let mut budget = (hay.len() - at).saturating_mul(2).saturating_add(BUDGET);
        let mut start = if let Some(start) = first {
            cache.memo.passed();
            start
        } else {
            pf.find(hay, at, &mut cache.memo)?
        };
        loop {
            match self.afwd.scan_fwd(
                &self.nfa,
                &mut cache.afwd,
                hay,
                start,
                false,
                Prefixed(prefix),
            ) {
                Ok((Some(end), _)) => return Some((start, end)),
                Ok((None, reach)) => {
                    let spent = reach - start + 1;
                    if spent > budget {
                        return self.find_unanchored(cache, hay, start + 1);
                    }
                    budget -= spent;
                    start = pf.find(hay, start + 1, &mut cache.memo)?;
                }
                Err(dfa::GaveUp) => return self.pike(cache, hay, start, false),
            }
        }
    }

    /// The end of the leftmost match at or after `at`, from the forward
    /// DFA.
    #[inline]
    fn forward(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        earliest: bool,
    ) -> Result<Option<usize>, dfa::GaveUp> {
        if self.prefilter.is_none() && self.split.is_none() {
            return self
                .fwd
                .find_fwd(&self.nfa, &mut cache.fwd, hay, at, earliest, NoSkip);
        }
        self.forward_jumping(cache, hay, at, earliest)
    }

    /// [`Inner::forward`] for a pattern with a prefilter or an inner
    /// literal, as a call, so that the search of a pattern without them
    /// stays small where it is inlined.
    #[inline(never)]
    fn forward_jumping(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        earliest: bool,
    ) -> Result<Option<usize>, dfa::GaveUp> {
        let Parts {
            fwd, split, memo, ..
        } = &mut **cache;
        match (&self.prefilter, &self.split, split) {
            (Some(pf), _, _) => self.fwd.find_fwd(
                &self.nfa,
                fwd,
                hay,
                at,
                earliest,
                Jump(|i| Ok(pf.find(hay, i, memo))),
            ),
            (None, Some(inner), Some(cache)) => {
                let mut last = None;
                self.fwd.find_fwd(
                    &self.nfa,
                    fwd,
                    hay,
                    at,
                    earliest,
                    Past(
                        |i| inner.next(cache, hay, i, &mut last, &mut memo.ahead, true),
                        0,
                    ),
                )
            }
            _ => self.fwd.find_fwd(&self.nfa, fwd, hay, at, earliest, NoSkip),
        }
    }

    /// The end of the shortest match at or after `at`, from the forward
    /// DFA. `first` is what the caller found without the cache at or after
    /// `at`: the start of the first literal of the prefilter, or the first
    /// place of the inner literal. The first jump of the DFA, which asks for
    /// the first candidate from `at` on, takes it in place of a search.
    fn shortest_with(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        mut first: Option<usize>,
    ) -> Result<Option<usize>, dfa::GaveUp> {
        if first.is_none() {
            return self.forward(cache, hay, at, true);
        }
        let Parts {
            fwd, split, memo, ..
        } = &mut **cache;
        match (&self.prefilter, &self.split, split) {
            (Some(pf), _, _) => {
                memo.passed();
                self.fwd.find_fwd(
                    &self.nfa,
                    fwd,
                    hay,
                    at,
                    true,
                    Jump(|i| {
                        Ok(match first.take() {
                            Some(start) => Some(start),
                            None => pf.find(hay, i, memo),
                        })
                    }),
                )
            }
            (None, Some(inner), Some(cache)) => {
                let mut last = None;
                if inner
                    .after(cache, hay, at, first, &mut last, &mut memo.ahead)?
                    .is_none()
                {
                    return Ok(None);
                }
                self.fwd.find_fwd(
                    &self.nfa,
                    fwd,
                    hay,
                    at,
                    true,
                    Past(
                        |i| inner.next(cache, hay, i, &mut last, &mut memo.ahead, true),
                        0,
                    ),
                )
            }
            _ => self.fwd.find_fwd(&self.nfa, fwd, hay, at, true, NoSkip),
        }
    }

    fn find_unanchored(&self, cache: &mut Cache, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        if at > hay.len() {
            return None;
        }
        self.find_within(cache, hay, at)
    }

    /// [`Inner::find_unanchored`] for an `at` inside `hay`.
    #[inline]
    fn find_within(&self, cache: &mut Cache, hay: &[u8], at: usize) -> Option<(usize, usize)> {
        match self.forward(cache, hay, at, false) {
            Ok(None) => None,
            Ok(Some(end)) => self.find_start(cache, hay, at, end),
            Err(dfa::GaveUp) => self.pike(cache, hay, at, false),
        }
    }

    /// The leftmost match at or after `at` that ends at `end`, as a call,
    /// so that a search without a match stays small where it is inlined.
    #[inline(never)]
    fn find_start(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        end: usize,
    ) -> Option<(usize, usize)> {
        match self
            .rev
            .find_rev(&self.rnfa, &mut cache.rev, hay, at, end, false)
        {
            Ok(Some(start)) => Some((start, end)),
            _ => self.pike(cache, hay, at, false),
        }
    }

    fn find_end(&self, guard: &mut Guard<'_>, hay: &[u8], at: usize) -> Option<usize> {
        if self.literal.is_some() || self.prefilter.is_some() {
            return self.find_next(guard, hay, at).map(|(_, end)| end);
        }
        if at > hay.len() || (self.anchored && at > 0) {
            return None;
        }
        let cache = guard.get();
        match self.forward(cache, hay, at, false) {
            Ok(end) => end,
            Err(dfa::GaveUp) => self.pike(cache, hay, at, false).map(|m| m.1),
        }
    }

    /// Whether a match starts at or after `at`. A pattern that is only a
    /// set of literals matches where its prefilter finds one.
    fn is_match(&self, guard: &mut Guard<'_>, hay: &[u8], at: usize) -> bool {
        let Some(rest) = hay.get(at..) else {
            return false;
        };
        match (&self.literal, &self.prefilter) {
            (Some(lit), _) => lit.find(rest).is_some(),
            (None, Some(pf)) if self.exact && pf.direct(hay, at, false) => {
                pf.first(hay, at).is_some()
            }
            _ => self.shortest(guard, hay, at).is_some(),
        }
    }

    fn shortest(&self, guard: &mut Guard<'_>, hay: &[u8], at: usize) -> Option<usize> {
        if at > hay.len() {
            return None;
        }
        if let Some(lit) = &self.literal {
            return lit.find(&hay[at..]).map(|i| at + i + lit.needle().len());
        }
        if self.anchored && at > 0 {
            return None;
        }
        let first = match (&self.prefilter, &self.split) {
            (Some(pf), _) if pf.direct(hay, at, false) => Some(pf.first(hay, at)?.0),
            (None, Some(inner)) => Some(inner.literal(hay, at)?),
            _ => None,
        };
        guard.with(|cache| match self.shortest_with(cache, hay, at, first) {
            Ok(end) => end,
            Err(dfa::GaveUp) => self.pike(cache, hay, at, true).map(|m| m.1),
        })
    }

    fn captures(
        &self,
        guard: &mut Guard<'_>,
        hay: &[u8],
        at: usize,
        out: &mut [Option<usize>],
    ) -> Option<(usize, usize)> {
        out.fill(None);
        let (start, end) = self.find(guard, hay, at)?;
        let input = pike::Search {
            hay,
            at: start,
            end,
            anchored: true,
            earliest: false,
        };
        if !guard.with(|cache| pike::search(&self.nfa, &mut cache.pike, &input, out))
            || out.get(1) != Some(&Some(end))
        {
            out.fill(None);
            out[0] = Some(start);
            out[1] = Some(end);
        }
        Some((start, end))
    }
}

impl Regex {
    /// Compiles `pattern` with the default options.
    pub fn new(pattern: &str) -> Result<Regex, Error> {
        RegexBuilder::new(pattern).build()
    }

    fn compile(
        pattern: &str,
        options: Options,
        size_limit: usize,
        dfa_limit: usize,
    ) -> Result<Regex, Error> {
        let parsed = parse::parse(pattern, options).map_err(Error::Syntax)?;
        let groups = parsed.names.len();
        let too_big = |_| Error::CompiledTooBig(size_limit);
        let term = options.line_terminator;
        let nfa = nfa::compile(&parsed.hir, groups, false, term, size_limit).map_err(too_big)?;
        let rnfa = nfa::compile(&parsed.hir, groups, true, term, size_limit).map_err(too_big)?;
        let anchored = anchored_start(&parsed.hir);
        let literal = prefilter::literal(&parsed.hir).map(|lit| Finder::new(&lit));
        let exact = !anchored && prefilter::exact(&parsed.hir);
        let split = if anchored || exact {
            None
        } else {
            split::Split::build(
                &parsed.hir,
                groups,
                options.line_terminator,
                size_limit,
                dfa_limit,
            )
        };
        let prefilter = if anchored {
            None
        } else {
            prefilter::build(&parsed.hir, split.is_none())
        };
        let prefilter = match (prefilter, &split) {
            (Some(pf), Some(inner)) if pf.score().is_some_and(|s| inner.score() < s) => None,
            (pf, _) => pf,
        };
        let split = if prefilter.is_some() { None } else { split };
        let skips = prefilter.is_some() || split.is_some();
        let fwd = dfa::Dfa::new(&nfa, anchored, false, skips, dfa_limit);
        let afwd = dfa::Dfa::new(&nfa, true, false, false, dfa_limit);
        let rev = dfa::Dfa::new(&rnfa, true, true, false, dfa_limit);
        Ok(Regex {
            inner: Arc::new(Inner {
                pattern: pattern.to_string(),
                names: parsed.names,
                nfa,
                rnfa,
                fwd,
                afwd,
                rev,
                anchored,
                exact,
                prefilter,
                split,
                literal,
                pool: Mutex::new(Vec::new()),
            }),
        })
    }

    fn guard(&self) -> Guard<'_> {
        Guard {
            inner: &self.inner,
            cache: None,
        }
    }

    /// The pattern this regex was built from.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.inner.pattern
    }

    /// Whether the regex matches anywhere in `hay`.
    #[must_use]
    pub fn is_match(&self, hay: &[u8]) -> bool {
        self.is_match_at(hay, 0)
    }

    /// Whether the regex matches in `hay` at or after `at`.
    #[must_use]
    pub fn is_match_at(&self, hay: &[u8], at: usize) -> bool {
        self.inner.is_match(&mut self.guard(), hay, at)
    }

    /// The end of the first match that the search sees, which can come
    /// before the end of the leftmost-first match.
    #[must_use]
    pub fn shortest_match(&self, hay: &[u8]) -> Option<usize> {
        self.shortest_match_at(hay, 0)
    }

    /// Like [`Regex::shortest_match`], with the search starting at `at` and
    /// the bytes before it used only as context for assertions.
    #[must_use]
    pub fn shortest_match_at(&self, hay: &[u8], at: usize) -> Option<usize> {
        self.inner.shortest(&mut self.guard(), hay, at)
    }

    /// The leftmost-first match in `hay`.
    #[must_use]
    pub fn find<'h>(&self, hay: &'h [u8]) -> Option<Match<'h>> {
        self.find_at(hay, 0)
    }

    /// The leftmost-first match that starts at or after `at`, with the bytes
    /// before `at` used only as context for assertions.
    #[must_use]
    pub fn find_at<'h>(&self, hay: &'h [u8], at: usize) -> Option<Match<'h>> {
        self.inner
            .find(&mut self.guard(), hay, at)
            .map(|(start, end)| Match { hay, start, end })
    }

    /// Every non-overlapping match in `hay`, from left to right. An empty
    /// match that ends where the previous match ended is skipped.
    #[must_use]
    pub fn find_iter<'r, 'h>(&'r self, hay: &'h [u8]) -> Matches<'r, 'h> {
        Matches {
            guard: self.guard(),
            hay,
            at: 0,
            last: None,
        }
    }

    /// The number of groups, the whole match included.
    #[must_use]
    pub fn captures_len(&self) -> usize {
        self.inner.names.len()
    }

    /// The names of the groups in order, `None` for unnamed groups and for
    /// the whole match.
    pub fn capture_names(&self) -> impl Iterator<Item = Option<&str>> + '_ {
        self.inner.names.iter().map(Option::as_deref)
    }

    /// Empty locations sized for this regex.
    #[must_use]
    pub fn capture_locations(&self) -> CaptureLocations {
        CaptureLocations(vec![None; self.inner.nfa.slots])
    }

    /// Fills `locs` with the groups of the leftmost-first match at or after
    /// `at` and returns the whole match.
    pub fn captures_read_at<'h>(
        &self,
        locs: &mut CaptureLocations,
        hay: &'h [u8],
        at: usize,
    ) -> Option<Match<'h>> {
        self.inner
            .captures(&mut self.guard(), hay, at, &mut locs.0)
            .map(|(start, end)| Match { hay, start, end })
    }

    /// Like [`Regex::captures_read_at`] from the start of `hay`.
    pub fn captures_read<'h>(
        &self,
        locs: &mut CaptureLocations,
        hay: &'h [u8],
    ) -> Option<Match<'h>> {
        self.captures_read_at(locs, hay, 0)
    }
}

/// The iterator of [`Regex::find_iter`].
pub struct Matches<'r, 'h> {
    guard: Guard<'r>,
    hay: &'h [u8],
    at: usize,
    last: Option<usize>,
}

impl<'h> Iterator for Matches<'_, 'h> {
    type Item = Match<'h>;

    fn next(&mut self) -> Option<Match<'h>> {
        let inner = self.guard.inner;
        loop {
            let (start, end) = inner.find_next(&mut self.guard, self.hay, self.at)?;
            if start == end && Some(end) == self.last {
                self.at += 1;
                continue;
            }
            self.last = Some(end);
            self.at = end;
            return Some(Match {
                hay: self.hay,
                start,
                end,
            });
        }
    }

    /// Counts the remaining matches from their ends alone. A search from the
    /// end of the previous match that ends there again found an empty match
    /// at that end, which `next` skips too, so no start is needed and a
    /// pattern searched with the forward and the reverse DFA skips the
    /// reverse scan.
    fn count(mut self) -> usize {
        let inner = self.guard.inner;
        if let Some(lit) = &inner.literal
            && !lit.needle().is_empty()
        {
            return literals(lit, self.hay, self.at);
        }
        let mut count = 0;
        while let Some(end) = inner.find_end(&mut self.guard, self.hay, self.at) {
            if Some(end) == self.last {
                self.at += 1;
                continue;
            }
            count += 1;
            self.last = Some(end);
            self.at = end;
        }
        count
    }
}

fn literals(lit: &Finder, hay: &[u8], mut at: usize) -> usize {
    let n = lit.needle().len();
    let mut found = [0; 64];
    let mut count = 0;
    loop {
        let (k, done) = lit.find_many(hay, at, &mut found);
        if k == 0 {
            return count;
        }
        for &q in &found[..k] {
            if q >= at {
                count += 1;
                at = q + n;
            }
        }
        at = at.max(done);
    }
}

/// Escapes every character of `text` that the syntax treats as special.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '.'
                | '+'
                | '*'
                | '?'
                | '('
                | ')'
                | '|'
                | '['
                | ']'
                | '{'
                | '}'
                | '^'
                | '$'
                | '#'
                | '&'
                | '-'
                | '~'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
