mod cp437;
mod winzip;
mod zipcrypto;

use std::borrow::Cow;
use std::fmt;

pub use hc_digest::LANES;
use hc_inflate::Prefix;

const END: u32 = 0x0605_4b50;
const END_SIZE: usize = 22;
const LOCATOR: u32 = 0x0706_4b50;
const LOCATOR_SIZE: usize = 20;
const END64: u32 = 0x0606_4b50;
const END64_SIZE: usize = 56;
const CENTRAL: u32 = 0x0201_4b50;
const CENTRAL_SIZE: usize = 46;
const LOCAL: u32 = 0x0403_4b50;
const LOCAL_SIZE: usize = 30;
const ZIP64_FIELD: u16 = 0x0001;
const AES_FIELD: u16 = 0x9901;
const UNICODE_PATH_FIELD: u16 = 0x7075;
const ENCRYPTED: u16 = 1;
const DESCRIPTOR: u16 = 1 << 3;
const AES_METHOD: u16 = 99;
const PROBES: [usize; 3] = [1 << 8, 1 << 12, 1 << 16];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NoEndRecord,
    TooManyEntries { count: u64, limit: usize },
    Malformed(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoEndRecord => f.write_str("no end of central directory record"),
            Self::TooManyEntries { count, limit } => {
                write!(f, "the archive holds {count} entries, more than {limit}")
            }
            Self::Malformed(what) => f.write_str(what),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Stored,
    Deflated,
    Aes,
    Unsupported(u16),
}

impl Method {
    const fn from_u16(value: u16) -> Self {
        match value {
            0 => Self::Stored,
            8 => Self::Deflated,
            AES_METHOD => Self::Aes,
            other => Self::Unsupported(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Aes128,
    Aes192,
    Aes256,
}

impl Strength {
    const fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Aes128),
            2 => Some(Self::Aes192),
            3 => Some(Self::Aes256),
            _ => None,
        }
    }

    #[must_use]
    pub const fn key_len(self) -> usize {
        match self {
            Self::Aes128 => 16,
            Self::Aes192 => 24,
            Self::Aes256 => 32,
        }
    }

    #[must_use]
    pub const fn salt_len(self) -> usize {
        self.key_len() / 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encryption {
    None,
    ZipCrypto,
    Aes { strength: Strength, version: u16 },
}

pub struct Archive<'a> {
    entries: Vec<Entry<'a>>,
}

impl<'a> Archive<'a> {
    pub fn parse(bytes: &'a [u8], max_entries: usize) -> Result<Self, Error> {
        let end = find_end(bytes).ok_or(Error::NoEndRecord)?;
        let directory = Directory::read(bytes, end)?;
        if directory.count > max_entries as u64 {
            return Err(Error::TooManyEntries {
                count: directory.count,
                limit: max_entries,
            });
        }
        if directory.count == 0 {
            return Ok(Self {
                entries: Vec::new(),
            });
        }
        let (mut at, shift) = directory.start(bytes)?;
        let mut entries = Vec::with_capacity(max_entries.min(directory.size / CENTRAL_SIZE));
        for _ in 0..directory.count {
            let (entry, next) = Entry::read(bytes, at, shift)?;
            entries.push(entry);
            at = next;
        }
        Ok(Self { entries })
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry<'a>] {
        &self.entries
    }
}

pub struct Entry<'a> {
    name: &'a [u8],
    unicode_name: Option<&'a str>,
    flags: u16,
    method: Method,
    time: u16,
    crc32: u32,
    compressed_size: u64,
    size: u64,
    encryption: Encryption,
    data: Result<&'a [u8], Error>,
}

impl<'a> Entry<'a> {
    fn read(bytes: &'a [u8], at: usize, shift: usize) -> Result<(Self, usize), Error> {
        let header = bytes
            .get(at..)
            .and_then(<[u8]>::first_chunk::<CENTRAL_SIZE>)
            .filter(|header| u32_at(&header[..], 0) == Some(CENTRAL))
            .ok_or(Error::Malformed(
                "central directory entry without its signature",
            ))?;
        let field = |offset| u16_at(header, offset).unwrap_or(0);
        let word = |offset| u32_at(header, offset).unwrap_or(0);
        let name_start = at + CENTRAL_SIZE;
        let extra_start = name_start + usize::from(field(28));
        let extra_end = extra_start + usize::from(field(30));
        let next = extra_end + usize::from(field(32));
        if next > bytes.len() {
            return Err(Error::Malformed(
                "central directory entry past the end of the archive",
            ));
        }
        let mut entry = Entry {
            name: &bytes[name_start..extra_start],
            unicode_name: None,
            flags: field(8),
            method: Method::from_u16(field(10)),
            time: field(12),
            crc32: word(16),
            compressed_size: u64::from(word(20)),
            size: u64::from(word(24)),
            encryption: Encryption::None,
            data: Err(Error::Malformed("entry data not read")),
        };
        if entry.flags & ENCRYPTED != 0 {
            entry.encryption = Encryption::ZipCrypto;
        }
        let mut local = u64::from(word(42));
        let mut aes = false;
        for (id, data) in fields(&bytes[extra_start..extra_end]) {
            match id {
                ZIP64_FIELD => {
                    let mut values = data
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|value| u64::from_le_bytes(*value));
                    for (raw, slot) in [
                        (word(24), &mut entry.size),
                        (word(20), &mut entry.compressed_size),
                        (word(42), &mut local),
                    ] {
                        if raw == u32::MAX
                            && let Some(value) = values.next()
                        {
                            *slot = value;
                        }
                    }
                }
                AES_FIELD => {
                    if aes || field(10) != AES_METHOD {
                        return Err(Error::Malformed(
                            "AES extra field without the AES compression method",
                        ));
                    }
                    aes = true;
                    let (Some(version), Some(strength), Some(method)) = (
                        u16_at(data, 0),
                        data.get(4).copied().and_then(Strength::from_u8),
                        u16_at(data, 5),
                    ) else {
                        return Err(Error::Malformed("AES extra field that cannot be read"));
                    };
                    entry.method = Method::from_u16(method);
                    entry.encryption = Encryption::Aes { strength, version };
                }
                UNICODE_PATH_FIELD => {
                    if let (Some(1), Some(crc32), Some(Ok(name))) = (
                        data.first(),
                        u32_at(data, 1),
                        data.get(5..).map(str::from_utf8),
                    ) && crc32 == hc_hash::crc32::compute_bytes(entry.name)
                    {
                        entry.unicode_name = Some(name);
                    }
                }
                _ => {}
            }
        }
        entry.data = local_data(bytes, local, shift, entry.compressed_size);
        Ok((entry, next))
    }

    #[must_use]
    pub fn name(&self) -> Cow<'a, str> {
        if let Some(name) = self.unicode_name {
            return Cow::Borrowed(name);
        }
        match std::str::from_utf8(self.name) {
            Ok(name) => Cow::Borrowed(name),
            Err(_) => Cow::Owned(cp437::decode(self.name)),
        }
    }

    #[must_use]
    pub const fn name_raw(&self) -> &'a [u8] {
        self.name
    }

    #[must_use]
    pub const fn method(&self) -> Method {
        self.method
    }

    #[must_use]
    pub const fn encryption(&self) -> Encryption {
        self.encryption
    }

    #[must_use]
    pub const fn encrypted(&self) -> bool {
        self.flags & ENCRYPTED != 0
    }

    #[must_use]
    pub const fn flags(&self) -> u16 {
        self.flags
    }

    #[must_use]
    pub const fn crc32(&self) -> u32 {
        self.crc32
    }

    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    #[must_use]
    pub const fn compressed_size(&self) -> u64 {
        self.compressed_size
    }

    pub const fn data(&self) -> Result<&'a [u8], Error> {
        self.data
    }

    #[must_use]
    pub fn check(&self, password: &[u8]) -> bool {
        let Ok(data) = self.data else {
            return false;
        };
        match self.encryption {
            Encryption::None => true,
            Encryption::ZipCrypto => zipcrypto::check(data, password, self.check_byte()),
            Encryption::Aes { strength, .. } => winzip::check(data, password, strength),
        }
    }

    #[must_use]
    pub fn check_lanes(&self, passwords: [&[u8]; LANES]) -> [bool; LANES] {
        match (self.data, self.encryption) {
            (Ok(data), Encryption::Aes { strength, .. }) => {
                winzip::check_lanes(data, passwords, strength)
            }
            _ => passwords.map(|password| self.check(password)),
        }
    }

    #[must_use]
    pub fn decrypt(&self, password: &[u8], limit: usize) -> Option<Vec<u8>> {
        let data = self.data.ok()?;
        let (compressed, checked) = match self.encryption {
            Encryption::None => (Cow::Borrowed(data), true),
            Encryption::ZipCrypto => {
                let mut body = zipcrypto::Body::open(data, password, self.check_byte())?;
                if matches!(self.method, Method::Deflated) {
                    let size = body.size();
                    for stop in PROBES.into_iter().take_while(|&stop| stop < size) {
                        match hc_inflate::inflate_prefix(body.until(stop), limit, stop) {
                            Prefix::Complete(out) => return self.verified(out),
                            Prefix::Truncated => {}
                            Prefix::Invalid => return None,
                        }
                    }
                }
                (Cow::Owned(body.finish()), true)
            }
            Encryption::Aes { strength, version } if matches!(self.method, Method::Deflated) => {
                let out = winzip::inflate(
                    data,
                    password,
                    strength,
                    limit,
                    usize::try_from(self.size).unwrap_or(limit),
                )?;
                return if version == 2 {
                    Some(out)
                } else {
                    self.verified(out)
                };
            }
            Encryption::Aes { strength, version } => (
                Cow::Owned(winzip::decrypt(data, password, strength)?),
                version != 2,
            ),
        };
        let out = match self.method {
            Method::Stored => (compressed.len() <= limit).then(|| compressed.into_owned())?,
            Method::Deflated => match hc_inflate::inflate_prefix(
                &compressed,
                limit,
                usize::try_from(self.size).unwrap_or(limit),
            ) {
                Prefix::Complete(out) => out,
                Prefix::Truncated | Prefix::Invalid => return None,
            },
            Method::Aes | Method::Unsupported(_) => return None,
        };
        if checked {
            self.verified(out)
        } else {
            Some(out)
        }
    }

    fn verified(&self, out: Vec<u8>) -> Option<Vec<u8>> {
        (hc_hash::crc32::compute_bytes(&out) == self.crc32).then_some(out)
    }

    const fn check_byte(&self) -> u8 {
        if self.flags & DESCRIPTOR != 0 {
            self.time.to_be_bytes()[0]
        } else {
            self.crc32.to_be_bytes()[0]
        }
    }
}

struct Directory {
    count: u64,
    size: usize,
    offset: u64,
    end: usize,
}

impl Directory {
    fn read(bytes: &[u8], end: usize) -> Result<Self, Error> {
        let malformed = Error::Malformed("end of central directory record that cannot be read");
        let locator = end
            .checked_sub(LOCATOR_SIZE)
            .filter(|&at| u32_at(bytes, at) == Some(LOCATOR));
        let Some(locator) = locator else {
            return Ok(Self {
                count: u64::from(u16_at(bytes, end + 10).ok_or(malformed)?),
                size: u32_at(bytes, end + 12).ok_or(malformed)? as usize,
                offset: u64::from(u32_at(bytes, end + 16).ok_or(malformed)?),
                end,
            });
        };
        let recorded = u64_at(bytes, locator + 8).and_then(|at| usize::try_from(at).ok());
        let record = recorded
            .into_iter()
            .chain(locator.checked_sub(END64_SIZE))
            .find(|&at| u32_at(bytes, at) == Some(END64))
            .ok_or(Error::Malformed("ZIP64 end record not found"))?;
        let size = u64_at(bytes, record + 40).ok_or(malformed)?;
        Ok(Self {
            count: u64_at(bytes, record + 32).ok_or(malformed)?,
            size: usize::try_from(size).map_err(|_| malformed)?,
            offset: u64_at(bytes, record + 48).ok_or(malformed)?,
            end: record,
        })
    }

    fn start(&self, bytes: &[u8]) -> Result<(usize, usize), Error> {
        let recorded = usize::try_from(self.offset).ok();
        if let Some(at) = recorded.filter(|&at| u32_at(bytes, at) == Some(CENTRAL)) {
            return Ok((at, 0));
        }
        let actual = self
            .end
            .checked_sub(self.size)
            .filter(|&at| u32_at(bytes, at) == Some(CENTRAL));
        match (actual, recorded) {
            (Some(at), Some(offset)) if at >= offset => Ok((at, at - offset)),
            _ => Err(Error::Malformed("central directory not found")),
        }
    }
}

fn find_end(bytes: &[u8]) -> Option<usize> {
    let last = bytes.len().checked_sub(END_SIZE)?;
    let first = last.saturating_sub(usize::from(u16::MAX));
    (first..=last).rev().find(|&at| {
        u32_at(bytes, at) == Some(END)
            && u16_at(bytes, at + 20)
                .is_some_and(|comment| at + END_SIZE + usize::from(comment) <= bytes.len())
    })
}

fn local_data(bytes: &[u8], at: u64, shift: usize, size: u64) -> Result<&[u8], Error> {
    let at = usize::try_from(at)
        .ok()
        .and_then(|at| at.checked_add(shift))
        .filter(|&at| u32_at(bytes, at) == Some(LOCAL))
        .ok_or(Error::Malformed("local file header without its signature"))?;
    let lengths = u16_at(bytes, at + 26).zip(u16_at(bytes, at + 28));
    let start =
        lengths.map(|(name, extra)| at + LOCAL_SIZE + usize::from(name) + usize::from(extra));
    start
        .zip(usize::try_from(size).ok())
        .and_then(|(start, size)| bytes.get(start..start.checked_add(size)?))
        .ok_or(Error::Malformed("entry data past the end of the archive"))
}

fn fields(extra: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    let mut rest = extra;
    std::iter::from_fn(move || {
        let id = u16_at(rest, 0)?;
        let len = usize::from(u16_at(rest, 2)?);
        let data = rest.get(4..4 + len)?;
        rest = &rest[4 + len..];
        Some((id, data))
    })
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..)?
        .first_chunk::<2>()
        .map(|value| u16::from_le_bytes(*value))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..)?
        .first_chunk::<4>()
        .map(|value| u32::from_le_bytes(*value))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    bytes
        .get(at..)?
        .first_chunk::<8>()
        .map(|value| u64::from_le_bytes(*value))
}
