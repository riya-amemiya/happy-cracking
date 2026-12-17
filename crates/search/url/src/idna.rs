use std::borrow::Cow;

use hc_ucd::{
    BIDI_AL, BIDI_AN, BIDI_BN, BIDI_CS, BIDI_EN, BIDI_ES, BIDI_ET, BIDI_L, BIDI_NSM, BIDI_ON,
    BIDI_R, GT_M, Idna, JT_D, JT_L, JT_R, JT_T,
};

use crate::punycode;

const PREFIX: &str = "xn--";

const fn mask(classes: &[u8]) -> u32 {
    let mut bits = 0;
    let mut i = 0;
    while i < classes.len() {
        bits |= 1 << classes[i];
        i += 1;
    }
    bits
}

const RIGHT_TO_LEFT: u32 = mask(&[BIDI_R, BIDI_AL, BIDI_AN]);
const NEUTRAL: u32 = mask(&[
    BIDI_EN, BIDI_ES, BIDI_CS, BIDI_ET, BIDI_ON, BIDI_BN, BIDI_NSM,
]);
const IN_RIGHT: u32 = NEUTRAL | RIGHT_TO_LEFT;
const IN_LEFT: u32 = NEUTRAL | mask(&[BIDI_L]);
const END_RIGHT: u32 = mask(&[BIDI_R, BIDI_AL, BIDI_EN, BIDI_AN]);
const END_LEFT: u32 = mask(&[BIDI_L, BIDI_EN]);
const BOTH_NUMBERS: u32 = mask(&[BIDI_EN, BIDI_AN]);

const FIRST_MARK: char = '\u{300}';

pub(crate) fn to_ascii(domain: &str, out: &mut String) -> bool {
    if !domain.is_ascii() {
        return process(domain, out);
    }
    let start = out.len();
    out.push_str(domain);
    out[start..].make_ascii_lowercase();
    let lowered = &out[start..];
    if !lowered
        .as_bytes()
        .split(|&byte| byte == b'.')
        .any(|label| label.starts_with(PREFIX.as_bytes()))
    {
        return true;
    }
    let mut right_to_left = false;
    for rest in labels(lowered).filter_map(|label| label.strip_prefix(PREFIX)) {
        let Some(label) = decoded(rest) else {
            return false;
        };
        right_to_left |= reads_right_to_left(&label);
    }
    !right_to_left || ordered(lowered)
}

fn process(domain: &str, out: &mut String) -> bool {
    let mapped = mapped(domain);
    let normal = if hc_ucd::is_nfc(&mapped) {
        mapped
    } else {
        Cow::Owned(hc_ucd::nfc(&mapped))
    };
    let mut right_to_left = false;
    for (i, label) in labels(&normal).enumerate() {
        if i > 0 {
            out.push('.');
        }
        if let Some(rest) = label.strip_prefix(PREFIX) {
            let Some(decoded) = decoded(rest) else {
                return false;
            };
            right_to_left |= reads_right_to_left(&decoded);
            out.push_str(label);
        } else if label.is_ascii() {
            out.push_str(label);
        } else {
            if !valid(label) {
                return false;
            }
            right_to_left |= reads_right_to_left(label);
            out.push_str(PREFIX);
            if punycode::encode(label, out).is_none() {
                return false;
            }
        }
    }
    !right_to_left || ordered(&normal)
}

fn labels(domain: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(domain);
    std::iter::from_fn(move || {
        let text = rest?;
        let at = text.bytes().position(|byte| byte == b'.');
        rest = at.map(|at| &text[at + 1..]);
        Some(at.map_or(text, |at| &text[..at]))
    })
}

fn mapped(domain: &str) -> Cow<'_, str> {
    let Some(at) = domain.char_indices().find_map(|(at, c)| {
        matches!(hc_ucd::idna(u32::from(c)), Idna::Ignored | Idna::Mapped(_)).then_some(at)
    }) else {
        return Cow::Borrowed(domain);
    };
    let mut mapped = String::with_capacity(domain.len());
    mapped.push_str(&domain[..at]);
    for c in domain[at..].chars() {
        match hc_ucd::idna(u32::from(c)) {
            Idna::Ignored => {}
            Idna::Mapped(to) => mapped.extend(to.iter().copied().filter_map(char::from_u32)),
            Idna::Valid | Idna::Deviation | Idna::Disallowed => mapped.push(c),
        }
    }
    Cow::Owned(mapped)
}

fn decoded(rest: &str) -> Option<String> {
    punycode::decode(rest.as_bytes()).filter(|label| {
        !label.is_ascii() && !label.starts_with(PREFIX) && valid(label) && hc_ucd::is_nfc(label)
    })
}

fn valid(label: &str) -> bool {
    label.chars().next().is_none_or(|c| !mark(c))
        && label.char_indices().all(|(at, c)| match c {
            '\u{200c}' => {
                virama(&label[..at])
                    || (joins(label[..at].chars().rev(), JT_L)
                        && joins(label[at + c.len_utf8()..].chars(), JT_R))
            }
            '\u{200d}' => virama(&label[..at]),
            c => matches!(hc_ucd::idna(u32::from(c)), Idna::Valid | Idna::Deviation),
        })
}

pub(crate) fn mark(c: char) -> bool {
    c >= FIRST_MARK
        && !(may_read_right_to_left(c) && RIGHT_TO_LEFT & 1 << class(c) != 0)
        && hc_ucd::gentype(hc_ucd::general_category(u32::from(c))) == GT_M
}

fn virama(before: &str) -> bool {
    before
        .chars()
        .next_back()
        .is_some_and(|c| hc_ucd::is_virama(u32::from(c)))
}

fn joins(mut side: impl Iterator<Item = char>, toward: u8) -> bool {
    side.find_map(|c| {
        let kind = hc_ucd::joining_type(u32::from(c));
        (kind != JT_T).then_some(kind == toward || kind == JT_D)
    })
    .unwrap_or(false)
}

pub(crate) fn may_read_right_to_left(c: char) -> bool {
    matches!(
        u32::from(c),
        0x590..=0x8ff | 0x200f | 0xfb1d..=0xfeff | 0x10800..=0x10fff | 0x1e800..=0x1efff
    )
}

fn reads_right_to_left(label: &str) -> bool {
    label
        .chars()
        .any(|c| may_read_right_to_left(c) && RIGHT_TO_LEFT & 1 << class(c) != 0)
}

fn ordered(domain: &str) -> bool {
    labels(domain).all(|label| match label.strip_prefix(PREFIX) {
        Some(rest) => {
            punycode::decode(rest.as_bytes()).is_some_and(|label| Classes::of(&label).ordered())
        }
        None => Classes::of(label).ordered(),
    })
}

pub(crate) fn class(c: char) -> u8 {
    match c {
        'a'..='z' => BIDI_L,
        '0'..='9' => BIDI_EN,
        '-' => BIDI_ES,
        '\u{5c8}'..='\u{5ff}' => BIDI_R,
        '\u{61b}'..='\u{64a}' | '\u{671}'..='\u{6d5}' => BIDI_AL,
        c => hc_ucd::bidi_class(u32::from(c)),
    }
}

struct Classes {
    seen: u32,
    first: u8,
    last: u8,
}

impl Classes {
    fn of(label: &str) -> Self {
        let mut classes = label.chars().map(class);
        let first = classes.next().unwrap_or(BIDI_L);
        classes.fold(
            Self {
                seen: 1 << first,
                first,
                last: first,
            },
            |all, class| Self {
                seen: all.seen | 1 << class,
                first,
                last: if class == BIDI_NSM { all.last } else { class },
            },
        )
    }

    fn ordered(&self) -> bool {
        match self.first {
            BIDI_R | BIDI_AL => {
                self.seen & !IN_RIGHT == 0
                    && END_RIGHT & 1 << self.last != 0
                    && self.seen & BOTH_NUMBERS != BOTH_NUMBERS
            }
            BIDI_L => self.seen & !IN_LEFT == 0 && END_LEFT & 1 << self.last != 0,
            _ => false,
        }
    }
}
