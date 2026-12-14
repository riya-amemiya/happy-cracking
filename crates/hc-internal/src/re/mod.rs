//! A regex engine for byte haystacks that accepts the syntax of the `regex`
//! crate and returns the same leftmost-first matches.
//!
//! A pattern is parsed into a small HIR, compiled into a forward and a
//! reverse Thompson NFA over bytes, and searched with a lazy DFA: the forward
//! DFA finds where the match ends, and the reverse DFA, run back from there,
//! finds where it starts. Literal prefixes skip ahead with `memchr`, and a
//! pattern that is a plain literal is searched with `memmem` alone. A `PikeVM`
//! resolves capture groups and takes over when the DFA gives up, which
//! happens when its cache fills too often or when a Unicode word boundary
//! meets a non-ASCII byte.

mod dfa;
mod hir;
mod nfa;
mod parse;
mod pike;
mod prefilter;
mod sparse;
#[cfg(test)]
mod tests;
mod unicode;
mod utf8;

use std::fmt;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use memchr::memmem::Finder;

use hir::{Hir, Look};
use parse::{Flags, Options};
use prefilter::Prefilter;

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

struct Cache {
    fwd: dfa::Cache,
    rev: dfa::Cache,
    pike: pike::Cache,
    slots: Vec<Option<usize>>,
}

struct Inner {
    pattern: String,
    names: Vec<Option<String>>,
    nfa: nfa::Nfa,
    rnfa: nfa::Nfa,
    fwd: dfa::Dfa,
    rev: dfa::Dfa,
    anchored: bool,
    prefilter: Option<Prefilter>,
    literal: Option<Finder<'static>>,
    pool: Mutex<Vec<Cache>>,
}

/// A compiled regex that searches byte slices.
///
/// Clones share the compiled program and the pool of search caches, so a
/// clone is cheap and every clone may search from its own thread.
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

struct Guard<'r> {
    inner: &'r Inner,
    cache: Option<Cache>,
}

impl Guard<'_> {
    fn get(&mut self) -> &mut Cache {
        self.cache.get_or_insert_with(|| self.inner.new_cache())
    }
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if let Some(cache) = self.cache.take() {
            self.inner
                .pool
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(cache);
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
        Cache {
            fwd: self.fwd.cache(&self.nfa),
            rev: self.rev.cache(&self.rnfa),
            pike: pike::Cache::new(&self.nfa),
            slots: vec![None; self.nfa.slots],
        }
    }

    fn pike(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        earliest: bool,
    ) -> Option<(usize, usize)> {
        let Cache { pike, slots, .. } = cache;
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

    fn find(&self, cache: &mut Cache, hay: &[u8], at: usize) -> Option<(usize, usize)> {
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
        let end = match self.fwd.find_fwd(
            &self.nfa,
            &mut cache.fwd,
            hay,
            at,
            false,
            self.prefilter.as_ref(),
        ) {
            Ok(None) => return None,
            Ok(Some(end)) => end,
            Err(dfa::GaveUp) => return self.pike(cache, hay, at, false),
        };
        match self.rev.find_rev(&self.rnfa, &mut cache.rev, hay, at, end) {
            Ok(Some(start)) => Some((start, end)),
            _ => self.pike(cache, hay, at, false),
        }
    }

    fn shortest(&self, cache: &mut Cache, hay: &[u8], at: usize) -> Option<usize> {
        if at > hay.len() {
            return None;
        }
        if let Some(lit) = &self.literal {
            return lit.find(&hay[at..]).map(|i| at + i + lit.needle().len());
        }
        if self.anchored && at > 0 {
            return None;
        }
        match self.fwd.find_fwd(
            &self.nfa,
            &mut cache.fwd,
            hay,
            at,
            true,
            self.prefilter.as_ref(),
        ) {
            Ok(end) => end,
            Err(dfa::GaveUp) => self.pike(cache, hay, at, true).map(|m| m.1),
        }
    }

    fn captures(
        &self,
        cache: &mut Cache,
        hay: &[u8],
        at: usize,
        out: &mut [Option<usize>],
    ) -> Option<(usize, usize)> {
        out.fill(None);
        let (start, end) = self.find(cache, hay, at)?;
        let input = pike::Search {
            hay,
            at: start,
            end,
            anchored: true,
            earliest: false,
        };
        if !pike::search(&self.nfa, &mut cache.pike, &input, out) || out.get(1) != Some(&Some(end))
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
        let nfa = nfa::compile(&parsed.hir, groups, false, size_limit).map_err(too_big)?;
        let rnfa = nfa::compile(&parsed.hir, groups, true, size_limit).map_err(too_big)?;
        let anchored = anchored_start(&parsed.hir);
        let prefilter = if anchored {
            None
        } else {
            prefilter::build(&parsed.hir)
        };
        let literal = prefilter::literal(&parsed.hir).map(|lit| Finder::new(&lit).into_owned());
        let fwd = dfa::Dfa::new(&nfa, anchored, false, prefilter.is_some(), dfa_limit);
        let rev = dfa::Dfa::new(&rnfa, true, true, false, dfa_limit);
        Ok(Regex {
            inner: Arc::new(Inner {
                pattern: pattern.to_string(),
                names: parsed.names,
                nfa,
                rnfa,
                fwd,
                rev,
                anchored,
                prefilter,
                literal,
                pool: Mutex::new(Vec::new()),
            }),
        })
    }

    fn guard(&self) -> Guard<'_> {
        let cache = self
            .inner
            .pool
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        Guard {
            inner: &self.inner,
            cache,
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
        self.shortest_match_at(hay, at).is_some()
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
        let mut guard = self.guard();
        self.inner.shortest(guard.get(), hay, at)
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
        let mut guard = self.guard();
        self.inner
            .find(guard.get(), hay, at)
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
        let mut guard = self.guard();
        self.inner
            .captures(guard.get(), hay, at, &mut locs.0)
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
            let (start, end) = inner.find(self.guard.get(), self.hay, self.at)?;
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
