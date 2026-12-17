use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::der::Reader;
use crate::{Error, dns};

const OTHER_NAME: u8 = 0xa0;
const RFC822_NAME: u8 = 0x81;
const DNS_NAME: u8 = 0x82;
const X400_ADDRESS: u8 = 0xa3;
const DIRECTORY_NAME: u8 = 0xa4;
const EDI_PARTY_NAME: u8 = 0xa5;
const URI: u8 = 0x86;
const IP_ADDRESS: u8 = 0x87;
const REGISTERED_ID: u8 = 0x88;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerName {
    Dns(String),
    Ip(IpAddr),
}

impl ServerName {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(name) = dns::reference_name(text) {
            return Some(Self::Dns(name.to_owned()));
        }
        parse_ip(text.as_bytes()).map(Self::Ip)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum GeneralName<'a> {
    Dns(&'a [u8]),
    Directory,
    Ip(&'a [u8]),
    Uri,
    Unsupported(u8),
}

impl<'a> GeneralName<'a> {
    pub(crate) fn read(reader: &mut Reader<'a>) -> Result<Self, Error> {
        let (tag, value) = reader.any()?;
        Ok(match tag {
            DNS_NAME => Self::Dns(value),
            DIRECTORY_NAME => Self::Directory,
            IP_ADDRESS => Self::Ip(value),
            URI => Self::Uri,
            OTHER_NAME | RFC822_NAME | X400_ADDRESS | EDI_PARTY_NAME | REGISTERED_ID => {
                Self::Unsupported(tag & 0x1f)
            }
            _ => return Err(Error::BadDer),
        })
    }
}

pub(crate) struct Names<'a> {
    reader: Option<Reader<'a>>,
}

impl<'a> Names<'a> {
    pub(crate) fn new(subject_alt_name: Option<&'a [u8]>) -> Self {
        Self {
            reader: subject_alt_name.map(Reader::new),
        }
    }
}

impl<'a> Iterator for Names<'a> {
    type Item = Result<GeneralName<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let reader = self.reader.as_mut()?;
        if reader.at_end() {
            self.reader = None;
            return None;
        }
        let name = GeneralName::read(reader);
        if name.is_err() {
            self.reader = None;
        }
        Some(name)
    }
}

pub(crate) fn verify(subject_alt_name: Option<&[u8]>, name: &ServerName) -> Result<(), Error> {
    match name {
        ServerName::Dns(reference) => {
            let reference = reference.as_bytes();
            for presented in Names::new(subject_alt_name) {
                if let GeneralName::Dns(presented) = presented?
                    && dns::matches_reference(presented, reference) == Ok(true)
                {
                    return Ok(());
                }
            }
        }
        ServerName::Ip(reference) => {
            let octets = match reference {
                IpAddr::V4(address) => &address.octets()[..],
                IpAddr::V6(address) => &address.octets()[..],
            };
            for presented in Names::new(subject_alt_name) {
                if let GeneralName::Ip(presented) = presented?
                    && presented == octets
                {
                    return Ok(());
                }
            }
        }
    }
    Err(Error::CertNotValidForName)
}

fn parse_ip(text: &[u8]) -> Option<IpAddr> {
    if text.len() <= 15
        && let Some(address) = Parser::new(text).parse_all(Parser::ipv4)
    {
        return Some(IpAddr::V4(address));
    }
    Parser::new(text).parse_all(Parser::ipv6).map(IpAddr::V6)
}

#[derive(Clone, Copy)]
struct Parser<'a> {
    rest: &'a [u8],
}

impl<'a> Parser<'a> {
    const fn new(text: &'a [u8]) -> Self {
        Self { rest: text }
    }

    fn parse_all<T>(mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let value = read(&mut self);
        if self.rest.is_empty() { value } else { None }
    }

    fn atomically<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let saved = self.rest;
        let value = read(self);
        if value.is_none() {
            self.rest = saved;
        }
        value
    }

    fn char(&mut self, expected: u8) -> Option<()> {
        self.atomically(|parser| {
            let (&first, rest) = parser.rest.split_first()?;
            parser.rest = rest;
            (first == expected).then_some(())
        })
    }

    fn separated<T>(
        &mut self,
        separator: u8,
        index: usize,
        read: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        self.atomically(|parser| {
            if index > 0 {
                parser.char(separator)?;
            }
            read(parser)
        })
    }

    fn number(
        &mut self,
        radix: u32,
        max_digits: usize,
        zero_prefix: bool,
        max: u32,
    ) -> Option<u32> {
        self.atomically(|parser| {
            let leading_zero = parser.rest.first() == Some(&b'0');
            let mut value = 0u32;
            let mut digits = 0;
            while let Some(digit) = parser
                .rest
                .first()
                .and_then(|&b| char::from(b).to_digit(radix))
            {
                parser.rest = &parser.rest[1..];
                value = value * radix + digit;
                digits += 1;
                if value > max || digits > max_digits {
                    return None;
                }
            }
            if digits == 0 || (!zero_prefix && leading_zero && digits > 1) {
                None
            } else {
                Some(value)
            }
        })
    }

    fn ipv4(&mut self) -> Option<Ipv4Addr> {
        self.atomically(|parser| {
            let mut octets = [0u8; 4];
            for (index, octet) in octets.iter_mut().enumerate() {
                *octet = parser.separated(b'.', index, |parser| {
                    parser.number(10, 3, false, 0xff).map(|value| value as u8)
                })?;
            }
            Some(Ipv4Addr::from(octets))
        })
    }

    fn groups(&mut self, groups: &mut [u16]) -> (usize, bool) {
        let limit = groups.len();
        for index in 0..limit {
            if index < limit - 1
                && let Some(address) = self.separated(b':', index, Self::ipv4)
            {
                let [a, b, c, d] = address.octets();
                groups[index] = u16::from_be_bytes([a, b]);
                groups[index + 1] = u16::from_be_bytes([c, d]);
                return (index + 2, true);
            }
            match self.separated(b':', index, |parser| {
                parser.number(16, 4, true, 0xffff).map(|value| value as u16)
            }) {
                Some(group) => groups[index] = group,
                None => return (index, false),
            }
        }
        (limit, false)
    }

    fn ipv6(&mut self) -> Option<Ipv6Addr> {
        self.atomically(|parser| {
            let mut head = [0u16; 8];
            let (head_size, head_ipv4) = parser.groups(&mut head);
            if head_size == 8 {
                return Some(Ipv6Addr::from(head));
            }
            if head_ipv4 {
                return None;
            }
            parser.char(b':')?;
            parser.char(b':')?;
            let mut tail = [0u16; 7];
            let limit = 8 - (head_size + 1);
            let (tail_size, _) = parser.groups(&mut tail[..limit]);
            head[8 - tail_size..].copy_from_slice(&tail[..tail_size]);
            Some(Ipv6Addr::from(head))
        })
    }
}
