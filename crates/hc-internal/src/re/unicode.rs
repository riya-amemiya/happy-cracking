use std::sync::OnceLock;

use crate::pcre::charset::{CaseMode, CharSet};
use crate::pcre::ucd::{self, PropKind};

pub(crate) const MAX: u32 = 0x10_ffff;

const FOLD: CaseMode = CaseMode {
    unicode: true,
    restrict: false,
    turkish: false,
    max: MAX,
};

const GENERAL_CATEGORY_ALIASES: &[(&str, &str)] = &[
    ("casedletter", "lamp"),
    ("closepunctuation", "pe"),
    ("connectorpunctuation", "pc"),
    ("control", "cc"),
    ("currencysymbol", "sc"),
    ("dashpunctuation", "pd"),
    ("decimalnumber", "nd"),
    ("enclosingmark", "me"),
    ("finalpunctuation", "pf"),
    ("format", "cf"),
    ("initialpunctuation", "pi"),
    ("lc", "lamp"),
    ("letter", "l"),
    ("letternumber", "nl"),
    ("lineseparator", "zl"),
    ("lowercaseletter", "ll"),
    ("mark", "m"),
    ("mathsymbol", "sm"),
    ("modifierletter", "lm"),
    ("modifiersymbol", "sk"),
    ("nonspacingmark", "mn"),
    ("number", "n"),
    ("openpunctuation", "ps"),
    ("other", "c"),
    ("otherletter", "lo"),
    ("othernumber", "no"),
    ("otherpunctuation", "po"),
    ("othersymbol", "so"),
    ("paragraphseparator", "zp"),
    ("privateuse", "co"),
    ("punctuation", "p"),
    ("separator", "z"),
    ("spaceseparator", "zs"),
    ("spacingmark", "mc"),
    ("surrogate", "cs"),
    ("symbol", "s"),
    ("titlecaseletter", "lt"),
    ("unassigned", "cn"),
    ("uppercaseletter", "lu"),
];

fn named(name: &str) -> Vec<(u32, u32)> {
    match ucd::lookup_property_name(name.as_bytes()) {
        Some((kind, value)) => ucd::property_ranges(kind, value),
        None => Vec::new(),
    }
}

fn union(parts: &[Vec<(u32, u32)>]) -> Vec<(u32, u32)> {
    CharSet::from_ranges(parts.concat()).ranges().to_vec()
}

pub(crate) fn digit() -> &'static [(u32, u32)] {
    static SET: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    SET.get_or_init(|| named("nd"))
}

pub(crate) fn space() -> &'static [(u32, u32)] {
    static SET: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    SET.get_or_init(|| named("whitespace"))
}

pub(crate) fn word() -> &'static [(u32, u32)] {
    static SET: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    SET.get_or_init(|| {
        union(&[
            named("alphabetic"),
            named("m"),
            named("nd"),
            named("pc"),
            named("joincontrol"),
        ])
    })
}

pub(crate) fn is_word_char(c: u32) -> bool {
    if c < 0x80 {
        return (c as u8).is_ascii_alphanumeric() || c == u32::from(b'_');
    }
    let set = word();
    let idx = set.partition_point(|r| r.1 < c);
    set.get(idx).is_some_and(|r| r.0 <= c)
}

fn normalize(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn general_category(name: &str) -> Option<Vec<(u32, u32)>> {
    let name = GENERAL_CATEGORY_ALIASES
        .iter()
        .find(|(long, _)| *long == name)
        .map_or(name, |(_, short)| short);
    match ucd::lookup_property_name(name.as_bytes()) {
        Some((kind @ (PropKind::Gc | PropKind::Pc | PropKind::Lamp), value)) => {
            Some(ucd::property_ranges(kind, value))
        }
        _ => None,
    }
}

fn script(name: &str, extensions: bool) -> Option<Vec<(u32, u32)>> {
    match ucd::lookup_property_name(name.as_bytes()) {
        Some((PropKind::Sc | PropKind::Scx, value)) => Some(ucd::property_ranges(
            if extensions {
                PropKind::Scx
            } else {
                PropKind::Sc
            },
            value,
        )),
        _ => None,
    }
}

fn bare(name: &str) -> Option<Vec<(u32, u32)>> {
    match name {
        "any" => return Some(vec![(0, MAX)]),
        "assigned" => {
            let unassigned = CharSet::from_ranges(named("cn"));
            return Some(unassigned.negate(MAX).ranges().to_vec());
        }
        "ascii" => return Some(vec![(0, 0x7f)]),
        _ => {}
    }
    if let Some(set) = general_category(name) {
        return Some(set);
    }
    if let Some(set) = script(name, true) {
        return Some(set);
    }
    match ucd::lookup_property_name(name.as_bytes()) {
        Some((PropKind::Bool, value)) => Some(ucd::property_ranges(PropKind::Bool, value)),
        _ => None,
    }
}

pub(crate) fn property(text: &str) -> Option<Vec<(u32, u32)>> {
    let (key, value, negated) = if let Some((k, v)) = text.split_once("!=") {
        (Some(k), v, true)
    } else if let Some((k, v)) = text.split_once(['=', ':']) {
        (Some(k), v, false)
    } else {
        (None, text, false)
    };
    let value = normalize(value);
    let set = match key.map(normalize).as_deref() {
        None => bare(&value)?,
        Some("gc" | "generalcategory") => general_category(&value)?,
        Some("sc" | "script") => script(&value, false)?,
        Some("scx" | "scriptextensions") => script(&value, true)?,
        Some(_) => return None,
    };
    Some(if negated {
        CharSet::from_ranges(set).negate(MAX).ranges().to_vec()
    } else {
        set
    })
}

pub(crate) fn fold(ranges: &[(u32, u32)]) -> Vec<(u32, u32)> {
    CharSet::from_ranges(ranges.to_vec())
        .case_closure(FOLD)
        .ranges()
        .to_vec()
}

pub(crate) fn fold_ascii(ranges: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = ranges.to_vec();
    for &(lo, hi) in ranges {
        let (a, b) = (lo.max(u32::from(b'a')), hi.min(u32::from(b'z')));
        if a <= b {
            out.push((a - 32, b - 32));
        }
        let (a, b) = (lo.max(u32::from(b'A')), hi.min(u32::from(b'Z')));
        if a <= b {
            out.push((a + 32, b + 32));
        }
    }
    normalize_ranges(out)
}

pub(crate) fn normalize_ranges(ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    CharSet::from_ranges(ranges).ranges().to_vec()
}

pub(crate) fn negate(ranges: &[(u32, u32)], max: u32) -> Vec<(u32, u32)> {
    CharSet::from_ranges(ranges.to_vec())
        .negate(max)
        .ranges()
        .to_vec()
}

pub(crate) fn intersect(a: &[(u32, u32)], b: &[(u32, u32)]) -> Vec<(u32, u32)> {
    CharSet::from_ranges(a.to_vec())
        .intersect(&CharSet::from_ranges(b.to_vec()))
        .ranges()
        .to_vec()
}

pub(crate) fn subtract(a: &[(u32, u32)], b: &[(u32, u32)], max: u32) -> Vec<(u32, u32)> {
    CharSet::from_ranges(a.to_vec())
        .subtract(&CharSet::from_ranges(b.to_vec()), max)
        .ranges()
        .to_vec()
}

pub(crate) fn symmetric_difference(
    a: &[(u32, u32)],
    b: &[(u32, u32)],
    max: u32,
) -> Vec<(u32, u32)> {
    CharSet::from_ranges(a.to_vec())
        .xor(&CharSet::from_ranges(b.to_vec()), max)
        .ranges()
        .to_vec()
}
