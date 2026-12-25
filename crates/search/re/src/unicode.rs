use std::sync::OnceLock;

use runicode::charset::{CaseMode, CharSet};
use runicode::{self as ucd, PropKind};

use super::tables::{self, Value};

pub(crate) const MAX: u32 = 0x10_ffff;

const FOLD: CaseMode = CaseMode {
    unicode: true,
    restrict: false,
    turkish: false,
    max: MAX,
};

const GENERAL_CATEGORY_ALIASES: &[(&str, &str)] = &[
    ("casedletter", "lc"),
    ("closepunctuation", "pe"),
    ("cntrl", "cc"),
    ("combiningmark", "m"),
    ("connectorpunctuation", "pc"),
    ("control", "cc"),
    ("currencysymbol", "sc"),
    ("dashpunctuation", "pd"),
    ("decimalnumber", "nd"),
    ("digit", "nd"),
    ("enclosingmark", "me"),
    ("finalpunctuation", "pf"),
    ("format", "cf"),
    ("initialpunctuation", "pi"),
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
    ("punct", "p"),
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
    let bytes = text.as_bytes();
    let prefixed = bytes.len() >= 2 && bytes[..2].eq_ignore_ascii_case(b"is");
    let mut name: String = bytes[if prefixed { 2 } else { 0 }..]
        .iter()
        .filter(|b| b.is_ascii() && !matches!(b, b' ' | b'_' | b'-'))
        .map(|b| char::from(b.to_ascii_lowercase()))
        .collect();
    if prefixed && name == "c" {
        name.insert_str(0, "is");
    }
    name
}

fn pairs(ranges: &[u32]) -> Vec<(u32, u32)> {
    ranges
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[first, last]| (first, last))
        .collect()
}

fn valued(table: &[Value], name: &str) -> Option<Vec<(u32, u32)>> {
    table
        .iter()
        .find(|value| value.names.contains(&name))
        .map(|value| pairs(value.ranges))
}

fn age(name: &str) -> Option<Vec<(u32, u32)>> {
    let last = tables::AGE
        .iter()
        .position(|value| value.names.contains(&name))?;
    let parts: Vec<_> = tables::AGE[..=last]
        .iter()
        .map(|value| pairs(value.ranges))
        .collect();
    Some(union(&parts))
}

fn general_category(name: &str) -> Option<Vec<(u32, u32)>> {
    match name {
        "any" => return Some(vec![(0, MAX)]),
        "assigned" => return Some(negate(&named("cn"), MAX)),
        "ascii" => return Some(vec![(0, 0x7f)]),
        _ => {}
    }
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

fn script_value(name: &str) -> Option<u16> {
    match ucd::lookup_property_name(name.as_bytes()) {
        Some((PropKind::Sc | PropKind::Scx, value)) => Some(value),
        _ => None,
    }
}

fn script(name: &str) -> Option<Vec<(u32, u32)>> {
    script_value(name).map(|value| ucd::property_ranges(PropKind::Sc, value))
}

fn script_extensions(name: &str) -> Option<Vec<(u32, u32)>> {
    let value = script_value(name)?;
    let mut set = ucd::property_ranges(PropKind::Scx, value);
    if [script_value("zyyy"), script_value("zinh")].contains(&Some(value)) {
        let listed = |c: u32| {
            let list = ucd::script_extensions(c);
            list.is_empty() || list.iter().any(|&s| u16::from(s) == value)
        };
        let mut kept = Vec::new();
        for (lo, hi) in set {
            let mut c = lo;
            while c <= hi {
                if listed(c) {
                    let first = c;
                    while c < hi && listed(c + 1) {
                        c += 1;
                    }
                    kept.push((first, c));
                }
                c += 1;
            }
        }
        set = kept;
    }
    Some(set)
}

fn binary(name: &str) -> Option<Vec<(u32, u32)>> {
    if let Some(set) = valued(tables::BINARY, name) {
        return Some(set);
    }
    match ucd::lookup_property_name(name.as_bytes()) {
        Some((PropKind::Bool, value)) => Some(ucd::property_ranges(PropKind::Bool, value)),
        _ => None,
    }
}

fn by_value(key: &str, value: &str) -> Option<Vec<(u32, u32)>> {
    match key {
        "gc" | "generalcategory" => general_category(value),
        "sc" | "script" => script(value),
        "scx" | "scriptextensions" => script_extensions(value),
        "age" => age(value),
        "gcb" | "graphemeclusterbreak" => valued(tables::GRAPHEME_CLUSTER_BREAK, value),
        "sb" | "sentencebreak" => valued(tables::SENTENCE_BREAK, value),
        "wb" | "wordbreak" => valued(tables::WORD_BREAK, value),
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
    let set = match key {
        None => general_category(&value)
            .or_else(|| script(&value))
            .or_else(|| binary(&value))?,
        Some(key) => by_value(&normalize(key), &value)?,
    };
    Some(if negated { negate(&set, MAX) } else { set })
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
