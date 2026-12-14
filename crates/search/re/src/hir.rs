#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Look {
    Start,
    End,
    StartLf,
    EndLf,
    StartCrlf,
    EndCrlf,
    Word { unicode: bool },
    NotWord { unicode: bool },
    WordStart { unicode: bool },
    WordEnd { unicode: bool },
    WordStartHalf { unicode: bool },
    WordEndHalf { unicode: bool },
}

impl Look {
    pub(crate) fn is_unicode_word(self) -> bool {
        matches!(
            self,
            Look::Word { unicode: true }
                | Look::NotWord { unicode: true }
                | Look::WordStart { unicode: true }
                | Look::WordEnd { unicode: true }
                | Look::WordStartHalf { unicode: true }
                | Look::WordEndHalf { unicode: true }
        )
    }

    pub(crate) fn is_word(self) -> bool {
        !matches!(
            self,
            Look::Start | Look::End | Look::StartLf | Look::EndLf | Look::StartCrlf | Look::EndCrlf
        )
    }

    pub(crate) fn holds(self, prev: Kind, next: Kind) -> bool {
        let wp = prev.has(Kind::WORD);
        let wn = next.has(Kind::WORD);
        match self {
            Look::Start => prev == Kind::EDGE,
            Look::End => next == Kind::EDGE,
            Look::StartLf => prev == Kind::EDGE || prev.has(Kind::TERM),
            Look::EndLf => next == Kind::EDGE || next.has(Kind::TERM),
            Look::StartCrlf => {
                prev == Kind::EDGE
                    || prev.has(Kind::LF)
                    || (prev.has(Kind::CR) && !next.has(Kind::LF))
            }
            Look::EndCrlf => {
                next == Kind::EDGE
                    || next.has(Kind::CR)
                    || (next.has(Kind::LF) && !prev.has(Kind::CR))
            }
            Look::Word { .. } => wp != wn,
            Look::NotWord { .. } => wp == wn,
            Look::WordStart { .. } => !wp && wn,
            Look::WordEnd { .. } => wp && !wn,
            Look::WordStartHalf { .. } => !wp,
            Look::WordEndHalf { .. } => !wn,
        }
    }
}

/// What an assertion sees on one side of a position: the edge of the
/// haystack, or the set of properties of the byte there. A byte can have
/// several, such as `\n` when it is also the line terminator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Kind(u8);

impl Kind {
    pub(crate) const OTHER: Kind = Kind(0);
    pub(crate) const EDGE: Kind = Kind(1);
    pub(crate) const WORD: u8 = 1 << 1;
    pub(crate) const LF: u8 = 1 << 2;
    pub(crate) const CR: u8 = 1 << 3;
    pub(crate) const TERM: u8 = 1 << 4;
    pub(crate) const COUNT: usize = 1 << 5;

    /// The properties of each byte that hold whatever byte ends a line.
    const FIXED: [u8; 256] = {
        let mut bits = [0; 256];
        let mut at = 0;
        while at < 256 {
            let byte = at as u8;
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                bits[at] |= Kind::WORD;
            }
            if byte == b'\n' {
                bits[at] |= Kind::LF;
            }
            if byte == b'\r' {
                bits[at] |= Kind::CR;
            }
            at += 1;
        }
        bits
    };

    /// The properties of `byte` when `term` ends a line for `(?m:^)`,
    /// `(?m:$)`, and `.`.
    pub(crate) fn of(byte: u8, term: u8) -> Kind {
        let bits = Kind::FIXED[usize::from(byte)];
        Kind(if byte == term {
            bits | Kind::TERM
        } else {
            bits
        })
    }

    pub(crate) fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    /// The context of every byte when `term` ends a line, without the
    /// properties outside `keep`, so that bytes no assertion of the pattern
    /// tells apart share one context.
    pub(crate) fn table(term: u8, keep: u8) -> [Kind; 256] {
        let mut kinds = Kind::FIXED.map(|bits| Kind(bits & keep));
        kinds[usize::from(term)] = Kind(Kind::of(term, term).0 & keep);
        kinds
    }

    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    Unicode(Vec<(u32, u32)>),
    Bytes(Vec<(u8, u8)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Hir {
    Empty,
    Literal(Vec<u8>),
    Class(Class),
    Look(Look),
    Repeat {
        min: u32,
        max: Option<u32>,
        greedy: bool,
        sub: Box<Hir>,
    },
    Capture {
        index: u32,
        sub: Box<Hir>,
    },
    Concat(Vec<Hir>),
    Alt(Vec<Hir>),
}

impl Hir {
    pub(crate) fn concat(items: Vec<Hir>) -> Hir {
        let mut out: Vec<Hir> = Vec::with_capacity(items.len());
        for item in items {
            match item {
                Hir::Empty => {}
                Hir::Concat(inner) => out.extend(inner),
                Hir::Literal(bytes) => {
                    if let Some(Hir::Literal(last)) = out.last_mut() {
                        last.extend_from_slice(&bytes);
                    } else {
                        out.push(Hir::Literal(bytes));
                    }
                }
                other => out.push(other),
            }
        }
        match out.len() {
            0 => Hir::Empty,
            1 => out.pop().unwrap_or(Hir::Empty),
            _ => Hir::Concat(out),
        }
    }

    pub(crate) fn alt(mut items: Vec<Hir>) -> Hir {
        if items.len() == 1 {
            return items.pop().unwrap_or(Hir::Empty);
        }
        Hir::Alt(items)
    }

    pub(crate) fn never_empty(&self) -> bool {
        match self {
            Hir::Empty | Hir::Look(_) => false,
            Hir::Literal(bytes) => !bytes.is_empty(),
            Hir::Class(Class::Unicode(ranges)) => !ranges.is_empty(),
            Hir::Class(Class::Bytes(ranges)) => !ranges.is_empty(),
            Hir::Repeat { min, sub, .. } => *min > 0 && sub.never_empty(),
            Hir::Capture { sub, .. } => sub.never_empty(),
            Hir::Concat(items) => items.iter().any(Hir::never_empty),
            Hir::Alt(items) => items.iter().all(Hir::never_empty),
        }
    }

    pub(crate) fn looks(&self, out: &mut Vec<Look>) {
        match self {
            Hir::Look(look) => out.push(*look),
            Hir::Repeat { sub, .. } | Hir::Capture { sub, .. } => sub.looks(out),
            Hir::Concat(items) | Hir::Alt(items) => {
                for item in items {
                    item.looks(out);
                }
            }
            Hir::Empty | Hir::Literal(_) | Hir::Class(_) => {}
        }
    }
}
