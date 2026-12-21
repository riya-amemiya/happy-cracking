#[cfg(test)]
mod tests;

use std::fmt;

const STANDARD: [u8; 64] = *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const URL_SAFE: [u8; 64] = *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const STANDARD_PAIRS: [[u8; 2]; 4096] = pairs(&STANDARD);

const URL_SAFE_PAIRS: [[u8; 2]; 4096] = pairs(&URL_SAFE);

const STANDARD_VALUES: [u8; 256] = values(&STANDARD);

const URL_SAFE_VALUES: [u8; 256] = values(&URL_SAFE);

const fn pairs(letters: &[u8; 64]) -> [[u8; 2]; 4096] {
    let mut table = [[0; 2]; 4096];
    let mut index = 0;
    while index < 4096 {
        table[index] = [letters[index >> 6], letters[index & 63]];
        index += 1;
    }
    table
}

const fn values(letters: &[u8; 64]) -> [u8; 256] {
    let mut table = [u8::MAX; 256];
    let mut index = 0;
    while index < 64 {
        table[letters[index] as usize] = index as u8;
        index += 1;
    }
    table
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Byte(u8),
    Padding,
    Length,
    TrailingBits,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Byte(byte) => write!(f, "invalid Base64 character: {}", char::from(*byte)),
            Self::Padding => f.write_str("invalid Base64 padding"),
            Self::Length => f.write_str("invalid Base64 length"),
            Self::TrailingBits => f.write_str("invalid Base64 trailing bits"),
        }
    }
}

impl std::error::Error for Error {}

#[must_use]
pub fn encode(bytes: &[u8]) -> Vec<u8> {
    encode_with(bytes, &STANDARD, &STANDARD_PAIRS, true)
}

#[must_use]
pub fn encode_url_safe(bytes: &[u8]) -> Vec<u8> {
    encode_with(bytes, &URL_SAFE, &URL_SAFE_PAIRS, false)
}

pub fn decode(text: &[u8]) -> Result<Vec<u8>, Error> {
    let text = match text {
        [rest @ .., b'=', b'='] | [rest @ .., b'='] => rest,
        _ => text,
    };
    decode_with(text, &STANDARD_VALUES)
}

pub fn decode_url_safe(text: &[u8]) -> Result<Vec<u8>, Error> {
    decode_with(text, &URL_SAFE_VALUES)
}

fn letters(value: u32, alphabet: &[u8; 64]) -> [u8; 4] {
    [18, 12, 6, 0].map(|shift| alphabet[(value >> shift & 63) as usize])
}

fn encode_with(
    bytes: &[u8],
    alphabet: &[u8; 64],
    pairs: &[[u8; 2]; 4096],
    padded: bool,
) -> Vec<u8> {
    let (triples, rest) = bytes.as_chunks::<3>();
    let tail = match rest.len() {
        0 => 0,
        _ if padded => 4,
        length => length + 1,
    };
    let mut text = vec![0; triples.len() * 4 + tail];
    let (quads, end) = text.as_chunks_mut::<4>();
    for (&[first, second, third], quad) in triples.iter().zip(quads.iter_mut()) {
        let value = u32::from_be_bytes([0, first, second, third]);
        let [a, b] = pairs[(value >> 12) as usize];
        let [c, d] = pairs[(value & 4095) as usize];
        *quad = [a, b, c, d];
    }
    let end = match quads.get_mut(triples.len()) {
        Some(quad) => quad.as_mut_slice(),
        None => end,
    };
    let used = match *rest {
        [first] => {
            let [a, b, ..] = letters(u32::from(first) << 16, alphabet);
            end[..2].copy_from_slice(&[a, b]);
            2
        }
        [first, second] => {
            let [a, b, c, _] = letters(u32::from_be_bytes([0, first, second, 0]), alphabet);
            end[..3].copy_from_slice(&[a, b, c]);
            3
        }
        _ => return text,
    };
    end[used..].fill(b'=');
    text
}

fn decode_with(text: &[u8], values: &[u8; 256]) -> Result<Vec<u8>, Error> {
    let (quads, rest) = text.as_chunks::<4>();
    if rest.len() == 1 {
        return Err(Error::Length);
    }
    let mut bytes = vec![0; quads.len() * 3 + rest.len().saturating_sub(1)];
    let (triples, end) = bytes.as_chunks_mut::<3>();
    let mut seen = 0;
    for (quad, triple) in quads.iter().zip(triples) {
        let [a, b, c, d] = quad.map(|letter| values[usize::from(letter)]);
        seen |= a | b | c | d;
        let value = u32::from(a) << 18 | u32::from(b) << 12 | u32::from(c) << 6 | u32::from(d);
        let [_, first, second, third] = value.to_be_bytes();
        *triple = [first, second, third];
    }
    let trailing = match *rest {
        [a, b] => {
            let [a, b] = [a, b].map(|letter| values[usize::from(letter)]);
            seen |= a | b;
            end[0] = a << 2 | b >> 4;
            b & 15
        }
        [a, b, c] => {
            let [a, b, c] = [a, b, c].map(|letter| values[usize::from(letter)]);
            seen |= a | b | c;
            end[0] = a << 2 | b >> 4;
            end[1] = b << 4 | c >> 2;
            c & 3
        }
        _ => 0,
    };
    if seen > 63 {
        return Err(invalid(text, values));
    }
    if trailing != 0 {
        return Err(Error::TrailingBits);
    }
    Ok(bytes)
}

fn invalid(text: &[u8], values: &[u8; 256]) -> Error {
    match text
        .iter()
        .find(|&&letter| values[usize::from(letter)] == u8::MAX)
    {
        Some(&byte) if byte != b'=' => Error::Byte(byte),
        _ => Error::Padding,
    }
}
