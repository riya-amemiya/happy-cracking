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

use memchr::memmem::Finder;

use super::dfa::{self, Dfa, GaveUp};
use super::hir::{Class, Hir};
use super::nfa::{self, Nfa};
use super::prefilter::frequency;

pub(crate) struct Split {
    finder: Finder<'static>,
    nfa: Nfa,
    dfa: Dfa,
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

impl Split {
    pub(crate) fn build(
        hir: &Hir,
        groups: usize,
        size_limit: usize,
        dfa_limit: usize,
    ) -> Option<Split> {
        let Hir::Concat(items) = strip(hir) else {
            return None;
        };
        let mut alphabet = [false; 256];
        let mut best: Option<(u32, usize)> = None;
        for (k, item) in items.iter().enumerate() {
            if let Hir::Literal(lit) = item
                && k > 0
                && !lit.is_empty()
                && !overlaps(lit)
                && lit.iter().any(|&b| !alphabet[usize::from(b)])
            {
                let score = lit.iter().map(|&b| frequency(b)).min().unwrap_or(u32::MAX);
                if best.is_none_or(|(s, _)| score < s) {
                    best = Some((score, k));
                }
            }
            mark(item, &mut alphabet);
        }
        let (_, k) = best?;
        let Hir::Literal(lit) = &items[k] else {
            return None;
        };
        let prefix = Hir::Concat(items[..k].to_vec());
        let nfa = nfa::compile(&prefix, groups, true, size_limit).ok()?;
        let dfa = Dfa::new(&nfa, true, true, false, dfa_limit);
        Some(Split {
            finder: Finder::new(lit).into_owned(),
            nfa,
            dfa,
        })
    }

    pub(crate) fn cache(&self) -> dfa::Cache {
        self.dfa.cache(&self.nfa)
    }

    pub(crate) fn next(
        &self,
        cache: &mut dfa::Cache,
        hay: &[u8],
        at: usize,
    ) -> Result<Option<usize>, GaveUp> {
        let mut from = at;
        while let Some(i) = hay.get(from..).and_then(|rest| self.finder.find(rest)) {
            let j = from + i;
            if let Some(start) = self.dfa.find_rev(&self.nfa, cache, hay, at, j)? {
                return Ok(Some(start));
            }
            from = j + 1;
        }
        Ok(None)
    }
}
