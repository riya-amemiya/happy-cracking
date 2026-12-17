use std::fmt::Write;

use crate::encode;
use crate::host;
use crate::{HostKind, ParseError, Url};

pub(crate) fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

fn special(scheme: &str) -> bool {
    scheme == "file" || default_port(scheme).is_some()
}

pub(crate) fn parse(input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
    let trimmed = input.trim_matches(|c| c <= ' ');
    if trimmed
        .bytes()
        .any(|byte| matches!(byte, b'\t' | b'\n' | b'\r'))
    {
        resolve(&trimmed.replace(['\t', '\n', '\r'], ""), base)
    } else {
        resolve(trimmed, base)
    }
}

fn scheme_end(input: &[u8]) -> Option<usize> {
    input
        .first()
        .filter(|first| first.is_ascii_alphabetic())
        .and_then(|_| {
            input.iter().position(|&byte| {
                !(byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
            })
        })
        .filter(|&end| input[end] == b':')
}

fn resolve(input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
    let Some(end) = scheme_end(input.as_bytes()) else {
        let base = base.ok_or(ParseError::RelativeUrlWithoutBase)?;
        if base.text.as_bytes().get(base.scheme_end as usize + 1) != Some(&b'/') {
            let fragment = input
                .strip_prefix('#')
                .ok_or(ParseError::RelativeUrlWithCannotBeABaseBase)?;
            let mut draft = Draft::copy(base, input.len());
            draft.text.push_str(
                &base.text[draft.path_start
                    ..base
                        .fragment_start
                        .map_or(base.text.len(), |start| start as usize)],
            );
            return draft.finish(base.query_start.map(|start| start as usize), Some(fragment));
        }
        return if base.scheme() == "file" {
            file(input, Some(base))
        } else {
            relative(input, base)
        };
    };
    let rest = &input[end + 1..];
    if input[..end].eq_ignore_ascii_case("file") {
        return file(rest, base.filter(|base| base.scheme() == "file"));
    }
    let draft = Draft::new(&input[..end], input.len());
    if special(draft.scheme()) {
        let slashes = rest
            .bytes()
            .take_while(|byte| matches!(byte, b'/' | b'\\'))
            .count();
        match base.filter(|base| slashes < 2 && base.scheme() == draft.scheme()) {
            Some(base) => relative(rest, base),
            None => draft.authority(&rest[slashes..], true),
        }
    } else if let Some(rest) = rest.strip_prefix("//") {
        draft.authority(rest, false)
    } else if let Some(rest) = rest.strip_prefix('/') {
        draft.path(rest, false)
    } else {
        draft.opaque(rest)
    }
}

fn relative(input: &str, base: &Url) -> Result<Url, ParseError> {
    let special = special(base.scheme());
    let slash = |byte: Option<&u8>| matches!(byte, Some(b'/')) || (special && byte == Some(&b'\\'));
    let bytes = input.as_bytes();
    if slash(bytes.first()) {
        if special && slash(bytes.get(1)) {
            return Draft::new(base.scheme(), input.len())
                .authority(input[2..].trim_start_matches(['/', '\\']), true);
        }
        if bytes.get(1) == Some(&b'/') {
            return Draft::new(base.scheme(), input.len()).authority(&input[2..], false);
        }
        return Draft::copy(base, input.len()).path(&input[1..], special);
    }
    let mut draft = Draft::copy(base, input.len());
    draft.text.push_str(base.path());
    match bytes.first() {
        None => draft.keep_query(base, None),
        Some(b'#') => draft.keep_query(base, Some(&input[1..])),
        Some(b'?') => draft.tail(input, special),
        Some(_) => {
            shorten(&mut draft.text, draft.path_start, false);
            draft.path(input, special)
        }
    }
}

fn file(input: &str, base: Option<&Url>) -> Result<Url, ParseError> {
    let slash = |byte: Option<&u8>| matches!(byte, Some(b'/' | b'\\'));
    let bytes = input.as_bytes();
    if slash(bytes.first()) && slash(bytes.get(1)) {
        let rest = &input[2..];
        let end = rest
            .bytes()
            .position(|byte| matches!(byte, b'/' | b'\\' | b'?' | b'#'))
            .unwrap_or(rest.len());
        let mut draft = Draft::file(input.len());
        if drive_letter(&rest.as_bytes()[..end]) {
            return draft.path(rest, true);
        }
        if end > 0 {
            draft.host = host::parse(&rest[..end], true, &mut draft.text)?;
        }
        if &draft.text[draft.host_start..] == "localhost" {
            draft.text.truncate(draft.host_start);
            draft.host = HostKind::None;
        }
        draft.host_end = draft.text.len();
        draft.path_start = draft.host_end;
        let rest = &rest[end..];
        return draft.path(rest.strip_prefix(['/', '\\']).unwrap_or(rest), true);
    }
    if slash(bytes.first()) {
        let mut draft = Draft::file(input.len());
        if let Some(base) = base {
            draft.text.push_str(base.host_str().unwrap_or_default());
            draft.host = base.host;
            draft.host_end = draft.text.len();
            draft.path_start = draft.host_end;
            if !starts_with_drive_letter(&bytes[1..])
                && let Some(drive) = base.path().get(..3)
                && normalized_drive(drive.as_bytes())
                && matches!(base.path().as_bytes().get(3), None | Some(b'/'))
            {
                draft.text.push_str(drive);
            }
        }
        return draft.path(&input[1..], true);
    }
    let Some(base) = base else {
        return Draft::file(input.len()).path(input, true);
    };
    let mut draft = Draft::copy(base, input.len());
    match bytes.first() {
        None => {
            draft.text.push_str(base.path());
            draft.keep_query(base, None)
        }
        Some(b'#') => {
            draft.text.push_str(base.path());
            draft.keep_query(base, Some(&input[1..]))
        }
        Some(b'?') => {
            draft.text.push_str(base.path());
            draft.tail(input, true)
        }
        Some(_) => {
            if !starts_with_drive_letter(bytes) {
                draft.text.push_str(base.path());
                shorten(&mut draft.text, draft.path_start, true);
            }
            draft.path(input, true)
        }
    }
}

fn drive_letter(segment: &[u8]) -> bool {
    matches!(segment, [letter, b':' | b'|'] if letter.is_ascii_alphabetic())
}

fn normalized_drive(path: &[u8]) -> bool {
    matches!(path, [b'/', letter, b':'] if letter.is_ascii_alphabetic())
}

fn starts_with_drive_letter(input: &[u8]) -> bool {
    input.get(..2).is_some_and(drive_letter)
        && matches!(input.get(2), None | Some(b'/' | b'\\' | b'?' | b'#'))
}

fn single_dot(segment: &[u8]) -> bool {
    matches!(segment, b"." | [b'%', b'2', b'e' | b'E'])
}

fn double_dot(segment: &[u8]) -> bool {
    match segment {
        [b'.', rest @ ..] | [b'%', b'2', b'e' | b'E', rest @ ..] => single_dot(rest),
        _ => false,
    }
}

fn shorten(text: &mut String, path_start: usize, file: bool) {
    if !(file && normalized_drive(&text.as_bytes()[path_start..]))
        && let Some(at) = text[path_start..].rfind('/')
    {
        text.truncate(path_start + at);
    }
}

struct Draft {
    text: String,
    scheme_end: usize,
    username_end: usize,
    host_start: usize,
    host_end: usize,
    host: HostKind,
    port: Option<u16>,
    path_start: usize,
    authority: bool,
}

impl Draft {
    fn new(scheme: &str, capacity: usize) -> Self {
        let mut text = String::with_capacity(capacity + 8);
        text.push_str(scheme);
        text.make_ascii_lowercase();
        text.push(':');
        let end = text.len();
        Self {
            text,
            scheme_end: scheme.len(),
            username_end: end,
            host_start: end,
            host_end: end,
            host: HostKind::None,
            port: None,
            path_start: end,
            authority: false,
        }
    }

    fn file(capacity: usize) -> Self {
        let mut draft = Self::new("file", capacity);
        draft.slashes();
        draft
    }

    fn copy(base: &Url, capacity: usize) -> Self {
        let end = base.prefix_end();
        let mut text = String::with_capacity(base.text.len() + capacity);
        text.push_str(&base.text[..end]);
        Self {
            text,
            scheme_end: base.scheme_end as usize,
            username_end: base.username_end as usize,
            host_start: base.host_start as usize,
            host_end: base.host_end as usize,
            host: base.host,
            port: base.port,
            path_start: end,
            authority: base.has_authority(),
        }
    }

    fn scheme(&self) -> &str {
        &self.text[..self.scheme_end]
    }

    fn slashes(&mut self) {
        self.text.push_str("//");
        self.authority = true;
        self.username_end = self.text.len();
        self.host_start = self.username_end;
        self.host_end = self.username_end;
        self.path_start = self.username_end;
    }

    fn authority(mut self, input: &str, special: bool) -> Result<Url, ParseError> {
        let end = input
            .bytes()
            .position(|byte| matches!(byte, b'/' | b'?' | b'#') || (special && byte == b'\\'))
            .unwrap_or(input.len());
        let (authority, rest) = input.split_at(end);
        self.slashes();
        let hostport = match authority.rsplit_once('@') {
            Some((_, "")) => return Err(ParseError::EmptyHost),
            Some((credentials, hostport)) => {
                let (username, password) = credentials.split_once(':').unwrap_or((credentials, ""));
                encode::push(&mut self.text, username, &encode::USERINFO);
                self.username_end = self.text.len();
                if !password.is_empty() {
                    self.text.push(':');
                    encode::push(&mut self.text, password, &encode::USERINFO);
                }
                if !(username.is_empty() && password.is_empty()) {
                    self.text.push('@');
                }
                hostport
            }
            None => authority,
        };
        self.host_start = self.text.len();
        let mut inside = false;
        let (name, port) = match hostport.bytes().position(|byte| {
            inside = (inside || byte == b'[') && byte != b']';
            byte == b':' && !inside
        }) {
            Some(colon) => (&hostport[..colon], Some(&hostport[colon + 1..])),
            None => (hostport, None),
        };
        if name.is_empty() {
            if special || port.is_some() {
                return Err(ParseError::EmptyHost);
            }
        } else {
            self.host = host::parse(name, special, &mut self.text)?;
        }
        self.host_end = self.text.len();
        if let Some(port) = port.filter(|port| !port.is_empty()) {
            let number = port
                .bytes()
                .try_fold(0u16, |number, byte| {
                    number
                        .checked_mul(10)?
                        .checked_add(char::from(byte).to_digit(10)? as u16)
                })
                .ok_or(ParseError::InvalidPort)?;
            if default_port(self.scheme()) != Some(number) {
                self.port = Some(number);
                let _ = write!(self.text, ":{number}");
            }
        }
        self.path_start = self.text.len();
        if special {
            self.path(rest.strip_prefix(['/', '\\']).unwrap_or(rest), true)
        } else if let Some(rest) = rest.strip_prefix('/') {
            self.path(rest, false)
        } else {
            self.tail(rest, false)
        }
    }

    fn path(mut self, mut input: &str, special: bool) -> Result<Url, ParseError> {
        let file = self.scheme() == "file";
        loop {
            let end = input
                .bytes()
                .position(|byte| matches!(byte, b'/' | b'?' | b'#') || (special && byte == b'\\'))
                .unwrap_or(input.len());
            let segment = &input[..end];
            let more = matches!(input.as_bytes().get(end), Some(b'/' | b'\\'));
            if double_dot(segment.as_bytes()) {
                shorten(&mut self.text, self.path_start, file);
                if !more {
                    self.text.push('/');
                }
            } else if single_dot(segment.as_bytes()) {
                if !more {
                    self.text.push('/');
                }
            } else if file && self.text.len() == self.path_start && drive_letter(segment.as_bytes())
            {
                self.text.push('/');
                self.text.push_str(&segment[..1]);
                self.text.push(':');
            } else {
                self.text.push('/');
                encode::push(&mut self.text, segment, &encode::PATH);
            }
            if !more {
                return self.tail(&input[end..], special);
            }
            input = &input[end + 1..];
        }
    }

    fn opaque(mut self, input: &str) -> Result<Url, ParseError> {
        let end = input
            .bytes()
            .position(|byte| matches!(byte, b'?' | b'#'))
            .unwrap_or(input.len());
        match input[..end].strip_suffix(' ').filter(|_| end < input.len()) {
            Some(path) => {
                encode::push(&mut self.text, path, &encode::CONTROLS);
                self.text.push_str("%20");
            }
            None => encode::push(&mut self.text, &input[..end], &encode::CONTROLS),
        }
        self.tail(&input[end..], false)
    }

    fn tail(mut self, rest: &str, special: bool) -> Result<Url, ParseError> {
        self.seal();
        let (rest, fragment) = match rest.split_once('#') {
            Some((rest, fragment)) => (rest, Some(fragment)),
            None => (rest, None),
        };
        let query_start = rest.strip_prefix('?').map(|query| {
            let start = self.text.len();
            self.text.push('?');
            encode::push(
                &mut self.text,
                query,
                if special {
                    &encode::SPECIAL_QUERY
                } else {
                    &encode::QUERY
                },
            );
            start
        });
        self.finish(query_start, fragment)
    }

    fn keep_query(mut self, base: &Url, fragment: Option<&str>) -> Result<Url, ParseError> {
        self.seal();
        let query_start = base.query().map(|query| {
            let start = self.text.len();
            self.text.push('?');
            self.text.push_str(query);
            start
        });
        self.finish(query_start, fragment)
    }

    fn seal(&mut self) {
        if !self.authority && self.text[self.path_start..].starts_with("//") {
            self.text.insert_str(self.path_start, "/.");
            self.path_start += 2;
        }
    }

    fn finish(
        mut self,
        query_start: Option<usize>,
        fragment: Option<&str>,
    ) -> Result<Url, ParseError> {
        let fragment_start = fragment.map(|fragment| {
            let start = self.text.len();
            self.text.push('#');
            encode::push(&mut self.text, fragment, &encode::FRAGMENT);
            start
        });
        if u32::try_from(self.text.len()).is_err() {
            return Err(ParseError::Overflow);
        }
        Ok(Url {
            text: self.text,
            scheme_end: self.scheme_end as u32,
            username_end: self.username_end as u32,
            host_start: self.host_start as u32,
            host_end: self.host_end as u32,
            host: self.host,
            port: self.port,
            path_start: self.path_start as u32,
            query_start: query_start.map(|start| start as u32),
            fragment_start: fragment_start.map(|start| start as u32),
        })
    }
}
