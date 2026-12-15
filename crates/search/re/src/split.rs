//! Skips ahead to the possible starts of a match through a literal that
//! every match holds after a prefix.
//!
//! A pattern such as `\w+@\w+\.com` has no literal at its start, so a
//! prefilter cannot point at its matches. Every match does hold `@` right
//! after a match of `\w+`, and no match of `\w+` holds `@`. The search finds
//! the next `@` with `memmem`, runs the reverse DFA of `\w+` back from it, and
//! jumps to the leftmost start that the reverse DFA reaches.
//!
//! The jump skips no match. A match that starts before the jump target and
//! ends after the literal would have its prefix run across the literal, which
//! the prefix cannot do because one byte of the literal is outside every
//! string the prefix matches, and the literal cannot overlap itself. The
//! same byte stops every reverse scan at the previous occurrence of the
//! literal, so the reverse scans read each byte of the haystack at most once.
//!
//! When every byte of the literal can occur inside the prefix, as `ing` can
//! inside `[A-Z][a-z]+` in `[A-Z][a-z]+ing`, the reverse DFA runs the
//! prefixes of the prefix instead: every string that some match of the
//! prefix starts with, look-arounds left out. It jumps to the leftmost
//! position from which such a string reaches the first occurrence of the
//! literal, or to the occurrence itself when none does. A match that starts
//! before that position holds the literal at that occurrence or after it,
//! so the part of its prefix up to the occurrence is such a string, and the
//! position would not be leftmost. The literal then may overlap itself. This
//! kind is used only when the prefix cannot match a space and the literal
//! has three bytes or a rare byte, because a reverse scan that runs back
//! across words, or a literal found every few bytes, costs more than the
//! forward DFA saves.
//!
//! The search keeps the occurrence and the target of the last jump, and a
//! call from a position at or before that occurrence returns the larger of
//! the position and the target without scanning, so each reverse scan
//! starts past the occurrence of the previous one.

use memchr::memmem::Finder;

use super::dfa::{self, Dfa, GaveUp};
use super::hir::{Class, Hir};
use super::nfa::{self, Nfa};
use super::prefilter::{RARE, frequency, rate};

const SPLIT_COST: u32 = 8;

pub(crate) struct Split {
    finder: Finder<'static>,
    nfa: Nfa,
    dfa: Dfa,
    score: u32,
}

fn strip(hir: &Hir) -> &Hir {
    match hir {
        Hir::Capture { sub, .. } => strip(sub),
        other => other,
    }
}

fn mark(hir: &Hir, alphabet: &mut [bool; 256]) {
    match hir {
        Hir::Empty | Hir::Look(_) => {}
        Hir::Literal(bytes) => {
            for &b in bytes {
                alphabet[usize::from(b)] = true;
            }
        }
        Hir::Class(Class::Bytes(ranges)) => {
            for &(a, b) in ranges {
                for x in a..=b {
                    alphabet[usize::from(x)] = true;
                }
            }
        }
        Hir::Class(Class::Unicode(ranges)) => {
            for &(a, b) in ranges {
                for x in a..=b.min(0x7f) {
                    alphabet[x as usize] = true;
                }
                if b >= 0x80 {
                    alphabet[0x80..].fill(true);
                }
            }
        }
        Hir::Repeat { sub, .. } | Hir::Capture { sub, .. } => mark(sub, alphabet),
        Hir::Concat(items) | Hir::Alt(items) => {
            for item in items {
                mark(item, alphabet);
            }
        }
    }
}

fn overlaps(lit: &[u8]) -> bool {
    (1..lit.len()).any(|k| lit[..k] == lit[lit.len() - k..])
}

fn optional(hir: Hir) -> Hir {
    Hir::alt(vec![Hir::Empty, hir])
}

fn prefixes(hir: &Hir) -> Hir {
    match hir {
        Hir::Empty | Hir::Look(_) | Hir::Repeat { max: Some(0), .. } => Hir::Empty,
        Hir::Literal(bytes) => bytes.iter().rev().fold(Hir::Empty, |rest, &b| {
            optional(Hir::concat(vec![Hir::Literal(vec![b]), rest]))
        }),
        Hir::Class(_) => optional(hir.clone()),
        Hir::Capture { sub, .. } => prefixes(sub),
        Hir::Repeat { max, sub, .. } => Hir::concat(vec![
            Hir::Repeat {
                min: 0,
                max: max.map(|m| m - 1),
                greedy: true,
                sub: sub.clone(),
            },
            prefixes(sub),
        ]),
        Hir::Concat(items) => match items.split_last() {
            None => Hir::Empty,
            Some((tail, head)) => head.iter().rev().fold(prefixes(tail), |rest, item| {
                Hir::alt(vec![prefixes(item), Hir::concat(vec![item.clone(), rest])])
            }),
        },
        Hir::Alt(items) => Hir::alt(items.iter().map(prefixes).collect()),
    }
}

impl Split {
    pub(crate) fn build(
        hir: &Hir,
        groups: usize,
        term: u8,
        size_limit: usize,
        dfa_limit: usize,
    ) -> Option<Split> {
        let Hir::Concat(items) = strip(hir) else {
            return None;
        };
        let mut alphabet = [false; 256];
        let mut best: Option<(u32, usize)> = None;
        let mut closed: Option<(u32, usize)> = None;
        for (k, item) in items.iter().enumerate() {
            if let Hir::Literal(lit) = item
                && k > 0
                && !lit.is_empty()
            {
                let score = lit.iter().map(|&b| frequency(b)).min().unwrap_or(u32::MAX);
                if !overlaps(lit) && lit.iter().any(|&b| !alphabet[usize::from(b)]) {
                    if best.is_none_or(|(s, _)| score < s) {
                        best = Some((score, k));
                    }
                } else if !(0x80..0xc0).contains(&lit[0])
                    && !alphabet[usize::from(b' ')]
                    && (lit.len() >= 3 || score <= RARE)
                    && closed.is_none_or(|(s, _)| score < s)
                {
                    closed = Some((score, k));
                }
            }
            mark(item, &mut alphabet);
        }
        let (k, prefix) = match (best, closed) {
            (Some((_, k)), _) => (k, Hir::Concat(items[..k].to_vec())),
            (None, Some((_, k))) => (k, prefixes(&Hir::concat(items[..k].to_vec()))),
            (None, None) => return None,
        };
        let Hir::Literal(lit) = &items[k] else {
            return None;
        };
        let nfa = nfa::compile(&prefix, groups, true, term, size_limit).ok()?;
        let dfa = Dfa::new(&nfa, true, true, false, dfa_limit);
        Some(Split {
            finder: Finder::new(lit).into_owned(),
            nfa,
            dfa,
            score: rate(lit).saturating_mul(SPLIT_COST),
        })
    }

    pub(crate) fn score(&self) -> u32 {
        self.score
    }

    pub(crate) fn cache(&self) -> dfa::Cache {
        self.dfa.cache(&self.nfa)
    }

    pub(crate) fn next(
        &self,
        cache: &mut dfa::Cache,
        hay: &[u8],
        at: usize,
        last: &mut Option<(usize, usize)>,
    ) -> Result<Option<usize>, GaveUp> {
        if let Some((found, start)) = *last
            && at <= found
        {
            return Ok(Some(at.max(start)));
        }
        let mut from = at;
        while let Some(i) = hay.get(from..).and_then(|rest| self.finder.find(rest)) {
            let j = from + i;
            if let Some(start) = self.dfa.find_rev(&self.nfa, cache, hay, at, j)? {
                *last = Some((j, start));
                return Ok(Some(start));
            }
            from = j + 1;
        }
        Ok(None)
    }

    /// [`Split::next`] for a caller that looked for the literal before it
    /// took a cache. `found` is the first place at or after `at` where the
    /// literal starts. It records what it finds in `last`, so that the
    /// `next` that follows from `at` answers without a second search.
    pub(crate) fn after(
        &self,
        cache: &mut dfa::Cache,
        hay: &[u8],
        at: usize,
        mut found: Option<usize>,
        last: &mut Option<(usize, usize)>,
    ) -> Result<Option<usize>, GaveUp> {
        while let Some(j) = found {
            if let Some(start) = self.dfa.find_rev(&self.nfa, cache, hay, at, j)? {
                *last = Some((j, start));
                return Ok(Some(start));
            }
            found = self.literal(hay, j + 1);
        }
        Ok(None)
    }

    /// The first place at or after `from` where the literal starts. A
    /// search call looks for it before it takes a cache, so a haystack
    /// without the literal costs this search and nothing else.
    #[inline]
    pub(crate) fn literal(&self, hay: &[u8], from: usize) -> Option<usize> {
        let rest = hay.get(from..)?;
        self.finder.find(rest).map(|i| from + i)
    }
}
