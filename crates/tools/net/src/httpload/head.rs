const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = ONES << 7;
const SPACE: u64 = ONES * 0x20;
const DELETE: u64 = ONES * 0x7f;

static TOKEN: [bool; 256] = {
    let mut table = [false; 256];
    let mut byte = 0;
    while byte < 256 {
        table[byte] = matches!(
            byte as u8,
            b'A'..=b'Z'
                | b'a'..=b'z'
                | b'0'..=b'9'
                | b'!'
                | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        );
        byte += 1;
    }
    table
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub version: u8,
    pub status: u16,
    pub len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Malformed;

enum Stop {
    Partial,
    Malformed,
}

struct Cursor<'a> {
    buf: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn next(&mut self) -> Result<u8, Stop> {
        let byte = *self.buf.get(self.at).ok_or(Stop::Partial)?;
        self.at += 1;
        Ok(byte)
    }

    fn expect(&mut self, want: u8) -> Result<(), Stop> {
        if self.next()? == want {
            Ok(())
        } else {
            Err(Stop::Malformed)
        }
    }

    fn line_end(&mut self) -> Result<(), Stop> {
        match self.next()? {
            b'\r' => self.expect(b'\n'),
            b'\n' => Ok(()),
            _ => Err(Stop::Malformed),
        }
    }
}

pub fn parse<'a>(
    buf: &'a [u8],
    max_headers: usize,
    header: impl FnMut(&'a [u8], &'a [u8]),
) -> Result<Option<Head>, Malformed> {
    match head(buf, max_headers, header) {
        Ok(head) => Ok(Some(head)),
        Err(Stop::Partial) => Ok(None),
        Err(Stop::Malformed) => Err(Malformed),
    }
}

fn head<'a>(
    buf: &'a [u8],
    max_headers: usize,
    mut header: impl FnMut(&'a [u8], &'a [u8]),
) -> Result<Head, Stop> {
    let mut cursor = Cursor { buf, at: 0 };
    let first = loop {
        match cursor.next()? {
            b'\r' => cursor.expect(b'\n')?,
            b'\n' => {}
            _ => break cursor.at - 1,
        }
    };
    let version = match buf.get(first..first + 8) {
        Some(b"HTTP/1.0") => 0,
        Some(b"HTTP/1.1") => 1,
        None if b"HTTP/1.".starts_with(&buf[first..]) => return Err(Stop::Partial),
        _ => return Err(Stop::Malformed),
    };
    cursor.at = first + 8;
    cursor.expect(b' ')?;
    let mut status = 0;
    for _ in 0..3 {
        let digit = cursor.next()?;
        if !digit.is_ascii_digit() {
            return Err(Stop::Malformed);
        }
        status = status * 10 + u16::from(digit - b'0');
    }
    match cursor.next()? {
        b' ' => loop {
            match cursor.next()? {
                b'\r' => break cursor.expect(b'\n')?,
                b'\n' => break,
                byte if is_value(byte) => {}
                _ => return Err(Stop::Malformed),
            }
        },
        b'\r' => cursor.expect(b'\n')?,
        b'\n' => {}
        _ => return Err(Stop::Malformed),
    }
    let mut count = 0;
    loop {
        let start = cursor.at;
        match cursor.next()? {
            b'\r' => break cursor.expect(b'\n')?,
            b'\n' => break,
            byte if TOKEN[usize::from(byte)] => {}
            _ => return Err(Stop::Malformed),
        }
        let colon = cursor.at
            + buf[cursor.at..]
                .iter()
                .position(|&byte| !TOKEN[usize::from(byte)])
                .ok_or(Stop::Partial)?;
        if buf[colon] != b':' {
            return Err(Stop::Malformed);
        }
        cursor.at = colon + 1;
        let value = loop {
            match cursor.next()? {
                b' ' | b'\t' => {}
                byte if is_value(byte) => {
                    let begin = cursor.at - 1;
                    let end = value_end(buf, cursor.at).ok_or(Stop::Partial)?;
                    cursor.at = end;
                    cursor.line_end()?;
                    break trim_end(&buf[begin..end]);
                }
                b'\r' => {
                    cursor.expect(b'\n')?;
                    break &[];
                }
                b'\n' => break &[],
                _ => return Err(Stop::Malformed),
            }
        };
        if count == max_headers {
            return Err(Stop::Malformed);
        }
        count += 1;
        header(&buf[start..colon], value);
    }
    Ok(Head {
        version,
        status,
        len: cursor.at,
    })
}

fn is_value(byte: u8) -> bool {
    byte == b'\t' || (byte >= b' ' && byte != 0x7f)
}

fn value_end(buf: &[u8], mut at: usize) -> Option<usize> {
    while let Some(block) = buf[at..].first_chunk::<8>() {
        let word = u64::from_le_bytes(*block);
        let deleted = word ^ DELETE;
        let hit =
            ((word.wrapping_sub(SPACE) & !word) | (deleted.wrapping_sub(ONES) & !deleted)) & HIGH;
        if hit == 0 {
            at += 8;
            continue;
        }
        let stop = at + (hit.trailing_zeros() / 8) as usize;
        if buf[stop] != b'\t' {
            return Some(stop);
        }
        at = stop + 1;
    }
    buf[at..]
        .iter()
        .position(|&byte| !is_value(byte))
        .map(|end| at + end)
}

fn trim_end(value: &[u8]) -> &[u8] {
    let end = value
        .iter()
        .rposition(|&byte| byte != b' ' && byte != b'\t')
        .map_or(0, |last| last + 1);
    &value[..end]
}
