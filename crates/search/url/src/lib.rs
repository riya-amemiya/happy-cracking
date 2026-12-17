mod encode;
mod host;
mod idna;
mod parse;
mod punycode;
#[cfg(test)]
mod tests;

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ParseError {
    EmptyHost,
    IdnaError,
    InvalidPort,
    InvalidIpv4Address,
    InvalidIpv6Address,
    InvalidDomainCharacter,
    RelativeUrlWithoutBase,
    RelativeUrlWithCannotBeABaseBase,
    Overflow,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyHost => "empty host",
            Self::IdnaError => "invalid international domain name",
            Self::InvalidPort => "invalid port number",
            Self::InvalidIpv4Address => "invalid IPv4 address",
            Self::InvalidIpv6Address => "invalid IPv6 address",
            Self::InvalidDomainCharacter => "invalid domain character",
            Self::RelativeUrlWithoutBase => "relative URL without a base",
            Self::RelativeUrlWithCannotBeABaseBase => "relative URL with a cannot-be-a-base base",
            Self::Overflow => "URLs more than 4 GB are not supported",
        })
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Host<'a> {
    Domain(&'a str),
    Ipv4(Ipv4Addr),
    Ipv6(Ipv6Addr),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum HostKind {
    None,
    Domain,
    Ipv4(Ipv4Addr),
    Ipv6(Ipv6Addr),
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Url {
    pub(crate) text: String,
    pub(crate) scheme_end: u32,
    pub(crate) username_end: u32,
    pub(crate) host_start: u32,
    pub(crate) host_end: u32,
    pub(crate) host: HostKind,
    pub(crate) port: Option<u16>,
    pub(crate) path_start: u32,
    pub(crate) query_start: Option<u32>,
    pub(crate) fragment_start: Option<u32>,
}

impl Url {
    pub fn parse(input: &str) -> Result<Self, ParseError> {
        parse::parse(input, None)
    }

    pub fn join(&self, input: &str) -> Result<Self, ParseError> {
        parse::parse(input, Some(self))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn scheme(&self) -> &str {
        &self.text[..self.scheme_end as usize]
    }

    #[must_use]
    pub fn username(&self) -> &str {
        self.text
            .get(self.scheme_end as usize + 3..self.username_end as usize)
            .unwrap_or_default()
    }

    #[must_use]
    pub fn password(&self) -> Option<&str> {
        (self.username_end < self.host_start
            && self.text.as_bytes()[self.username_end as usize] == b':')
            .then(|| &self.text[self.username_end as usize + 1..self.host_start as usize - 1])
    }

    #[must_use]
    pub fn host_str(&self) -> Option<&str> {
        (self.host != HostKind::None)
            .then(|| &self.text[self.host_start as usize..self.host_end as usize])
    }

    #[must_use]
    pub fn host(&self) -> Option<Host<'_>> {
        match self.host {
            HostKind::None => None,
            HostKind::Domain => Some(Host::Domain(
                &self.text[self.host_start as usize..self.host_end as usize],
            )),
            HostKind::Ipv4(address) => Some(Host::Ipv4(address)),
            HostKind::Ipv6(address) => Some(Host::Ipv6(address)),
        }
    }

    #[must_use]
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    #[must_use]
    pub fn port_or_known_default(&self) -> Option<u16> {
        self.port.or_else(|| parse::default_port(self.scheme()))
    }

    #[must_use]
    pub fn path(&self) -> &str {
        &self.text[self.path_start as usize..self.path_end()]
    }

    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.query_start
            .map(|start| &self.text[start as usize + 1..self.query_end()])
    }

    #[must_use]
    pub fn fragment(&self) -> Option<&str> {
        self.fragment_start
            .map(|start| &self.text[start as usize + 1..])
    }

    pub fn set_username(&mut self, username: &str) -> bool {
        if self.keeps_credentials() {
            return false;
        }
        let from = self.scheme_end as usize + 3;
        let to = self.username_end as usize;
        let after = self.host_start as usize - to;
        let mut with = String::new();
        encode::push(&mut with, username, &encode::USERINFO);
        let named = with.len();
        if after == 0 && named > 0 {
            with.push('@');
        }
        let done = self.splice(from, to + usize::from(after == 1 && named == 0), &with);
        if done {
            self.username_end = (from + named) as u32;
        }
        done
    }

    pub fn set_password(&mut self, password: Option<&str>) -> bool {
        if self.keeps_credentials() {
            return false;
        }
        let from = self.username_end as usize;
        let to = self.host_start as usize;
        match password.filter(|password| !password.is_empty()) {
            Some(password) => {
                let mut with = String::with_capacity(password.len() + 2);
                with.push(':');
                encode::push(&mut with, password, &encode::USERINFO);
                with.push('@');
                self.splice(from, to, &with)
            }
            None if from > self.scheme_end as usize + 3 => self.splice(from, to, "@"),
            None => self.splice(from, to, ""),
        }
    }

    fn keeps_credentials(&self) -> bool {
        self.host_str().is_none_or(str::is_empty) || self.scheme() == "file"
    }

    fn splice(&mut self, from: usize, to: usize, with: &str) -> bool {
        if u32::try_from(self.text.len() - (to - from) + with.len()).is_err() {
            return false;
        }
        self.text.replace_range(from..to, with);
        let moved = |at: u32| (at as usize - to + from + with.len()) as u32;
        self.host_start = moved(self.host_start);
        self.host_end = moved(self.host_end);
        self.path_start = moved(self.path_start);
        self.query_start = self.query_start.map(moved);
        self.fragment_start = self.fragment_start.map(moved);
        true
    }

    pub(crate) fn has_authority(&self) -> bool {
        self.text[self.scheme_end as usize..].starts_with("://")
    }

    pub(crate) fn prefix_end(&self) -> usize {
        if self.has_authority() {
            self.path_start as usize
        } else {
            self.scheme_end as usize + 1
        }
    }

    fn query_end(&self) -> usize {
        self.fragment_start
            .map_or(self.text.len(), |start| start as usize)
    }

    fn path_end(&self) -> usize {
        self.query_start
            .map_or_else(|| self.query_end(), |start| start as usize)
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.text, f)
    }
}
