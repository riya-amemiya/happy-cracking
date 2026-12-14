use super::hir::{Class, Hir, Look};
use super::unicode::{self, MAX};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flags(pub(crate) u8);

impl Flags {
    pub(crate) const CASE_INSENSITIVE: u8 = 1;
    pub(crate) const MULTI_LINE: u8 = 1 << 1;
    pub(crate) const DOT_MATCHES_NEW_LINE: u8 = 1 << 2;
    pub(crate) const SWAP_GREED: u8 = 1 << 3;
    pub(crate) const UNICODE: u8 = 1 << 4;
    pub(crate) const IGNORE_WHITESPACE: u8 = 1 << 5;
    pub(crate) const CRLF: u8 = 1 << 6;

    pub(crate) fn has(self, flag: u8) -> bool {
        self.0 & flag != 0
    }

    pub(crate) fn set(&mut self, flag: u8, on: bool) {
        if on {
            self.0 |= flag;
        } else {
            self.0 &= !flag;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Options {
    pub(crate) flags: Flags,
    pub(crate) octal: bool,
    pub(crate) nest_limit: u32,
    pub(crate) line_terminator: u8,
}

pub(crate) struct Parsed {
    pub(crate) hir: Hir,
    pub(crate) names: Vec<Option<String>>,
}

pub(crate) fn parse(pattern: &str, options: Options) -> Result<Parsed, String> {
    let mut parser = Parser {
        pattern,
        chars: pattern.char_indices().collect(),
        pos: 0,
        flags: options.flags,
        octal: options.octal,
        nest_limit: options.nest_limit,
        term: options.line_terminator,
        depth: 0,
        names: vec![None],
    };
    let hir = match parser.parse_alt() {
        Ok(hir) if parser.peek().is_none() => hir,
        Ok(_) => return Err(parser.error("unopened group")),
        Err(err) => return Err(err),
    };
    Ok(Parsed {
        hir,
        names: parser.names,
    })
}

enum Item {
    Hir(Hir),
    Flags,
}

enum ClassAtom {
    Char(u32),
    Set(Vec<(u32, u32)>),
}

struct Parser<'p> {
    pattern: &'p str,
    chars: Vec<(usize, char)>,
    pos: usize,
    flags: Flags,
    octal: bool,
    nest_limit: u32,
    term: u8,
    depth: u32,
    names: Vec<Option<String>>,
}

fn ascii_class(name: &str) -> Option<Vec<(u32, u32)>> {
    let ranges: &[(u8, u8)] = match name {
        "alnum" => &[(b'0', b'9'), (b'A', b'Z'), (b'a', b'z')],
        "alpha" => &[(b'A', b'Z'), (b'a', b'z')],
        "ascii" => &[(0, 0x7f)],
        "blank" => &[(b'\t', b'\t'), (b' ', b' ')],
        "cntrl" => &[(0, 0x1f), (0x7f, 0x7f)],
        "digit" => &[(b'0', b'9')],
        "graph" => &[(b'!', b'~')],
        "lower" => &[(b'a', b'z')],
        "print" => &[(b' ', b'~')],
        "punct" => &[(b'!', b'/'), (b':', b'@'), (b'[', b'`'), (b'{', b'~')],
        "space" => &[(b'\t', b'\r'), (b' ', b' ')],
        "upper" => &[(b'A', b'Z')],
        "word" => &[(b'0', b'9'), (b'A', b'Z'), (b'_', b'_'), (b'a', b'z')],
        "xdigit" => &[(b'0', b'9'), (b'A', b'F'), (b'a', b'f')],
        _ => return None,
    };
    Some(
        ranges
            .iter()
            .map(|&(a, b)| (u32::from(a), u32::from(b)))
            .collect(),
    )
}

fn is_escapable(c: char) -> bool {
    c.is_ascii() && !c.is_ascii_alphanumeric() && c != '<' && c != '>'
}

fn utf8(c: u32) -> Vec<u8> {
    let mut buf = [0u8; 4];
    char::from_u32(c).map_or_else(Vec::new, |c| c.encode_utf8(&mut buf).as_bytes().to_vec())
}

impl Parser<'_> {
    fn error(&self, msg: &str) -> String {
        self.error_at(self.pos, msg)
    }

    fn error_at(&self, pos: usize, msg: &str) -> String {
        let column = self.chars[..pos.min(self.chars.len())].len();
        format!(
            "regex parse error:\n    {}\n    {}^\nerror: {msg}",
            self.pattern,
            " ".repeat(column)
        )
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).map(|&(_, c)| c)
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).map(|&(_, c)| c)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn rest_starts_with(&self, text: &str) -> bool {
        self.chars
            .get(self.pos)
            .is_some_and(|&(at, _)| self.pattern[at..].starts_with(text))
    }

    fn skip_whitespace(&mut self) {
        if !self.flags.has(Flags::IGNORE_WHITESPACE) {
            return;
        }
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => self.pos += 1,
                Some('#') => {
                    while let Some(c) = self.bump() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    fn enter(&mut self) -> Result<(), String> {
        if self.depth >= self.nest_limit {
            return Err(self.error("exceed the maximum number of nested parentheses/brackets"));
        }
        self.depth += 1;
        Ok(())
    }

    fn parse_alt(&mut self) -> Result<Hir, String> {
        let mut branches = Vec::new();
        loop {
            branches.push(self.parse_concat()?);
            if !self.eat('|') {
                break;
            }
        }
        Ok(Hir::alt(branches))
    }

    fn parse_concat(&mut self) -> Result<Hir, String> {
        let mut items: Vec<Hir> = Vec::new();
        let mut repeatable = false;
        loop {
            self.skip_whitespace();
            let Some(c) = self.peek() else { break };
            match c {
                '|' | ')' => break,
                '*' | '+' | '?' => {
                    self.bump();
                    let (min, max) = match c {
                        '*' => (0, None),
                        '+' => (1, None),
                        _ => (0, Some(1)),
                    };
                    self.repeat(&mut items, repeatable, min, max)?;
                }
                '{' => {
                    let (min, max) = self.counted(repeatable)?;
                    self.repeat(&mut items, repeatable, min, max)?;
                }
                '(' => match self.parse_group()? {
                    Item::Hir(hir) => {
                        items.push(hir);
                        repeatable = true;
                        continue;
                    }
                    Item::Flags => {
                        repeatable = false;
                        continue;
                    }
                },
                _ => {
                    let hir = self.parse_atom()?;
                    items.push(hir);
                }
            }
            repeatable = true;
        }
        Ok(Hir::concat(items))
    }

    fn repeat(
        &mut self,
        items: &mut [Hir],
        repeatable: bool,
        min: u32,
        max: Option<u32>,
    ) -> Result<(), String> {
        let Some(last) = items.last_mut().filter(|_| repeatable) else {
            return Err(self.error("repetition operator missing expression"));
        };
        let lazy = self.eat('?');
        let sub = std::mem::replace(last, Hir::Empty);
        *last = Hir::Repeat {
            min,
            max,
            greedy: lazy == self.flags.has(Flags::SWAP_GREED),
            sub: Box::new(sub),
        };
        Ok(())
    }

    fn decimal(&mut self) -> Result<u32, String> {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(self.error("repetition quantifier expects a valid decimal"));
        }
        let text: String = self.chars[start..self.pos]
            .iter()
            .map(|&(_, c)| c)
            .collect();
        let value = text
            .parse::<u32>()
            .map_err(|_| self.error("repetition quantifier expects a valid decimal"))?;
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
        Ok(value)
    }

    fn counted(&mut self, repeatable: bool) -> Result<(u32, Option<u32>), String> {
        if !repeatable {
            return Err(self.error("repetition operator missing expression"));
        }
        self.bump();
        if self.peek().is_none() {
            return Err(self.error("unclosed counted repetition"));
        }
        let min = self.decimal()?;
        let max = if self.eat(',') {
            while self.peek().is_some_and(char::is_whitespace) {
                self.pos += 1;
            }
            if self.peek() == Some('}') {
                None
            } else {
                Some(self.decimal()?)
            }
        } else {
            Some(min)
        };
        if !self.eat('}') {
            return Err(self.error("unclosed counted repetition"));
        }
        if max.is_some_and(|max| max < min) {
            return Err(self.error("invalid repetition count range, the start must be <= the end"));
        }
        Ok((min, max))
    }

    fn parse_group(&mut self) -> Result<Item, String> {
        self.bump();
        self.enter()?;
        let saved = self.flags;
        let item = if self.eat('?') {
            if self.rest_starts_with("P<") {
                self.pos += 2;
                self.capture_named()?
            } else if self.rest_starts_with("<") {
                self.pos += 1;
                self.capture_named()?
            } else {
                let flags = self.parse_flags()?;
                if self.eat(')') {
                    self.flags = flags;
                    self.depth -= 1;
                    return Ok(Item::Flags);
                }
                self.bump();
                self.flags = flags;
                let inner = self.parse_alt()?;
                self.close()?;
                inner
            }
        } else {
            let index = self.names.len() as u32;
            self.names.push(None);
            let inner = self.parse_alt()?;
            self.close()?;
            Hir::Capture {
                index,
                sub: Box::new(inner),
            }
        };
        self.flags = saved;
        self.depth -= 1;
        Ok(Item::Hir(item))
    }

    fn close(&mut self) -> Result<(), String> {
        if self.eat(')') {
            Ok(())
        } else {
            Err(self.error("unclosed group"))
        }
    }

    fn capture_named(&mut self) -> Result<Hir, String> {
        let mut name = String::new();
        loop {
            match self.bump() {
                None => return Err(self.error("unclosed capture group name")),
                Some('>') => break,
                Some(c) if c == '_' || c == '.' || c == '[' || c == ']' || c.is_alphanumeric() => {
                    if name.is_empty() && c.is_ascii_digit() {
                        return Err(self.error("invalid capture group character"));
                    }
                    name.push(c);
                }
                Some(_) => return Err(self.error("invalid capture group character")),
            }
        }
        if name.is_empty() {
            return Err(self.error("empty capture group name"));
        }
        if self.names.iter().flatten().any(|n| *n == name) {
            return Err(self.error("duplicate capture group name"));
        }
        let index = self.names.len() as u32;
        self.names.push(Some(name));
        let inner = self.parse_alt()?;
        self.close()?;
        Ok(Hir::Capture {
            index,
            sub: Box::new(inner),
        })
    }

    fn parse_flags(&mut self) -> Result<Flags, String> {
        let mut flags = self.flags;
        let mut negate = false;
        let mut seen: Vec<char> = Vec::new();
        let mut dangling = false;
        loop {
            match self.peek() {
                None => return Err(self.error("unclosed group")),
                Some(':' | ')') => break,
                Some('-') => {
                    if negate {
                        return Err(self.error("duplicate flag negation operator"));
                    }
                    negate = true;
                    dangling = true;
                    self.bump();
                }
                Some(c) => {
                    let flag = match c {
                        'i' => Flags::CASE_INSENSITIVE,
                        'm' => Flags::MULTI_LINE,
                        's' => Flags::DOT_MATCHES_NEW_LINE,
                        'U' => Flags::SWAP_GREED,
                        'u' => Flags::UNICODE,
                        'x' => Flags::IGNORE_WHITESPACE,
                        'R' => Flags::CRLF,
                        _ => return Err(self.error("unrecognized flag")),
                    };
                    flags.set(flag, !negate);
                    if seen.contains(&c) {
                        return Err(self.error("duplicate flag"));
                    }
                    seen.push(c);
                    dangling = false;
                    self.bump();
                }
            }
        }
        if dangling {
            return Err(self.error("dangling flag negation operator"));
        }
        if seen.is_empty() && !negate && self.peek() == Some(')') {
            return Err(self.error("repetition operator missing expression"));
        }
        Ok(flags)
    }

    fn parse_atom(&mut self) -> Result<Hir, String> {
        let Some(c) = self.bump() else {
            return Err(self.error("unexpected end of pattern"));
        };
        Ok(match c {
            '.' => self.dot()?,
            '^' => Hir::Look(
                match (
                    self.flags.has(Flags::MULTI_LINE),
                    self.flags.has(Flags::CRLF),
                ) {
                    (false, _) => Look::Start,
                    (true, false) => Look::StartLf,
                    (true, true) => Look::StartCrlf,
                },
            ),
            '$' => Hir::Look(
                match (
                    self.flags.has(Flags::MULTI_LINE),
                    self.flags.has(Flags::CRLF),
                ) {
                    (false, _) => Look::End,
                    (true, false) => Look::EndLf,
                    (true, true) => Look::EndCrlf,
                },
            ),
            '[' => {
                self.pos -= 1;
                let set = self.parse_bracket()?;
                self.class(set)
            }
            '\\' => self.parse_escape()?,
            c => self.literal(u32::from(c), false),
        })
    }

    fn dot(&self) -> Result<Hir, String> {
        let unicode = self.flags.has(Flags::UNICODE);
        let max = if unicode { MAX } else { 0xff };
        let term = u32::from(self.term);
        let ranges = match (
            self.flags.has(Flags::DOT_MATCHES_NEW_LINE),
            self.flags.has(Flags::CRLF),
        ) {
            (true, _) => vec![(0, max)],
            (false, false) if unicode && !self.term.is_ascii() => {
                return Err(self.error_at(self.pos - 1, "invalid line terminator, must be ASCII"));
            }
            (false, false) if term == 0 => vec![(1, max)],
            (false, false) if term == max => vec![(0, max - 1)],
            (false, false) => vec![(0, term - 1), (term + 1, max)],
            (false, true) => vec![(0, 9), (11, 12), (14, max)],
        };
        Ok(self.class(ranges))
    }

    fn class(&self, ranges: Vec<(u32, u32)>) -> Hir {
        if self.flags.has(Flags::UNICODE) {
            Hir::Class(Class::Unicode(ranges))
        } else {
            Hir::Class(Class::Bytes(
                ranges
                    .into_iter()
                    .map(|(a, b)| (a as u8, b.min(0xff) as u8))
                    .collect(),
            ))
        }
    }

    fn literal(&self, c: u32, raw_byte: bool) -> Hir {
        if !self.flags.has(Flags::UNICODE) && (raw_byte || c < 0x80) {
            let byte = c as u8;
            if self.flags.has(Flags::CASE_INSENSITIVE) && byte.is_ascii_alphabetic() {
                let lower = byte.to_ascii_lowercase();
                let upper = byte.to_ascii_uppercase();
                return Hir::Class(Class::Bytes(vec![(upper, upper), (lower, lower)]));
            }
            return Hir::Literal(vec![byte]);
        }
        if self.flags.has(Flags::CASE_INSENSITIVE) {
            let folded = if self.flags.has(Flags::UNICODE) {
                unicode::fold(&[(c, c)])
            } else {
                unicode::fold_ascii(&[(c, c)])
            };
            if folded.len() > 1 || folded.first().is_some_and(|r| r.0 != r.1) {
                return Hir::Class(Class::Unicode(folded));
            }
        }
        Hir::Literal(utf8(c))
    }

    fn parse_escape(&mut self) -> Result<Hir, String> {
        let Some(c) = self.bump() else {
            return Err(
                self.error("incomplete escape sequence, reached end of pattern prematurely")
            );
        };
        let unicode = self.flags.has(Flags::UNICODE);
        Ok(match c {
            'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'p' | 'P' => {
                self.pos -= 1;
                let set = self.escape_set()?;
                self.class(set)
            }
            'b' => {
                if let Some(look) = self.special_boundary(unicode)? {
                    Hir::Look(look)
                } else {
                    Hir::Look(Look::Word { unicode })
                }
            }
            'B' => Hir::Look(Look::NotWord { unicode }),
            'A' => Hir::Look(Look::Start),
            'z' => Hir::Look(Look::End),
            '<' => Hir::Look(Look::WordStart { unicode }),
            '>' => Hir::Look(Look::WordEnd { unicode }),
            _ => {
                self.pos -= 2;
                let (value, raw) = self.escape_literal(false)?;
                self.literal(value, raw)
            }
        })
    }

    fn special_boundary(&mut self, unicode: bool) -> Result<Option<Look>, String> {
        if self.peek() != Some('{') {
            return Ok(None);
        }
        let mut end = self.pos + 1;
        while self
            .chars
            .get(end)
            .is_some_and(|&(_, c)| c.is_ascii_alphabetic() || c == '-')
        {
            end += 1;
        }
        if end == self.pos + 1 || self.chars.get(end).map(|&(_, c)| c) != Some('}') {
            return Ok(None);
        }
        let name: String = self.chars[self.pos + 1..end]
            .iter()
            .map(|&(_, c)| c)
            .collect();
        let look = match name.as_str() {
            "start" => Look::WordStart { unicode },
            "end" => Look::WordEnd { unicode },
            "start-half" => Look::WordStartHalf { unicode },
            "end-half" => Look::WordEndHalf { unicode },
            _ => {
                return Err(self.error(
                    "unrecognized special word boundary assertion, valid choices are: start, end, start-half or end-half",
                ));
            }
        };
        self.pos = end + 1;
        Ok(Some(look))
    }

    fn escape_literal(&mut self, in_class: bool) -> Result<(u32, bool), String> {
        self.bump();
        let Some(c) = self.bump() else {
            return Err(
                self.error("incomplete escape sequence, reached end of pattern prematurely")
            );
        };
        let value = match c {
            'a' => 7,
            'f' => 0x0c,
            't' => 9,
            'n' => 10,
            'r' => 13,
            'v' => 0x0b,
            'x' => return self.hex(2),
            'u' => return self.hex(4),
            'U' => return self.hex(8),
            '0'..='7' if self.octal => {
                let mut value = c.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    match self.peek().and_then(|d| d.to_digit(8)) {
                        Some(d) => {
                            value = value * 8 + d;
                            self.bump();
                        }
                        None => break,
                    }
                }
                if char::from_u32(value).is_none() {
                    return Err(self.error("octal literal is not a Unicode scalar value"));
                }
                value
            }
            '0'..='9' => return Err(self.error("backreferences are not supported")),
            ' ' => 32,
            c if is_escapable(c) => u32::from(c),
            _ if in_class => {
                return Err(self.error("invalid escape sequence found in character class"));
            }
            _ => return Err(self.error("unrecognized escape sequence")),
        };
        Ok((value, false))
    }

    fn hex(&mut self, digits: usize) -> Result<(u32, bool), String> {
        let braced = self.eat('{');
        let mut value: u32 = 0;
        let mut count = 0;
        loop {
            match self.peek() {
                Some('}') if braced => {
                    self.bump();
                    break;
                }
                None => {
                    return Err(self.error(if braced {
                        "unclosed hexadecimal literal"
                    } else {
                        "incomplete escape sequence, reached end of pattern prematurely"
                    }));
                }
                Some(c) => {
                    let Some(d) = c.to_digit(16) else {
                        return Err(self.error("invalid hexadecimal digit"));
                    };
                    if count >= 8 {
                        return Err(self.error("hexadecimal literal is not a Unicode scalar value"));
                    }
                    value = value * 16 + d;
                    count += 1;
                    self.bump();
                    if !braced && count == digits {
                        break;
                    }
                }
            }
        }
        if braced && count == 0 {
            return Err(self.error("hexadecimal literal empty"));
        }
        if !self.flags.has(Flags::UNICODE) && !braced && digits == 2 && value <= 0xff {
            return Ok((value, true));
        }
        if char::from_u32(value).is_none() {
            return Err(self.error("hexadecimal literal is not a Unicode scalar value"));
        }
        Ok((value, false))
    }

    fn escape_set(&mut self) -> Result<Vec<(u32, u32)>, String> {
        let c = self.bump().unwrap_or('d');
        let unicode = self.flags.has(Flags::UNICODE);
        let max = if unicode { MAX } else { 0xff };
        let (set, negated) = match c {
            'd' | 'D' => (
                if unicode {
                    unicode::digit().to_vec()
                } else {
                    vec![(0x30, 0x39)]
                },
                c == 'D',
            ),
            's' | 'S' => (
                if unicode {
                    unicode::space().to_vec()
                } else {
                    vec![(9, 13), (32, 32)]
                },
                c == 'S',
            ),
            'w' | 'W' => (
                if unicode {
                    unicode::word().to_vec()
                } else {
                    ascii_class("word").unwrap_or_default()
                },
                c == 'W',
            ),
            _ => {
                if !unicode {
                    return Err(self.error("Unicode not allowed here"));
                }
                let name = if self.eat('{') {
                    let mut name = String::new();
                    loop {
                        match self.bump() {
                            None => return Err(self.error("unclosed Unicode class")),
                            Some('}') => break,
                            Some(ch) => name.push(ch),
                        }
                    }
                    name
                } else {
                    match self.bump() {
                        None => {
                            return Err(self.error(
                                "incomplete escape sequence, reached end of pattern prematurely",
                            ));
                        }
                        Some(ch) => ch.to_string(),
                    }
                };
                let Some(mut set) = unicode::property(&name) else {
                    return Err(self.error("Unicode property not found"));
                };
                if self.flags.has(Flags::CASE_INSENSITIVE) {
                    set = unicode::fold(&set);
                }
                (set, c == 'P')
            }
        };
        Ok(if negated {
            unicode::negate(&set, max)
        } else {
            set
        })
    }

    fn parse_bracket(&mut self) -> Result<Vec<(u32, u32)>, String> {
        self.bump();
        self.enter()?;
        let max = if self.flags.has(Flags::UNICODE) {
            MAX
        } else {
            0xff
        };
        let negated = self.eat('^');
        let mut set = self.class_union(true)?;
        loop {
            self.skip_whitespace();
            if self.eat(']') {
                break;
            }
            let op = if self.rest_starts_with("&&") {
                0
            } else if self.rest_starts_with("--") {
                1
            } else if self.rest_starts_with("~~") {
                2
            } else {
                return Err(self.error("unclosed character class"));
            };
            self.pos += 2;
            let rhs = self.class_union(false)?;
            set = match op {
                0 => unicode::intersect(&set, &rhs),
                1 => unicode::subtract(&set, &rhs, max),
                _ => unicode::symmetric_difference(&set, &rhs, max),
            };
        }
        if self.flags.has(Flags::CASE_INSENSITIVE) {
            set = if self.flags.has(Flags::UNICODE) {
                unicode::fold(&set)
            } else {
                unicode::fold_ascii(&set)
            };
        }
        self.depth -= 1;
        Ok(if negated {
            unicode::negate(&set, max)
        } else {
            set
        })
    }

    fn class_union(&mut self, first: bool) -> Result<Vec<(u32, u32)>, String> {
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        let mut start = first;
        loop {
            self.skip_whitespace();
            let Some(c) = self.peek() else {
                return Err(self.error("unclosed character class"));
            };
            if !start
                && (c == ']'
                    || self.rest_starts_with("&&")
                    || self.rest_starts_with("~~")
                    || (self.rest_starts_with("--") && !ranges.is_empty()))
            {
                return Ok(unicode::normalize_ranges(ranges));
            }
            if start && (self.rest_starts_with("&&") || self.rest_starts_with("~~")) {
                return Ok(ranges);
            }
            start = false;
            match self.class_atom()? {
                ClassAtom::Set(set) => ranges.extend(set),
                ClassAtom::Char(lo) => {
                    self.skip_whitespace();
                    if self.peek() == Some('-')
                        && self.peek_at(1).is_some_and(|n| n != ']')
                        && !self.rest_starts_with("--")
                    {
                        self.bump();
                        self.skip_whitespace();
                        let ClassAtom::Char(hi) = self.class_atom()? else {
                            return Err(self.error("invalid range boundary, must be a literal"));
                        };
                        if hi < lo {
                            return Err(self.error(
                                "invalid character class range, the start must be <= the end",
                            ));
                        }
                        ranges.push((lo, hi));
                    } else {
                        ranges.push((lo, lo));
                    }
                }
            }
        }
    }

    fn class_atom(&mut self) -> Result<ClassAtom, String> {
        match self.peek() {
            Some('[') => {
                if self.rest_starts_with("[:") {
                    let rest = &self.pattern[self.chars[self.pos].0 + 2..];
                    if let Some(end) = rest.find(":]") {
                        let name = &rest[..end];
                        let (negated, name) = match name.strip_prefix('^') {
                            Some(n) => (true, n),
                            None => (false, name),
                        };
                        if let Some(set) = ascii_class(name) {
                            self.pos += rest[..end + 2].chars().count() + 2;
                            let max = if self.flags.has(Flags::UNICODE) {
                                MAX
                            } else {
                                0xff
                            };
                            return Ok(ClassAtom::Set(if negated {
                                unicode::negate(&set, max)
                            } else {
                                set
                            }));
                        }
                    }
                }
                Ok(ClassAtom::Set(self.parse_bracket()?))
            }
            Some('\\') => {
                if let Some('d' | 'D' | 's' | 'S' | 'w' | 'W' | 'p' | 'P') = self.peek_at(1) {
                    self.bump();
                    return Ok(ClassAtom::Set(self.escape_set()?));
                }
                let (value, raw) = self.escape_literal(true)?;
                self.class_char(value, raw)
            }
            Some(c) => {
                self.bump();
                self.class_char(u32::from(c), false)
            }
            None => Err(self.error("unclosed character class")),
        }
    }

    fn class_char(&self, value: u32, raw: bool) -> Result<ClassAtom, String> {
        if !self.flags.has(Flags::UNICODE) && !raw && value >= 0x80 {
            return Err(self.error("Unicode not allowed here"));
        }
        Ok(ClassAtom::Char(value))
    }
}
