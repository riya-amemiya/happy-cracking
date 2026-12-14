//! Sets of patterns that report which of them match a haystack, with the
//! same options and answers as `regex::bytes::RegexSet`.
//!
//! The patterns are compiled into one NFA whose match state of each pattern
//! carries its index, and one lazy DFA scans the haystack once for all of
//! them. That DFA keeps every thread past a match, so each state it enters
//! through a match lists the patterns that matched there. When every
//! pattern ends with `\z`, the NFA is compiled backwards and the scan runs
//! anchored from the end of the haystack, so a path whose last bytes no
//! pattern ends with is rejected after reading those bytes. Otherwise the
//! scan runs forward, anchored when every pattern starts with `\A`. It
//! stops early once every pattern has matched. When the DFA gives up, the
//! patterns that it has not yet seen match are searched one at a time with
//! a [`Regex`] each, compiled the first time that happens.

use std::cell::RefCell;
use std::fmt;
use std::iter::Copied;
use std::slice;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::dfa::{self, Dfa, Marks};
use super::hir::{Hir, Look};
use super::nfa::{self, Nfa};
use super::{Error, Regex, RegexBuilder, Slots, anchored_start, parse, put_local, take_local};

/// Configures and builds a [`RegexSet`], with the options of
/// `regex::bytes::RegexSetBuilder` that a caller here sets.
#[derive(Clone, Debug)]
pub struct RegexSetBuilder {
    patterns: Vec<String>,
    options: RegexBuilder,
}

impl RegexSetBuilder {
    /// Starts a builder for `patterns` with Unicode mode on and every other
    /// flag off.
    #[must_use]
    pub fn new<I, S>(patterns: I) -> RegexSetBuilder
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        RegexSetBuilder {
            patterns: patterns
                .into_iter()
                .map(|p| p.as_ref().to_string())
                .collect(),
            options: RegexBuilder::new(""),
        }
    }

    /// Compiles the patterns.
    pub fn build(&self) -> Result<RegexSet, Error> {
        let mut hirs = Vec::with_capacity(self.patterns.len());
        for pattern in &self.patterns {
            hirs.push(
                parse::parse(pattern, self.options.options)
                    .map_err(Error::Syntax)?
                    .hir,
            );
        }
        let limit = self.options.size_limit;
        let reverse = hirs.iter().all(anchored_end);
        let nfa = nfa::compile_set(&hirs, reverse, self.options.options.line_terminator, limit)
            .map_err(|_| Error::CompiledTooBig(limit))?;
        let dfa = Dfa::set(
            &nfa,
            reverse || hirs.iter().all(anchored_start),
            reverse,
            self.options.dfa_size_limit,
        );
        Ok(RegexSet {
            inner: Arc::new(SetInner {
                patterns: self.patterns.clone(),
                options: self.options.clone(),
                nfa,
                dfa,
                fallback: OnceLock::new(),
                pool: Mutex::new(Vec::new()),
            }),
        })
    }

    /// Sets the `i` flag of every pattern.
    pub fn case_insensitive(&mut self, yes: bool) -> &mut RegexSetBuilder {
        self.options.case_insensitive(yes);
        self
    }

    /// Sets the `s` flag of every pattern.
    pub fn dot_matches_new_line(&mut self, yes: bool) -> &mut RegexSetBuilder {
        self.options.dot_matches_new_line(yes);
        self
    }

    /// Sets the `u` flag of every pattern.
    pub fn unicode(&mut self, yes: bool) -> &mut RegexSetBuilder {
        self.options.unicode(yes);
        self
    }

    /// Limits the size of the compiled program in bytes.
    pub fn size_limit(&mut self, bytes: usize) -> &mut RegexSetBuilder {
        self.options.size_limit(bytes);
        self
    }

    /// Limits the memory of the lazy DFA in bytes.
    pub fn dfa_size_limit(&mut self, bytes: usize) -> &mut RegexSetBuilder {
        self.options.dfa_size_limit(bytes);
        self
    }
}

fn anchored_end(hir: &Hir) -> bool {
    match hir {
        Hir::Look(Look::End) => true,
        Hir::Capture { sub, .. } => anchored_end(sub),
        Hir::Concat(items) => items.last().is_some_and(anchored_end),
        Hir::Alt(items) => items.iter().all(anchored_end),
        Hir::Repeat { min, sub, .. } => *min > 0 && anchored_end(sub),
        _ => false,
    }
}

struct SetInner {
    patterns: Vec<String>,
    options: RegexBuilder,
    nfa: Nfa,
    dfa: Dfa,
    fallback: OnceLock<Vec<Regex>>,
    pool: Mutex<Vec<SetCache>>,
}

/// What one thread searches with: the lazy DFA cache and one flag for each
/// pattern, all of them clear between searches. It is boxed so that the pool
/// and the thread-local slot move a pointer instead of the cache itself.
struct SetCache(Box<Scratch>);

struct Scratch {
    dfa: dfa::Cache,
    seen: Vec<bool>,
}

impl SetInner {
    fn fallback(&self) -> &[Regex] {
        self.fallback.get_or_init(|| {
            self.patterns
                .iter()
                .map(|pattern| {
                    let mut options = self.options.clone();
                    options.pattern.clone_from(pattern);
                    options.size_limit = usize::MAX;
                    options
                        .build()
                        .expect("a pattern of a built set compiles without a size limit")
                })
                .collect()
        })
    }
}

thread_local! {
    static LOCAL: RefCell<Slots<SetInner, SetCache>> = const { RefCell::new(Slots::EMPTY) };
}

/// A compiled set of patterns that searches byte slices.
///
/// Clones share the compiled program and the pool of search caches, so a
/// clone is cheap and every clone may search from its own thread. Each
/// thread keeps the caches of up to eight sets it searched with until those
/// sets are dropped, so a thread that searches with a few sets in turn takes
/// no lock.
#[derive(Clone)]
pub struct RegexSet {
    inner: Arc<SetInner>,
}

impl fmt::Debug for RegexSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RegexSet")
            .field(&self.inner.patterns)
            .finish()
    }
}

impl RegexSet {
    /// A set of no patterns, which matches nothing.
    #[must_use]
    pub fn empty() -> RegexSet {
        RegexSetBuilder::new::<[&str; 0], &str>([])
            .build()
            .expect("a set of no patterns compiles")
    }

    /// Whether any pattern matches anywhere in `hay`.
    #[must_use]
    pub fn is_match(&self, hay: &[u8]) -> bool {
        self.search(hay, None)
    }

    /// Which patterns match anywhere in `hay`.
    #[must_use]
    pub fn matches(&self, hay: &[u8]) -> SetMatches {
        let mut matched = Vec::new();
        self.search(hay, Some(&mut matched));
        matched.sort_unstable();
        SetMatches { matched }
    }

    fn search(&self, hay: &[u8], mut list: Option<&mut Vec<usize>>) -> bool {
        let inner = &self.inner;
        let mut cache = take_local(&LOCAL, inner)
            .or_else(|| {
                inner
                    .pool
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .pop()
            })
            .unwrap_or_else(|| {
                SetCache(Box::new(Scratch {
                    dfa: inner.dfa.cache(&inner.nfa),
                    seen: vec![false; inner.patterns.len()],
                }))
            });
        let Scratch { dfa, seen } = &mut *cache.0;
        let mut marks = list.as_deref_mut().map(|list| Marks { seen, list });
        let found = match inner.dfa.scan_set(&inner.nfa, dfa, hay, marks.as_mut()) {
            Ok(any) => any,
            Err(_) => match &mut marks {
                None => inner.fallback().iter().any(|re| re.is_match(hay)),
                Some(marks) => {
                    for (pattern, re) in inner.fallback().iter().enumerate() {
                        if !marks.seen[pattern] && re.is_match(hay) {
                            marks.add(pattern);
                        }
                    }
                    !marks.list.is_empty()
                }
            },
        };
        if let Some(list) = list {
            for &pattern in &*list {
                seen[pattern] = false;
            }
        }
        if let Some(cache) = put_local(&LOCAL, inner, cache) {
            inner
                .pool
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(cache);
        }
        found
    }
}

/// The patterns of a [`RegexSet`] that matched a haystack.
#[derive(Clone, Debug)]
pub struct SetMatches {
    matched: Vec<usize>,
}

impl SetMatches {
    /// The indices of the patterns that matched, in increasing order.
    #[must_use]
    pub fn iter(&self) -> SetMatchesIter<'_> {
        SetMatchesIter(self.matched.iter().copied())
    }
}

impl<'a> IntoIterator for &'a SetMatches {
    type Item = usize;
    type IntoIter = SetMatchesIter<'a>;

    fn into_iter(self) -> SetMatchesIter<'a> {
        self.iter()
    }
}

/// The iterator of [`SetMatches::iter`].
#[derive(Clone, Debug)]
pub struct SetMatchesIter<'a>(Copied<slice::Iter<'a, usize>>);

impl Iterator for SetMatchesIter<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        self.0.next()
    }
}

impl DoubleEndedIterator for SetMatchesIter<'_> {
    fn next_back(&mut self) -> Option<usize> {
        self.0.next_back()
    }
}
