use std::borrow::Cow;

pub(crate) type Set = [bool; 256];

const fn controls() -> Set {
    let mut set = [false; 256];
    let mut i = 0;
    while i < 256 {
        set[i] = i < 0x20 || i > 0x7e;
        i += 1;
    }
    set
}

const fn with(mut set: Set, bytes: &[u8]) -> Set {
    let mut i = 0;
    while i < bytes.len() {
        set[bytes[i] as usize] = true;
        i += 1;
    }
    set
}

const QUERY_SET: Set = with(controls(), b" \"#<>");
const PATH_SET: Set = with(QUERY_SET, b"?^`{}");

pub(crate) static CONTROLS: Set = controls();
pub(crate) static FRAGMENT: Set = with(controls(), b" \"<>`");
pub(crate) static QUERY: Set = QUERY_SET;
pub(crate) static SPECIAL_QUERY: Set = with(QUERY_SET, b"'");
pub(crate) static PATH: Set = PATH_SET;
pub(crate) static USERINFO: Set = with(PATH_SET, b"/:;=@[\\]|");

const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub(crate) fn push_byte(out: &mut String, byte: u8) {
    out.push('%');
    out.push(char::from(HEX[usize::from(byte >> 4)]));
    out.push(char::from(HEX[usize::from(byte & 15)]));
}

pub(crate) fn push(out: &mut String, text: &str, set: &Set) {
    let bytes = text.as_bytes();
    let mut start = 0;
    for (i, &byte) in bytes.iter().enumerate() {
        if set[usize::from(byte)] {
            if start < i {
                out.push_str(&text[start..i]);
            }
            push_byte(out, byte);
            start = i + 1;
        }
    }
    if start < bytes.len() {
        out.push_str(&text[start..]);
    }
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn decode(input: &[u8]) -> Cow<'_, [u8]> {
    let Some(first) = input.iter().position(|&byte| byte == b'%') else {
        return Cow::Borrowed(input);
    };
    let mut out = Vec::with_capacity(input.len());
    out.extend_from_slice(&input[..first]);
    let mut i = first;
    while i < input.len() {
        if input[i] == b'%'
            && let Some(&[high, low]) = input.get(i + 1..i + 3)
            && let (Some(high), Some(low)) = (hex(high), hex(low))
        {
            out.push(high << 4 | low);
            i += 3;
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    Cow::Owned(out)
}
