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
        let wp = prev == Kind::Word;
        let wn = next == Kind::Word;
        match self {
            Look::Start => prev == Kind::Edge,
            Look::End => next == Kind::Edge,
            Look::StartLf => matches!(prev, Kind::Edge | Kind::Lf),
            Look::EndLf => matches!(next, Kind::Edge | Kind::Lf),
            Look::StartCrlf => {
                matches!(prev, Kind::Edge | Kind::Lf) || (prev == Kind::Cr && next != Kind::Lf)
            }
            Look::EndCrlf => {
                matches!(next, Kind::Edge | Kind::Cr) || (next == Kind::Lf && prev != Kind::Cr)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Edge,
    Lf,
    Cr,
    Word,
    Other,
}

impl Kind {
    pub(crate) fn of(byte: u8) -> Kind {
        match byte {
            b'\n' => Kind::Lf,
            b'\r' => Kind::Cr,
            b if b.is_ascii_alphanumeric() || b == b'_' => Kind::Word,
            _ => Kind::Other,
        }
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
