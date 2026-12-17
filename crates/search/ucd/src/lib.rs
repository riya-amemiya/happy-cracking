//! Unicode 17.0.0 data for the regex engines of happy-cracking: general
//! categories, scripts and script extensions, binary properties, grapheme
//! breaks, and case folding, with the property names that PCRE2 takes. The
//! [`charset`] module holds sets of code point ranges built from them.

pub mod charset;
mod tables;
#[cfg(test)]
mod tests;

use tables as t;
pub use tables::{
    SCRIPT_BOPOMOFO, SCRIPT_COMMON, SCRIPT_COUNT, SCRIPT_HAN, SCRIPT_HANGUL, SCRIPT_HIRAGANA,
    SCRIPT_INHERITED, SCRIPT_KATAKANA, SCRIPT_UNKNOWN,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PropKind {
    Sc,
    Scx,
    Pc,
    Gc,
    Bidi,
    Bool,
    Any,
    Lamp,
    Alnum,
    PxSpace,
    Space,
    Ucnc,
    Word,
    PxGraph,
    PxPrint,
    PxPunct,
    PxXdigit,
}

pub const CC: u8 = 0;
pub const CF: u8 = 1;
pub const CN: u8 = 2;
pub const LL: u8 = 5;
pub const LT: u8 = 8;
pub const LU: u8 = 9;
pub const MN: u8 = 12;
pub const ND: u8 = 13;
pub const PC: u8 = 16;
pub const ZL: u8 = 27;
pub const ZP: u8 = 28;

pub const GB_CR: u8 = 0;
pub const GB_LF: u8 = 1;
pub const GB_CONTROL: u8 = 2;
pub const GB_EXTEND: u8 = 3;
pub const GB_PREPEND: u8 = 4;
pub const GB_SPACING_MARK: u8 = 5;
pub const GB_L: u8 = 6;
pub const GB_V: u8 = 7;
pub const GB_T: u8 = 8;
pub const GB_LV: u8 = 9;
pub const GB_LVT: u8 = 10;
pub const GB_RI: u8 = 11;
pub const GB_OTHER: u8 = 12;
pub const GB_ZWJ: u8 = 13;
pub const GB_EXT_PICT: u8 = 14;

const fn gb_bit(v: u8) -> u32 {
    1u32 << v
}

const GB_ESZ: u32 = gb_bit(GB_EXTEND) | gb_bit(GB_SPACING_MARK) | gb_bit(GB_ZWJ);

pub static GB_TABLE: [u32; 15] = [
    gb_bit(GB_LF),
    0,
    0,
    GB_ESZ,
    GB_ESZ
        | gb_bit(GB_PREPEND)
        | gb_bit(GB_L)
        | gb_bit(GB_V)
        | gb_bit(GB_T)
        | gb_bit(GB_LV)
        | gb_bit(GB_LVT)
        | gb_bit(GB_OTHER)
        | gb_bit(GB_RI),
    GB_ESZ,
    GB_ESZ | gb_bit(GB_L) | gb_bit(GB_V) | gb_bit(GB_LV) | gb_bit(GB_LVT),
    GB_ESZ | gb_bit(GB_V) | gb_bit(GB_T),
    GB_ESZ | gb_bit(GB_T),
    GB_ESZ | gb_bit(GB_V) | gb_bit(GB_T),
    GB_ESZ | gb_bit(GB_T),
    gb_bit(GB_RI),
    GB_ESZ,
    GB_ESZ | gb_bit(GB_EXT_PICT),
    GB_ESZ,
];

pub const MAX_UNICODE: u32 = 0x10_ffff;

fn lookup<T: Copy>(table: &[(u32, u32, T)], c: u32) -> Option<T> {
    let idx = table.partition_point(|r| r.1 < c);
    match table.get(idx) {
        Some(r) if r.0 <= c => Some(r.2),
        _ => None,
    }
}

#[must_use]
pub fn general_category(c: u32) -> u8 {
    lookup(t::GENERAL_CATEGORY, c).unwrap_or(CN)
}

#[must_use]
pub fn gentype(category: u8) -> u8 {
    match category {
        0..=4 => 0,
        5..=9 => 1,
        10..=12 => 2,
        13..=15 => 3,
        16..=22 => 4,
        23..=26 => 5,
        _ => 6,
    }
}

pub const GT_C: u8 = 0;
pub const GT_L: u8 = 1;
pub const GT_M: u8 = 2;
pub const GT_N: u8 = 3;
pub const GT_P: u8 = 4;
pub const GT_S: u8 = 5;
pub const GT_Z: u8 = 6;

#[must_use]
pub fn script(c: u32) -> u8 {
    lookup(t::SCRIPT, c).unwrap_or(t::SCRIPT_UNKNOWN)
}

#[must_use]
pub fn script_extensions(c: u32) -> &'static [u8] {
    match lookup(t::SCRIPT_EXTENSIONS, c) {
        Some(i) => t::SCRIPT_EXTENSION_LISTS[usize::from(i)],
        None => &[],
    }
}

#[must_use]
pub fn grapheme_break(c: u32) -> u8 {
    lookup(t::GRAPHEME_BREAK, c).unwrap_or(GB_OTHER)
}

pub const BIDI_AL: u8 = 0;
pub const BIDI_AN: u8 = 1;
pub const BIDI_B: u8 = 2;
pub const BIDI_BN: u8 = 3;
pub const BIDI_CS: u8 = 4;
pub const BIDI_EN: u8 = 5;
pub const BIDI_ES: u8 = 6;
pub const BIDI_ET: u8 = 7;
pub const BIDI_FSI: u8 = 8;
pub const BIDI_L: u8 = 9;
pub const BIDI_LRE: u8 = 10;
pub const BIDI_LRI: u8 = 11;
pub const BIDI_LRO: u8 = 12;
pub const BIDI_NSM: u8 = 13;
pub const BIDI_ON: u8 = 14;
pub const BIDI_PDF: u8 = 15;
pub const BIDI_PDI: u8 = 16;
pub const BIDI_R: u8 = 17;
pub const BIDI_RLE: u8 = 18;
pub const BIDI_RLI: u8 = 19;
pub const BIDI_RLO: u8 = 20;
pub const BIDI_S: u8 = 21;
pub const BIDI_WS: u8 = 22;

#[must_use]
pub fn bidi_class(c: u32) -> u8 {
    lookup(t::BIDI_CLASS, c).unwrap_or(BIDI_L)
}

pub const JT_U: u8 = 0;
pub const JT_C: u8 = 1;
pub const JT_D: u8 = 2;
pub const JT_L: u8 = 3;
pub const JT_R: u8 = 4;
pub const JT_T: u8 = 5;

#[must_use]
pub fn joining_type(c: u32) -> u8 {
    lookup(t::JOINING_TYPE, c).unwrap_or(JT_U)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Idna {
    Valid,
    Ignored,
    Disallowed,
    Deviation,
    Mapped(&'static [u32]),
}

const IDNA_VALID: u16 = 0;
const IDNA_IGNORED: u16 = 1;
const IDNA_DISALLOWED: u16 = 2;
const IDNA_DEVIATION: u16 = 3;
const IDNA_MAPPED: u16 = 4;

#[must_use]
pub fn idna(c: u32) -> Idna {
    match idna_value(c) {
        IDNA_VALID => Idna::Valid,
        IDNA_IGNORED => Idna::Ignored,
        IDNA_DISALLOWED => Idna::Disallowed,
        IDNA_DEVIATION => Idna::Deviation,
        mapped => {
            let id = usize::from(mapped - IDNA_MAPPED);
            Idna::Mapped(
                &t::IDNA_MAPPING[usize::from(t::IDNA_MAPPING_START[id])
                    ..usize::from(t::IDNA_MAPPING_START[id + 1])],
            )
        }
    }
}

fn idna_value(c: u32) -> u16 {
    t::IDNA_INDEX
        .get((c >> 8) as usize)
        .map_or(IDNA_DISALLOWED, |&b| {
            t::IDNA_BLOCKS[usize::from(b)][(c & 0xff) as usize]
        })
}

const S_BASE: u32 = 0xac00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11a7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Decomposition {
    parts: [u32; 4],
    len: u8,
}

impl Decomposition {
    #[must_use]
    pub fn as_slice(&self) -> &[u32] {
        &self.parts[..usize::from(self.len)]
    }
}

#[must_use]
pub fn decompose(c: u32) -> Option<Decomposition> {
    let s = c.wrapping_sub(S_BASE);
    if s < S_COUNT {
        let t = s % T_COUNT;
        let parts = [
            L_BASE + s / N_COUNT,
            V_BASE + s % N_COUNT / T_COUNT,
            T_BASE + t,
            0,
        ];
        let len = if t == 0 { 2 } else { 3 };
        return Some(Decomposition { parts, len });
    }
    mapping(c).map(|mapped| {
        let mut parts = [0; 4];
        parts[..mapped.len()].copy_from_slice(mapped);
        Decomposition {
            parts,
            len: mapped.len() as u8,
        }
    })
}

fn mapping(c: u32) -> Option<&'static [u32]> {
    (0..DECOMPOSITION_SLOTS)
        .map(|i| DECOMPOSITION_SLOT[(decomposition_slot(c) + i) % DECOMPOSITION_SLOTS])
        .take_while(|row| row.0 != 0)
        .find(|row| row.0 == c)
        .map(|(_, start, len)| {
            &t::DECOMPOSITION_PARTS[usize::from(start)..usize::from(start) + usize::from(len)]
        })
}

const DECOMPOSITION_SLOTS: usize = 4096;

static DECOMPOSITION_SLOT: [(u32, u16, u8); DECOMPOSITION_SLOTS] = {
    let map = t::DECOMPOSITION;
    let mut out = [(0, 0, 0); DECOMPOSITION_SLOTS];
    let mut i = 0;
    while i < map.len() {
        let mut at = decomposition_slot(map[i].0);
        while out[at].0 != 0 {
            at = (at + 1) % DECOMPOSITION_SLOTS;
        }
        out[at] = map[i];
        i += 1;
    }
    out
};

const fn decomposition_slot(c: u32) -> usize {
    c.wrapping_mul(0x9e37_79b1) as usize >> 20
}

#[must_use]
pub fn compose(a: u32, b: u32) -> Option<u32> {
    let l = a.wrapping_sub(L_BASE);
    let v = b.wrapping_sub(V_BASE);
    if l < L_COUNT && v < V_COUNT {
        return Some(S_BASE + (l * V_COUNT + v) * T_COUNT);
    }
    let s = a.wrapping_sub(S_BASE);
    let t = b.wrapping_sub(T_BASE);
    if s < S_COUNT && s.is_multiple_of(T_COUNT) && (1..T_COUNT).contains(&t) {
        return Some(a + t);
    }
    composite(a, b)
}

fn composite(a: u32, b: u32) -> Option<u32> {
    (0..COMPOSITION_SLOTS)
        .map(|i| COMPOSITION_SLOT[(composition_slot(a, b) + i) % COMPOSITION_SLOTS])
        .take_while(|row| row.0 != 0)
        .find(|row| row.0 == a && row.1 == b)
        .map(|row| row.2)
}

const COMPOSITION_SLOTS: usize = 2048;

static COMPOSITION_SLOT: [(u32, u32, u32); COMPOSITION_SLOTS] = {
    let map = t::COMPOSITION;
    let mut out = [(0, 0, 0); COMPOSITION_SLOTS];
    let mut i = 0;
    while i < map.len() {
        let mut at = composition_slot(map[i].0, map[i].1);
        while out[at].0 != 0 {
            at = (at + 1) % COMPOSITION_SLOTS;
        }
        out[at] = map[i];
        i += 1;
    }
    out
};

const fn composition_slot(a: u32, b: u32) -> usize {
    (a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b)) as usize >> 21
}

#[must_use]
pub fn nfc(s: &str) -> String {
    let mut text = Composer {
        out: String::with_capacity(s.len()),
        starter: None,
        marks: Vec::new(),
    };
    let mut held = None;
    for ch in s.chars() {
        let class = nfc_class(u32::from(ch));
        if class == 0 || class == NFC_SPLIT {
            match held.replace((ch, class)) {
                Some((h, _)) => text.out.push(h),
                None => text.write(),
            }
        } else {
            if let Some((h, split)) = held.take() {
                text.push(u32::from(h), split);
            }
            text.push(u32::from(ch), class);
        }
    }
    match held {
        Some((h, _)) => text.out.push(h),
        None => text.write(),
    }
    text.out
}

#[must_use]
pub fn is_nfc(s: &str) -> bool {
    s.chars()
        .all(|c| matches!(nfc_class(u32::from(c)), 0 | NFC_SPLIT))
        || nfc(s) == s
}

const NFC_JOINS: u8 = 253;
const NFC_SPLIT: u8 = 254;
const NFC_LOOKUP: u8 = 255;

fn nfc_class(c: u32) -> u8 {
    if c < 0xc0 {
        return 0;
    }
    t::NFC_CLASS_INDEX.get((c >> 8) as usize).map_or(0, |&b| {
        t::NFC_CLASS_BLOCKS[usize::from(b)][(c & 0xff) as usize]
    })
}

const VIRAMA: u8 = 9;

#[must_use]
pub fn is_virama(c: u32) -> bool {
    nfc_class(c) == VIRAMA
}

struct Composer {
    out: String,
    starter: Option<u32>,
    marks: Vec<(u32, u8)>,
}

impl Composer {
    fn push(&mut self, c: u32, class: u8) {
        match class {
            0 => self.push_starter(c, false),
            NFC_JOINS => self.push_starter(c, true),
            NFC_SPLIT | NFC_LOOKUP => {
                mapping(c)
                    .into_iter()
                    .flatten()
                    .for_each(|&p| match nfc_class(p) {
                        mark @ 1..NFC_JOINS => self.marks.push((p, mark)),
                        other => self.push_starter(p, other != 0),
                    });
            }
            mark => self.marks.push((c, mark)),
        }
    }

    fn push_starter(&mut self, c: u32, joins: bool) {
        self.compose_marks();
        if joins
            && self.marks.is_empty()
            && let Some(joined) = self.starter.and_then(|s| compose(s, c))
        {
            self.starter = Some(joined);
        } else {
            self.write_cluster();
            self.starter = Some(c);
        }
    }

    fn write(&mut self) {
        self.compose_marks();
        self.write_cluster();
    }

    fn write_cluster(&mut self) {
        self.out
            .extend(self.starter.take().and_then(char::from_u32));
        self.out
            .extend(self.marks.iter().filter_map(|m| char::from_u32(m.0)));
        self.marks.clear();
    }

    fn compose_marks(&mut self) {
        if self.marks.windows(2).any(|w| w[0].1 > w[1].1) {
            self.marks.sort_by_key(|m| m.1);
        }
        let Some(mut starter) = self.starter else {
            return;
        };
        let mut kept = 0;
        let mut last = 0;
        for i in 0..self.marks.len() {
            let (c, class) = self.marks[i];
            if last < class
                && let Some(joined) = composite(starter, c)
            {
                starter = joined;
            } else {
                self.marks[kept] = (c, class);
                last = class;
                kept += 1;
            }
        }
        self.marks.truncate(kept);
        self.starter = Some(starter);
    }
}

#[must_use]
pub fn case_set(c: u32) -> Option<&'static [u32]> {
    let map = t::CASE_FOLD_MAP;
    let idx = map.partition_point(|e| e.0 < c);
    match map.get(idx) {
        Some(e) if e.0 == c => Some(t::CASE_FOLD_SETS[usize::from(e.1)]),
        _ => None,
    }
}

#[must_use]
pub fn case_map_range(lo: u32, hi: u32) -> &'static [(u32, u16)] {
    let map = t::CASE_FOLD_MAP;
    let a = map.partition_point(|e| e.0 < lo);
    let b = map.partition_point(|e| e.0 <= hi);
    &map[a..b]
}

#[must_use]
pub fn case_set_by_id(id: u16) -> &'static [u32] {
    t::CASE_FOLD_SETS[usize::from(id)]
}

#[must_use]
pub fn is_word_ucp(c: u32) -> bool {
    let cat = general_category(c);
    let g = gentype(cat);
    g == GT_L || g == GT_N || cat == MN || cat == PC
}

#[must_use]
pub fn lookup_property_name(name: &[u8]) -> Option<(PropKind, u16)> {
    let names = t::PROPERTY_NAMES;
    let idx = names.partition_point(|e| e.0.as_bytes() < name);
    match names.get(idx) {
        Some(e) if e.0.as_bytes() == name => Some((e.1, e.2)),
        _ => None,
    }
}

fn push_range(out: &mut Vec<(u32, u32)>, a: u32, b: u32) {
    if let Some(last) = out.last_mut()
        && last.1.wrapping_add(1) >= a
    {
        if b > last.1 {
            last.1 = b;
        }
        return;
    }
    out.push((a, b));
}

fn filter_table<T: Copy>(table: &[(u32, u32, T)], mut f: impl FnMut(T) -> bool) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for &(a, b, v) in table {
        if f(v) {
            push_range(&mut out, a, b);
        }
    }
    out
}

fn category_filter(f: impl Fn(u8) -> bool) -> Vec<(u32, u32)> {
    filter_table(t::GENERAL_CATEGORY, f)
}

fn hspace_ranges() -> Vec<(u32, u32)> {
    vec![
        (0x09, 0x09),
        (0x20, 0x20),
        (0xa0, 0xa0),
        (0x1680, 0x1680),
        (0x180e, 0x180e),
        (0x2000, 0x200a),
        (0x202f, 0x202f),
        (0x205f, 0x205f),
        (0x3000, 0x3000),
    ]
}

fn vspace_ranges() -> Vec<(u32, u32)> {
    vec![(0x0a, 0x0d), (0x85, 0x85), (0x2028, 0x2029)]
}

#[must_use]
pub fn hspace() -> Vec<(u32, u32)> {
    hspace_ranges()
}

#[must_use]
pub fn vspace() -> Vec<(u32, u32)> {
    vspace_ranges()
}

fn merge(mut v: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    v.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::with_capacity(v.len());
    for (a, b) in v {
        push_range(&mut out, a, b);
    }
    out
}

#[must_use]
pub fn property_ranges(kind: PropKind, value: u16) -> Vec<(u32, u32)> {
    match kind {
        PropKind::Any => vec![(0, MAX_UNICODE)],
        PropKind::Lamp => category_filter(|c| c == LL || c == LU || c == LT),
        PropKind::Pc => category_filter(|c| u16::from(c) == value),
        PropKind::Gc => category_filter(|c| u16::from(gentype(c)) == value),
        PropKind::Sc => filter_table(t::SCRIPT, |s| u16::from(s) == value),
        PropKind::Scx => {
            let mut v = filter_table(t::SCRIPT, |s| u16::from(s) == value);
            for &(a, b, idx) in t::SCRIPT_EXTENSIONS {
                if t::SCRIPT_EXTENSION_LISTS[usize::from(idx)].contains(&(value as u8)) {
                    v.push((a, b));
                }
            }
            merge(v)
        }
        PropKind::Bidi => filter_table(t::BIDI_CLASS, |b| u16::from(b) == value),
        PropKind::Bool => t::BOOL_PROPERTIES[usize::from(value)].to_vec(),
        PropKind::Alnum => category_filter(|c| {
            let g = gentype(c);
            g == GT_L || g == GT_N
        }),
        PropKind::Space | PropKind::PxSpace => {
            let mut v = category_filter(|c| gentype(c) == GT_Z);
            v.extend(hspace_ranges());
            v.extend(vspace_ranges());
            merge(v)
        }
        PropKind::Word => category_filter(|c| {
            let g = gentype(c);
            g == GT_L || g == GT_N || c == MN || c == PC
        }),
        PropKind::Ucnc => vec![
            (0x24, 0x24),
            (0x40, 0x40),
            (0x60, 0x60),
            (0xa0, 0xd7ff),
            (0xe000, MAX_UNICODE),
        ],
        PropKind::PxGraph => {
            let v = category_filter(|c| {
                let g = gentype(c);
                g != GT_Z && (g != GT_C || c == CF)
            });
            subtract_points(v, &[(0x61c, 0x61c), (0x180e, 0x180e), (0x2066, 0x2069)])
        }
        PropKind::PxPrint => {
            let v = category_filter(|c| c != ZL && c != ZP && (gentype(c) != GT_C || c == CF));
            subtract_points(v, &[(0x61c, 0x61c), (0x2066, 0x2069)])
        }
        PropKind::PxPunct => {
            let mut v = category_filter(|c| gentype(c) == GT_P);
            for c in 0u32..128 {
                if gentype(general_category(c)) == GT_S {
                    v.push((c, c));
                }
            }
            merge(v)
        }
        PropKind::PxXdigit => vec![
            (0x30, 0x39),
            (0x41, 0x46),
            (0x61, 0x66),
            (0xff10, 0xff19),
            (0xff21, 0xff26),
            (0xff41, 0xff46),
        ],
    }
}

fn subtract_points(v: Vec<(u32, u32)>, remove: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::with_capacity(v.len() + remove.len());
    for (mut a, b) in v {
        for &(ra, rb) in remove {
            if rb < a || ra > b {
                continue;
            }
            if ra > a {
                out.push((a, ra - 1));
            }
            a = rb.saturating_add(1);
            if a > b {
                break;
            }
        }
        if a <= b {
            out.push((a, b));
        }
    }
    merge(out)
}

#[must_use]
pub fn digit_set_zero(c: u32) -> Option<u32> {
    let table = t::GENERAL_CATEGORY;
    let idx = table.partition_point(|r| r.1 < c);
    let r = table.get(idx)?;
    if r.0 > c || r.2 != ND {
        return None;
    }
    Some(r.0 + (c - r.0) / 10 * 10)
}
