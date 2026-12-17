use std::borrow::Cow;
use std::fmt::Write;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::encode;
use crate::idna;
use crate::{HostKind, ParseError};

fn forbidden_host(byte: u8) -> bool {
    matches!(
        byte,
        0 | b'\t'
            | b'\n'
            | b'\r'
            | b' '
            | b'#'
            | b'/'
            | b':'
            | b'<'
            | b'>'
            | b'?'
            | b'@'
            | b'['
            | b'\\'
            | b']'
            | b'^'
            | b'|'
    )
}

fn forbidden_domain(byte: u8) -> bool {
    forbidden_host(byte) || byte < 0x20 || byte == b'%' || byte == 0x7f
}

pub(crate) fn parse(input: &str, special: bool, out: &mut String) -> Result<HostKind, ParseError> {
    if let Some(inner) = input.strip_prefix('[') {
        let address = inner
            .strip_suffix(']')
            .and_then(|inner| ipv6(inner.as_bytes()))
            .ok_or(ParseError::InvalidIpv6Address)?;
        out.push('[');
        push_ipv6(out, address);
        out.push(']');
        return Ok(HostKind::Ipv6(address));
    }
    if special {
        domain(input, out)
    } else {
        opaque(input, out)
    }
}

fn opaque(input: &str, out: &mut String) -> Result<HostKind, ParseError> {
    if input.bytes().any(forbidden_host) {
        return Err(ParseError::InvalidDomainCharacter);
    }
    encode::push(out, input, &encode::CONTROLS);
    Ok(HostKind::Domain)
}

fn domain(input: &str, out: &mut String) -> Result<HostKind, ParseError> {
    let start = out.len();
    let converted = match encode::decode(input.as_bytes()) {
        Cow::Borrowed(_) => idna::to_ascii(input, out),
        Cow::Owned(decoded) => {
            std::str::from_utf8(&decoded).is_ok_and(|decoded| idna::to_ascii(decoded, out))
        }
    };
    if !converted {
        return Err(ParseError::IdnaError);
    }
    let ascii = &out.as_bytes()[start..];
    if ascii.iter().copied().any(forbidden_domain) {
        return Err(ParseError::IdnaError);
    }
    if ascii.is_empty() {
        return Err(ParseError::EmptyHost);
    }
    if !ends_in_a_number(ascii) {
        return Ok(HostKind::Domain);
    }
    let address = ipv4(ascii).ok_or(ParseError::InvalidIpv4Address)?;
    out.truncate(start);
    let _ = write!(out, "{address}");
    Ok(HostKind::Ipv4(address))
}

fn ipv4_number(part: &[u8]) -> Option<u64> {
    let (digits, radix) = match part {
        [] => return None,
        [b'0', b'x' | b'X', digits @ ..] => (digits, 16),
        [b'0', digits @ ..] if !digits.is_empty() => (digits, 8),
        digits => (digits, 10),
    };
    digits.iter().try_fold(0u64, |number, &byte| {
        Some(
            number
                .saturating_mul(radix)
                .saturating_add(u64::from(char::from(byte).to_digit(radix as u32)?)),
        )
    })
}

fn parts(input: &[u8]) -> &[u8] {
    match input {
        [rest @ .., b'.'] => rest,
        _ => input,
    }
}

fn ends_in_a_number(input: &[u8]) -> bool {
    parts(input)
        .rsplit(|&byte| byte == b'.')
        .next()
        .is_some_and(|last| {
            !last.is_empty() && (last.iter().all(u8::is_ascii_digit) || ipv4_number(last).is_some())
        })
}

fn ipv4(input: &[u8]) -> Option<Ipv4Addr> {
    let mut numbers = [0u64; 4];
    let mut count = 0;
    for part in parts(input).split(|&byte| byte == b'.') {
        *numbers.get_mut(count)? = ipv4_number(part)?;
        count += 1;
    }
    let (&last, leading) = numbers[..count].split_last()?;
    if leading.iter().any(|&number| number > 255) || last >= 256u64.pow(5 - count as u32) {
        return None;
    }
    Some(Ipv4Addr::from_bits(
        leading
            .iter()
            .enumerate()
            .fold(last, |address, (i, &number)| {
                address + (number << (8 * (3 - i)))
            }) as u32,
    ))
}

fn ipv6(input: &[u8]) -> Option<Ipv6Addr> {
    let mut address = [0u16; 8];
    let mut piece = 0;
    let mut compress = None;
    let mut at = 0;
    if input.first() == Some(&b':') {
        if input.get(1) != Some(&b':') {
            return None;
        }
        at = 2;
        piece = 1;
        compress = Some(1);
    }
    while at < input.len() {
        if piece == 8 {
            return None;
        }
        if input[at] == b':' {
            if compress.is_some() {
                return None;
            }
            at += 1;
            piece += 1;
            compress = Some(piece);
            continue;
        }
        let mut value = 0u16;
        let mut length = 0;
        while length < 4
            && let Some(digit) = input
                .get(at)
                .and_then(|&byte| char::from(byte).to_digit(16))
        {
            value = value << 4 | digit as u16;
            at += 1;
            length += 1;
        }
        match input.get(at) {
            Some(b'.') => {
                if length == 0 || piece > 6 {
                    return None;
                }
                let [a, b, c, d] = embedded(&input[at - length..])?;
                address[piece] = u16::from(a) << 8 | u16::from(b);
                address[piece + 1] = u16::from(c) << 8 | u16::from(d);
                piece += 2;
                break;
            }
            Some(b':') => {
                at += 1;
                if at == input.len() {
                    return None;
                }
            }
            Some(_) => return None,
            None => {}
        }
        address[piece] = value;
        piece += 1;
    }
    if let Some(compress) = compress {
        address[compress..].rotate_left(piece - compress);
    } else if piece != 8 {
        return None;
    }
    Some(Ipv6Addr::from(address))
}

fn embedded(input: &[u8]) -> Option<[u8; 4]> {
    let mut numbers = [0u8; 4];
    let mut seen = 0;
    for part in input.split(|&byte| byte == b'.') {
        if part.is_empty()
            || !part.iter().all(u8::is_ascii_digit)
            || (part.len() > 1 && part[0] == b'0')
        {
            return None;
        }
        *numbers.get_mut(seen)? = part.iter().try_fold(0u8, |number, &byte| {
            number.checked_mul(10)?.checked_add(byte - b'0')
        })?;
        seen += 1;
    }
    (seen == 4).then_some(numbers)
}

fn push_ipv6(out: &mut String, address: Ipv6Addr) {
    let pieces = address.segments();
    let mut best = (8, 1);
    let mut run = (0, 0);
    for (i, &piece) in pieces.iter().enumerate() {
        if piece == 0 {
            if run.1 == 0 {
                run.0 = i;
            }
            run.1 += 1;
            if run.1 > best.1 {
                best = run;
            }
        } else {
            run.1 = 0;
        }
    }
    let mut i = 0;
    while i < 8 {
        if i == best.0 {
            out.push_str(if i == 0 { "::" } else { ":" });
            i += best.1;
            continue;
        }
        let _ = write!(out, "{:x}", pieces[i]);
        if i != 7 {
            out.push(':');
        }
        i += 1;
    }
}
