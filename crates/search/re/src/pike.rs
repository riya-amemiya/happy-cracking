use super::hir::{Kind, Look};
use super::nfa::{Nfa, State};
use super::sparse::SparseSet;
use super::unicode;

#[derive(Clone, Debug)]
struct Threads {
    set: SparseSet,
    slots: Vec<Option<usize>>,
}

impl Threads {
    fn new(nfa: &Nfa) -> Threads {
        Threads {
            set: SparseSet::new(nfa.states.len()),
            slots: vec![None; nfa.states.len() * nfa.slots],
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Frame {
    Explore(u32),
    Restore(usize, Option<usize>),
}

#[derive(Clone, Debug)]
pub(crate) struct Cache {
    current: Threads,
    next: Threads,
    stack: Vec<Frame>,
    scratch: Vec<Option<usize>>,
}

impl Cache {
    pub(crate) fn new(nfa: &Nfa) -> Cache {
        Cache {
            current: Threads::new(nfa),
            next: Threads::new(nfa),
            stack: Vec::new(),
            scratch: vec![None; nfa.slots],
        }
    }
}

fn decode(bytes: &[u8]) -> Option<Result<u32, ()>> {
    let first = *bytes.first()?;
    let len = match first {
        b if b < 0x80 => return Some(Ok(u32::from(b))),
        b if b & 0xe0 == 0xc0 => 2,
        b if b & 0xf0 == 0xe0 => 3,
        b if b & 0xf8 == 0xf0 => 4,
        _ => return Some(Err(())),
    };
    let Some(head) = bytes.get(..len) else {
        return Some(Err(()));
    };
    Some(
        std::str::from_utf8(head)
            .ok()
            .and_then(|s| s.chars().next())
            .map(u32::from)
            .ok_or(()),
    )
}

fn decode_last(bytes: &[u8]) -> Option<Result<u32, ()>> {
    if bytes.is_empty() {
        return None;
    }
    let mut start = bytes.len() - 1;
    let limit = bytes.len().saturating_sub(4);
    while start > limit && bytes[start] & 0xc0 == 0x80 {
        start -= 1;
    }
    decode(&bytes[start..])
}

fn word_before(hay: &[u8], at: usize) -> Result<bool, ()> {
    if at == 0 {
        return Ok(false);
    }
    match decode_last(&hay[..at]) {
        Some(Ok(c)) => Ok(unicode::is_word_char(c)),
        _ => Err(()),
    }
}

fn word_after(hay: &[u8], at: usize) -> Result<bool, ()> {
    match decode(&hay[at..]) {
        None => Ok(false),
        Some(Ok(c)) => Ok(unicode::is_word_char(c)),
        Some(Err(())) => Err(()),
    }
}

fn holds(look: Look, hay: &[u8], at: usize, term: u8) -> bool {
    if !look.is_unicode_word() {
        let prev = if at == 0 {
            Kind::EDGE
        } else {
            Kind::of(hay[at - 1], term)
        };
        let next = hay.get(at).map_or(Kind::EDGE, |&b| Kind::of(b, term));
        return look.holds(prev, next);
    }
    let before = word_before(hay, at);
    let after = word_after(hay, at);
    let b = before.unwrap_or(false);
    let a = after.unwrap_or(false);
    match look {
        Look::Word { .. } => b != a,
        Look::NotWord { .. } => matches!((before, after), (Ok(x), Ok(y)) if x == y),
        Look::WordStart { .. } => !b && a,
        Look::WordEnd { .. } => b && !a,
        Look::WordStartHalf { .. } => before == Ok(false),
        Look::WordEndHalf { .. } => after == Ok(false),
        _ => false,
    }
}

fn add(
    nfa: &Nfa,
    list: &mut Threads,
    stack: &mut Vec<Frame>,
    scratch: &mut [Option<usize>],
    start: u32,
    hay: &[u8],
    at: usize,
) {
    let width = nfa.slots;
    stack.push(Frame::Explore(start));
    while let Some(frame) = stack.pop() {
        match frame {
            Frame::Restore(slot, value) => scratch[slot] = value,
            Frame::Explore(id) => {
                if !list.set.insert(id) {
                    continue;
                }
                match &nfa.states[id as usize] {
                    State::Split(alts) => {
                        for &a in alts.iter().rev() {
                            stack.push(Frame::Explore(a));
                        }
                    }
                    State::Look { look, next } => {
                        if holds(*look, hay, at, nfa.term) {
                            stack.push(Frame::Explore(*next));
                        }
                    }
                    State::Save { slot, next } => {
                        let slot = *slot as usize;
                        if slot < width {
                            stack.push(Frame::Restore(slot, scratch[slot]));
                            scratch[slot] = Some(at);
                        }
                        stack.push(Frame::Explore(*next));
                    }
                    State::Fail => {}
                    State::Range { .. } | State::Sparse(_) | State::Match(_) => {
                        let base = id as usize * width;
                        list.slots[base..base + width].copy_from_slice(scratch);
                    }
                }
            }
        }
    }
}

pub(crate) struct Search<'h> {
    pub(crate) hay: &'h [u8],
    pub(crate) at: usize,
    pub(crate) end: usize,
    pub(crate) anchored: bool,
    pub(crate) earliest: bool,
}

pub(crate) fn search(
    nfa: &Nfa,
    cache: &mut Cache,
    input: &Search<'_>,
    slots: &mut [Option<usize>],
) -> bool {
    let Cache {
        current,
        next,
        stack,
        scratch,
    } = cache;
    let width = nfa.slots;
    let hay = input.hay;
    current.set.clear();
    next.set.clear();
    let mut matched = false;
    let mut i = input.at;
    loop {
        if !matched && (!input.anchored || i == input.at) {
            scratch.fill(None);
            add(nfa, current, stack, scratch, nfa.start, hay, i);
        }
        if current.set.is_empty() && (matched || input.anchored) {
            break;
        }
        next.set.clear();
        for k in 0..current.set.len() {
            let id = current.set.get(k);
            match &nfa.states[id as usize] {
                State::Match(_) => {
                    let base = id as usize * width;
                    let n = slots.len().min(width);
                    slots[..n].copy_from_slice(&current.slots[base..base + n]);
                    matched = true;
                    if input.earliest {
                        return true;
                    }
                    break;
                }
                state @ (State::Range { .. } | State::Sparse(_)) => {
                    if i < input.end
                        && let Some(target) = state.step(hay[i])
                    {
                        let base = id as usize * width;
                        scratch.copy_from_slice(&current.slots[base..base + width]);
                        add(nfa, next, stack, scratch, target, hay, i + 1);
                    }
                }
                _ => {}
            }
        }
        if i >= input.end {
            break;
        }
        std::mem::swap(current, next);
        i += 1;
    }
    matched
}
