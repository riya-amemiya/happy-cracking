use std::collections::HashMap;

use super::hir::{Class, Hir, Look};
use super::utf8;

#[derive(Clone, Debug)]
pub(crate) enum State {
    Range { lo: u8, hi: u8, next: u32 },
    Sparse(Box<[(u8, u8, u32)]>),
    Split(Box<[u32]>),
    Look { look: Look, next: u32 },
    Save { slot: u32, next: u32 },
    Match(u32),
    Fail,
}

impl State {
    #[inline]
    pub(crate) fn step(&self, byte: u8) -> Option<u32> {
        match self {
            State::Range { lo, hi, next } => (*lo <= byte && byte <= *hi).then_some(*next),
            State::Sparse(ranges) => {
                for &(lo, hi, next) in &**ranges {
                    if byte < lo {
                        return None;
                    }
                    if byte <= hi {
                        return Some(next);
                    }
                }
                None
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Nfa {
    pub(crate) states: Vec<State>,
    pub(crate) start: u32,
    pub(crate) unanchored: u32,
    pub(crate) slots: usize,
    pub(crate) classes: [u8; 256],
    pub(crate) class_count: usize,
    pub(crate) looks: Looks,
    pub(crate) term: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Looks {
    pub(crate) word: bool,
    pub(crate) line: bool,
    pub(crate) unicode_word: bool,
}

pub(crate) struct TooBig;

struct Compiler {
    states: Vec<State>,
    reverse: bool,
    term: u8,
    limit: usize,
    size: usize,
    ranges: HashMap<(u8, u8, u32), u32>,
    sparse: HashMap<Vec<(u8, u8, u32)>, u32>,
    fail: Option<u32>,
}

#[derive(Default)]
struct Node {
    edges: Vec<(u8, u8, Option<usize>)>,
}

pub(crate) fn compile(
    hir: &Hir,
    groups: usize,
    reverse: bool,
    term: u8,
    limit: usize,
) -> Result<Nfa, TooBig> {
    let mut c = Compiler::new(reverse, term, limit);
    let done = c.add(State::Match(0))?;
    let start = if reverse {
        c.compile(hir, done)?
    } else {
        let end = c.add(State::Save {
            slot: 1,
            next: done,
        })?;
        let body = c.compile(hir, end)?;
        c.add(State::Save {
            slot: 0,
            next: body,
        })?
    };
    c.finish(std::slice::from_ref(hir), start, groups * 2)
}

/// Compiles the patterns of a set into one NFA whose match state of each
/// pattern carries its index, and records no capture slots.
pub(crate) fn compile_set(
    hirs: &[Hir],
    reverse: bool,
    term: u8,
    limit: usize,
) -> Result<Nfa, TooBig> {
    let mut c = Compiler::new(reverse, term, limit);
    let mut alts = Vec::with_capacity(hirs.len());
    for (index, hir) in hirs.iter().enumerate() {
        let done = c.add(State::Match(index as u32))?;
        alts.push(c.compile(hir, done)?);
    }
    let start = if let [only] = alts[..] {
        only
    } else {
        c.add(State::Split(alts.into_boxed_slice()))?
    };
    c.finish(hirs, start, 0)
}

fn byte_classes(states: &[State], word: bool, line: bool, term: u8) -> ([u8; 256], usize) {
    let mut cut = [false; 257];
    let mut mark = |lo: u8, hi: u8| {
        cut[usize::from(lo)] = true;
        cut[usize::from(hi) + 1] = true;
    };
    for state in states {
        match state {
            State::Range { lo, hi, .. } => mark(*lo, *hi),
            State::Sparse(ranges) => {
                for &(lo, hi, _) in &**ranges {
                    mark(lo, hi);
                }
            }
            _ => {}
        }
    }
    if word {
        for (lo, hi) in [
            (b'0', b'9'),
            (b'A', b'Z'),
            (b'_', b'_'),
            (b'a', b'z'),
            (0x80, 0xff),
        ] {
            mark(lo, hi);
        }
    }
    if line {
        mark(b'\n', b'\n');
        mark(b'\r', b'\r');
        mark(term, term);
    }
    let mut classes = [0u8; 256];
    let mut class = 0usize;
    for b in 0..256 {
        if b > 0 && cut[b] {
            class += 1;
        }
        classes[b] = class as u8;
    }
    (classes, class + 1)
}

impl Compiler {
    fn new(reverse: bool, term: u8, limit: usize) -> Compiler {
        Compiler {
            states: Vec::new(),
            reverse,
            term,
            limit,
            size: 0,
            ranges: HashMap::new(),
            sparse: HashMap::new(),
            fail: None,
        }
    }

    fn finish(mut self, hirs: &[Hir], start: u32, slots: usize) -> Result<Nfa, TooBig> {
        let unanchored = if self.reverse {
            start
        } else {
            let lp = self.add(State::Fail)?;
            let any = self.add(State::Range {
                lo: 0,
                hi: 255,
                next: lp,
            })?;
            self.states[lp as usize] = State::Split(vec![start, any].into_boxed_slice());
            lp
        };
        let mut looks = Vec::new();
        for hir in hirs {
            hir.looks(&mut looks);
        }
        let word = looks.iter().any(|l| l.is_word());
        let line = looks.iter().any(|l| {
            matches!(
                l,
                Look::StartLf | Look::EndLf | Look::StartCrlf | Look::EndCrlf
            )
        });
        let unicode_word = looks.iter().any(|l| l.is_unicode_word());
        let (classes, class_count) = byte_classes(&self.states, word, line, self.term);
        Ok(Nfa {
            states: self.states,
            start,
            unanchored,
            slots,
            classes,
            class_count,
            looks: Looks {
                word,
                line,
                unicode_word,
            },
            term: self.term,
        })
    }

    fn add(&mut self, state: State) -> Result<u32, TooBig> {
        self.size += std::mem::size_of::<State>()
            + match &state {
                State::Sparse(r) => r.len() * 8,
                State::Split(a) => a.len() * 4,
                _ => 0,
            };
        if self.size > self.limit {
            return Err(TooBig);
        }
        self.states.push(state);
        Ok((self.states.len() - 1) as u32)
    }

    fn range(&mut self, lo: u8, hi: u8, next: u32) -> Result<u32, TooBig> {
        if let Some(&id) = self.ranges.get(&(lo, hi, next)) {
            return Ok(id);
        }
        let id = self.add(State::Range { lo, hi, next })?;
        self.ranges.insert((lo, hi, next), id);
        Ok(id)
    }

    fn sparse(&mut self, mut edges: Vec<(u8, u8, u32)>) -> Result<u32, TooBig> {
        if edges.len() == 1 {
            let (lo, hi, next) = edges[0];
            return self.range(lo, hi, next);
        }
        edges.sort_unstable();
        if let Some(&id) = self.sparse.get(&edges) {
            return Ok(id);
        }
        let id = self.add(State::Sparse(edges.clone().into_boxed_slice()))?;
        self.sparse.insert(edges, id);
        Ok(id)
    }

    fn fail(&mut self) -> Result<u32, TooBig> {
        if let Some(id) = self.fail {
            return Ok(id);
        }
        let id = self.add(State::Fail)?;
        self.fail = Some(id);
        Ok(id)
    }

    fn compile(&mut self, hir: &Hir, next: u32) -> Result<u32, TooBig> {
        match hir {
            Hir::Empty => Ok(next),
            Hir::Literal(bytes) => {
                let mut target = next;
                if self.reverse {
                    for &b in bytes {
                        target = self.range(b, b, target)?;
                    }
                } else {
                    for &b in bytes.iter().rev() {
                        target = self.range(b, b, target)?;
                    }
                }
                Ok(target)
            }
            Hir::Class(class) => self.class(class, next),
            Hir::Look(look) => self.add(State::Look { look: *look, next }),
            Hir::Capture { index, sub } => {
                if self.reverse {
                    return self.compile(sub, next);
                }
                let end = self.add(State::Save {
                    slot: index * 2 + 1,
                    next,
                })?;
                let body = self.compile(sub, end)?;
                self.add(State::Save {
                    slot: index * 2,
                    next: body,
                })
            }
            Hir::Concat(items) => {
                let mut target = next;
                if self.reverse {
                    for item in items {
                        target = self.compile(item, target)?;
                    }
                } else {
                    for item in items.iter().rev() {
                        target = self.compile(item, target)?;
                    }
                }
                Ok(target)
            }
            Hir::Alt(items) => {
                let mut alts = Vec::with_capacity(items.len());
                for item in items {
                    alts.push(self.compile(item, next)?);
                }
                self.add(State::Split(alts.into_boxed_slice()))
            }
            Hir::Repeat {
                min,
                max,
                greedy,
                sub,
            } => self.repeat(*min, *max, *greedy, sub, next),
        }
    }

    fn split(&mut self, greedy: bool, body: u32, skip: u32) -> Result<u32, TooBig> {
        let alts = if greedy { [body, skip] } else { [skip, body] };
        self.add(State::Split(Box::new(alts)))
    }

    fn repeat(
        &mut self,
        min: u32,
        max: Option<u32>,
        greedy: bool,
        sub: &Hir,
        next: u32,
    ) -> Result<u32, TooBig> {
        let (mut target, copies) = match max {
            None => {
                let lp = self.add(State::Fail)?;
                let body = self.compile(sub, lp)?;
                let alts = if greedy { [body, next] } else { [next, body] };
                self.states[lp as usize] = State::Split(Box::new(alts));
                if min == 0 && sub.never_empty() {
                    (lp, 0)
                } else if min == 0 {
                    (self.split(greedy, body, next)?, 0)
                } else {
                    (body, min - 1)
                }
            }
            Some(max) => {
                let mut target = next;
                for _ in min..max {
                    let body = self.compile(sub, target)?;
                    target = self.split(greedy, body, next)?;
                }
                (target, min)
            }
        };
        for _ in 0..copies {
            target = self.compile(sub, target)?;
        }
        Ok(target)
    }

    fn class(&mut self, class: &Class, next: u32) -> Result<u32, TooBig> {
        match class {
            Class::Bytes(ranges) => {
                if ranges.is_empty() {
                    return self.fail();
                }
                self.sparse(ranges.iter().map(|&(lo, hi)| (lo, hi, next)).collect())
            }
            Class::Unicode(ranges) => {
                if ranges.is_empty() {
                    return self.fail();
                }
                if ranges.iter().all(|r| r.1 < 0x80) {
                    return self.sparse(
                        ranges
                            .iter()
                            .map(|&(lo, hi)| (lo as u8, hi as u8, next))
                            .collect(),
                    );
                }
                let seqs = utf8::sequences(ranges);
                if seqs.is_empty() {
                    return self.fail();
                }
                if self.reverse {
                    self.reverse_sequences(&seqs, next)
                } else {
                    self.forward_sequences(&seqs, next)
                }
            }
        }
    }

    fn forward_sequences(&mut self, seqs: &[utf8::Sequence], next: u32) -> Result<u32, TooBig> {
        let mut nodes = vec![Node::default()];
        for seq in seqs {
            let mut cur = 0usize;
            for (k, &(lo, hi)) in seq.iter().enumerate() {
                let last = k + 1 == seq.len();
                let found = nodes[cur]
                    .edges
                    .last()
                    .filter(|e| e.0 == lo && e.1 == hi && e.2.is_some() && !last)
                    .and_then(|e| e.2);
                if let Some(child) = found {
                    cur = child;
                    continue;
                }
                if last {
                    nodes[cur].edges.push((lo, hi, None));
                } else {
                    nodes.push(Node::default());
                    let child = nodes.len() - 1;
                    nodes[cur].edges.push((lo, hi, Some(child)));
                    cur = child;
                }
            }
        }
        self.emit(&nodes, 0, next)
    }

    fn emit(&mut self, nodes: &[Node], node: usize, next: u32) -> Result<u32, TooBig> {
        let mut edges = Vec::with_capacity(nodes[node].edges.len());
        for &(lo, hi, child) in &nodes[node].edges {
            let target = match child {
                None => next,
                Some(child) => self.emit(nodes, child, next)?,
            };
            edges.push((lo, hi, target));
        }
        self.sparse(edges)
    }

    fn reverse_sequences(&mut self, seqs: &[utf8::Sequence], next: u32) -> Result<u32, TooBig> {
        let mut alts = Vec::with_capacity(seqs.len());
        for seq in seqs {
            let mut target = next;
            for &(lo, hi) in seq {
                target = self.range(lo, hi, target)?;
            }
            if !alts.contains(&target) {
                alts.push(target);
            }
        }
        if alts.len() == 1 {
            return Ok(alts[0]);
        }
        self.add(State::Split(alts.into_boxed_slice()))
    }
}
