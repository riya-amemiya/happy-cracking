use std::io::{self, ErrorKind, Read, Write};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::hash::Hash;
use hc_tls_provider::hmac;
use hc_tls_provider::kx::{Group, KeyShare};
use hc_tls_provider::random;
use hc_tls_provider::verify::Scheme;
use hc_x509::{Certificate, ServerName};

use crate::cache::{Cache, Ticket, Tls12Session};
use crate::codec::{self, Reader};
use crate::record::{
    self, ALERT, APPLICATION_DATA, CHANGE_CIPHER_SPEC, HANDSHAKE, HEADER_LEN, MAX_CIPHERTEXT,
    MAX_TLS13_CIPHERTEXT, Opener, Sealer,
};
use crate::schedule;
use crate::suites::{Auth, SUITES, Suite};
use crate::{Config, Error};

const HELLO_REQUEST: u8 = 0;
const CLIENT_HELLO: u8 = 1;
const SERVER_HELLO: u8 = 2;
const NEW_SESSION_TICKET: u8 = 4;
const ENCRYPTED_EXTENSIONS: u8 = 8;
const CERTIFICATE: u8 = 11;
const SERVER_KEY_EXCHANGE: u8 = 12;
const CERTIFICATE_REQUEST: u8 = 13;
const SERVER_HELLO_DONE: u8 = 14;
const CERTIFICATE_VERIFY: u8 = 15;
const CLIENT_KEY_EXCHANGE: u8 = 16;
const FINISHED: u8 = 20;
const CERTIFICATE_STATUS: u8 = 22;
const KEY_UPDATE: u8 = 24;
const MESSAGE_HASH: u8 = 254;

const EXT_SERVER_NAME: u16 = 0;
const EXT_STATUS_REQUEST: u16 = 5;
const EXT_SUPPORTED_GROUPS: u16 = 10;
const EXT_EC_POINT_FORMATS: u16 = 11;
const EXT_SIGNATURE_ALGORITHMS: u16 = 13;
const EXT_EXTENDED_MASTER_SECRET: u16 = 23;
const EXT_SESSION_TICKET: u16 = 35;
const EXT_PRE_SHARED_KEY: u16 = 41;
const EXT_SUPPORTED_VERSIONS: u16 = 43;
const EXT_COOKIE: u16 = 44;
const EXT_PSK_KEY_EXCHANGE_MODES: u16 = 45;
const EXT_KEY_SHARE: u16 = 51;
const EXT_RENEGOTIATION_INFO: u16 = 0xff01;

const TLS12: u16 = 0x0303;
const TLS13: u16 = 0x0304;
const MAX_HANDSHAKE: usize = 0xffff;
const INPUT_LEN: usize = 4 * (HEADER_LEN + MAX_CIPHERTEXT);
const MAX_TICKET_LIFETIME: u32 = 604_800;

const HRR_RANDOM: [u8; 32] = [
    0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8, 0x91,
    0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8, 0x33, 0x9c,
];

const SENT_EXTENSIONS: [u16; 13] = [
    EXT_SERVER_NAME,
    EXT_EC_POINT_FORMATS,
    EXT_SUPPORTED_GROUPS,
    EXT_SIGNATURE_ALGORITHMS,
    EXT_EXTENDED_MASTER_SECRET,
    EXT_STATUS_REQUEST,
    EXT_SESSION_TICKET,
    EXT_SUPPORTED_VERSIONS,
    EXT_KEY_SHARE,
    EXT_PSK_KEY_EXCHANGE_MODES,
    EXT_COOKIE,
    EXT_PRE_SHARED_KEY,
    EXT_RENEGOTIATION_INFO,
];

const IN_ENCRYPTED_EXTENSIONS: [u16; 2] = [EXT_SERVER_NAME, EXT_SUPPORTED_GROUPS];
const IN_SERVER_HELLO: [u16; 3] = [EXT_KEY_SHARE, EXT_PRE_SHARED_KEY, EXT_SUPPORTED_VERSIONS];
const IN_HELLO_RETRY_REQUEST: [u16; 3] = [EXT_KEY_SHARE, EXT_COOKIE, EXT_SUPPORTED_VERSIONS];
const IN_CERTIFICATE_ENTRY: [u16; 1] = [EXT_STATUS_REQUEST];

enum Fail {
    Io(io::Error),
    Tls(Error),
    Eof,
}

impl From<Error> for Fail {
    fn from(err: Error) -> Self {
        Self::Tls(err)
    }
}

impl From<io::Error> for Fail {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

type Res<T> = Result<T, Fail>;

enum Incoming {
    Message(Vec<u8>),
    ChangeCipherSpec,
}

enum State {
    Start,
    Open,
    Closed,
    Failed,
}

struct Traffic {
    suite: Suite,
    client: Vec<u8>,
    server: Vec<u8>,
    resumption: Vec<u8>,
}

pub struct Stream<S> {
    config: Arc<Config>,
    name: ServerName,
    sock: S,
    input: Vec<u8>,
    filled: usize,
    pos: usize,
    output: Vec<u8>,
    hs: Vec<u8>,
    plain_start: usize,
    plain_end: usize,
    sealer: Sealer,
    opener: Opener,
    state: State,
    traffic: Option<Traffic>,
    version: Option<u16>,
    limit: u64,
    middlebox_ccs: u8,
    close_sent: bool,
}

struct Transcript {
    buffer: Vec<u8>,
    hash: Option<Hash>,
}

impl Transcript {
    fn new() -> Self {
        Self {
            buffer: Vec::with_capacity(1024),
            hash: None,
        }
    }

    fn add(&mut self, msg: &[u8]) {
        match &mut self.hash {
            Some(hash) => hash.update(msg),
            None => self.buffer.extend_from_slice(msg),
        }
    }

    fn start(&mut self, alg: HashAlg) -> Result<(), Error> {
        if self.hash.is_none() {
            let mut hash = Hash::new(alg).ok_or(Error::Internal)?;
            hash.update(&self.buffer);
            self.hash = Some(hash);
            self.buffer = Vec::new();
        }
        Ok(())
    }

    fn retry(&mut self, alg: HashAlg) -> Result<(), Error> {
        let digest = alg.digest(&[&self.buffer]);
        let mut hash = Hash::new(alg).ok_or(Error::Internal)?;
        hash.update(&[
            MESSAGE_HASH,
            0,
            0,
            u8::try_from(digest.len()).map_err(|_| Error::Internal)?,
        ]);
        hash.update(&digest);
        self.hash = Some(hash);
        self.buffer = Vec::new();
        Ok(())
    }

    fn current(&self) -> Result<Vec<u8>, Error> {
        self.hash.as_ref().map(Hash::current).ok_or(Error::Internal)
    }

    fn hash_with(&self, alg: HashAlg, extra: &[u8]) -> Vec<u8> {
        match &self.hash {
            Some(hash) => {
                let mut hash = hash.clone();
                hash.update(extra);
                hash.current()
            }
            None => alg.digest(&[&self.buffer, extra]),
        }
    }
}

struct Offer<'a> {
    random: &'a [u8; 32],
    session_id: &'a [u8],
    share: &'a KeyShare,
    cookie: Option<&'a [u8]>,
    tls12_ticket: &'a [u8],
    psk: Option<(&'a Ticket, u32)>,
}

struct Extensions<'a> {
    list: Vec<(u16, &'a [u8])>,
}

impl<'a> Extensions<'a> {
    fn parse(data: &'a [u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(data);
        let mut list: Vec<(u16, &'a [u8])> = Vec::new();
        while !reader.is_empty() {
            let kind = reader.u16()?;
            let body = reader.vec16()?;
            if list.iter().any(|&(seen, _)| seen == kind) {
                return Err(Error::Decode);
            }
            list.push((kind, body));
        }
        Ok(Self { list })
    }

    fn get(&self, kind: u16) -> Option<&'a [u8]> {
        self.list
            .iter()
            .find(|&&(seen, _)| seen == kind)
            .map(|&(_, body)| body)
    }

    fn has(&self, kind: u16) -> bool {
        self.get(kind).is_some()
    }

    fn check(&self, sni: bool, allowed: &[u16]) -> Result<(), Error> {
        if self
            .list
            .iter()
            .any(|&(kind, _)| !SENT_EXTENSIONS.contains(&kind) || (kind == EXT_SERVER_NAME && !sni))
        {
            return Err(Error::UnsupportedExtension);
        }
        if self.list.iter().all(|(kind, _)| allowed.contains(kind)) {
            Ok(())
        } else {
            Err(Error::IllegalParameter)
        }
    }
}

struct ServerHello<'a> {
    random: [u8; 32],
    session_id: &'a [u8],
    suite: u16,
    extensions: Extensions<'a>,
}

impl<'a> ServerHello<'a> {
    fn parse(body: &'a [u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(body);
        let version = reader.u16()?;
        let mut random = [0u8; 32];
        random.copy_from_slice(reader.take(32)?);
        let session_id = reader.vec8()?;
        let suite = reader.u16()?;
        let compression = reader.u8()?;
        let extensions = if reader.is_empty() {
            Extensions { list: Vec::new() }
        } else {
            Extensions::parse(reader.vec16()?)?
        };
        reader.finish()?;
        if version < TLS12 {
            return Err(Error::ProtocolVersion);
        }
        if compression != 0 || session_id.len() > 32 {
            return Err(Error::IllegalParameter);
        }
        Ok(Self {
            random,
            session_id,
            suite,
            extensions,
        })
    }

    fn version(&self) -> Result<u16, Error> {
        match self.extensions.get(EXT_SUPPORTED_VERSIONS) {
            Some(body) => {
                let mut reader = Reader::new(body);
                let version = reader.u16()?;
                reader.finish()?;
                if version == TLS13 {
                    Ok(TLS13)
                } else {
                    Err(Error::IllegalParameter)
                }
            }
            None => Ok(TLS12),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn fill_random<const N: usize>() -> Result<[u8; N], Error> {
    let mut out = [0u8; N];
    random::fill(&mut out).map_err(|_| Error::Random)?;
    Ok(out)
}

fn equal(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && std::hint::black_box(a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y))) == 0
}

fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + body.len());
    out.push(kind);
    codec::put_u24(&mut out, body.len());
    out.extend_from_slice(body);
    out
}

fn extension(out: &mut Vec<u8>, kind: u16, body: impl FnOnce(&mut Vec<u8>)) {
    codec::put_u16(out, kind);
    let mark = codec::open16(out);
    body(out);
    codec::close16(out, mark);
}

fn client_hello(name: &ServerName, offer: &Offer<'_>) -> Vec<u8> {
    let mut body = Vec::with_capacity(512);
    codec::put_u16(&mut body, TLS12);
    body.extend_from_slice(offer.random);
    codec::put_vec8(&mut body, offer.session_id);
    let suites = codec::open16(&mut body);
    for suite in SUITES {
        codec::put_u16(&mut body, suite.id);
    }
    codec::put_u16(&mut body, 0x00ff);
    codec::close16(&mut body, suites);
    body.extend_from_slice(&[1, 0]);
    let extensions = codec::open16(&mut body);
    if let ServerName::Dns(dns) = name {
        let host = dns.strip_suffix('.').unwrap_or(dns);
        extension(&mut body, EXT_SERVER_NAME, |out| {
            let list = codec::open16(out);
            out.push(0);
            codec::put_vec16(out, host.as_bytes());
            codec::close16(out, list);
        });
    }
    extension(&mut body, EXT_EC_POINT_FORMATS, |out| {
        out.extend_from_slice(&[1, 0]);
    });
    extension(&mut body, EXT_SUPPORTED_GROUPS, |out| {
        let list = codec::open16(out);
        for group in Group::ALL {
            codec::put_u16(out, group.id());
        }
        codec::close16(out, list);
    });
    extension(&mut body, EXT_SIGNATURE_ALGORITHMS, |out| {
        let list = codec::open16(out);
        for scheme in Scheme::ALL {
            codec::put_u16(out, scheme.id());
        }
        codec::close16(out, list);
    });
    extension(&mut body, EXT_EXTENDED_MASTER_SECRET, |_| {});
    extension(&mut body, EXT_STATUS_REQUEST, |out| {
        out.extend_from_slice(&[1, 0, 0, 0, 0]);
    });
    extension(&mut body, EXT_SESSION_TICKET, |out| {
        out.extend_from_slice(offer.tls12_ticket);
    });
    extension(&mut body, EXT_SUPPORTED_VERSIONS, |out| {
        out.extend_from_slice(&[4, 3, 4, 3, 3]);
    });
    extension(&mut body, EXT_KEY_SHARE, |out| {
        let list = codec::open16(out);
        codec::put_u16(out, offer.share.group().id());
        codec::put_vec16(out, offer.share.public());
        codec::close16(out, list);
    });
    extension(&mut body, EXT_PSK_KEY_EXCHANGE_MODES, |out| {
        out.extend_from_slice(&[1, 1]);
    });
    if let Some(cookie) = offer.cookie {
        extension(&mut body, EXT_COOKIE, |out| codec::put_vec16(out, cookie));
    }
    if let Some((ticket, age)) = offer.psk {
        let binder_len = ticket.suite.hash.output_len();
        extension(&mut body, EXT_PRE_SHARED_KEY, |out| {
            let identities = codec::open16(out);
            codec::put_vec16(out, &ticket.identity);
            out.extend_from_slice(&age.to_be_bytes());
            codec::close16(out, identities);
            let binders = codec::open16(out);
            codec::put_vec8(out, &vec![0u8; binder_len]);
            codec::close16(out, binders);
        });
    }
    codec::close16(&mut body, extensions);
    message(CLIENT_HELLO, &body)
}

fn early_secret(alg: HashAlg, psk: Option<&[u8]>) -> Vec<u8> {
    let zeros = vec![0u8; alg.output_len()];
    hmac::hkdf_extract(alg, &[], psk.unwrap_or(&zeros))
}

fn finished_mac(alg: HashAlg, secret: &[u8], hash: &[u8]) -> Vec<u8> {
    let key = schedule::expand_label(alg, secret, b"finished", &[], alg.output_len());
    hmac::sign(alg, &key, &[hash])
}

fn fill_binder(hello: &mut [u8], transcript: &Transcript, ticket: &Ticket) {
    let alg = ticket.suite.hash;
    let len = alg.output_len();
    let truncated = hello.len() - 3 - len;
    let hash = transcript.hash_with(alg, &hello[..truncated]);
    let early = early_secret(alg, Some(&ticket.psk));
    let binder_key =
        schedule::derive_secret(alg, &early, b"res binder", &schedule::empty_hash(alg));
    let binder = finished_mac(alg, &binder_key, &hash);
    let end = hello.len();
    hello[end - len..].copy_from_slice(&binder);
}

fn signature_message(transcript_hash: &[u8]) -> Vec<u8> {
    let mut out = vec![0x20u8; 64];
    out.extend_from_slice(b"TLS 1.3, server CertificateVerify\0");
    out.extend_from_slice(transcript_hash);
    out
}

fn verify_signature(
    leaf: &[u8],
    scheme: Scheme,
    tls13: bool,
    msg: &[u8],
    sig: &[u8],
) -> Result<(), Error> {
    let cert = Certificate::parse(leaf).map_err(Error::Certificate)?;
    let algorithms = scheme.algorithms();
    if tls13 {
        return cert
            .verify_signature(algorithms[0], msg, sig)
            .map_err(|_| Error::BadSignature);
    }
    for algorithm in algorithms {
        match cert.verify_signature(algorithm, msg, sig) {
            Ok(()) => return Ok(()),
            Err(hc_x509::Error::UnsupportedSignatureAlgorithmForPublicKey) => {}
            Err(_) => return Err(Error::BadSignature),
        }
    }
    Err(Error::BadSignature)
}

fn parse_scheme(id: u16, tls13: bool) -> Result<Scheme, Error> {
    let scheme = Scheme::from_id(id).ok_or(Error::IllegalParameter)?;
    if tls13 && !scheme.in_tls13() {
        return Err(Error::IllegalParameter);
    }
    Ok(scheme)
}

fn failed() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "the TLS connection already failed")
}

fn cache_key(name: &ServerName) -> String {
    match name {
        ServerName::Dns(dns) => dns.to_ascii_lowercase(),
        ServerName::Ip(ip) => ip.to_string(),
    }
}

impl<S: Read + Write> Stream<S> {
    pub fn new(config: Arc<Config>, name: ServerName, sock: S) -> Self {
        Self {
            config,
            name,
            sock,
            input: Vec::new(),
            filled: 0,
            pos: 0,
            output: Vec::with_capacity(4096),
            hs: Vec::new(),
            plain_start: 0,
            plain_end: 0,
            sealer: Sealer::Plain,
            opener: Opener::Plain,
            state: State::Start,
            traffic: None,
            version: None,
            limit: u64::MAX,
            middlebox_ccs: 2,
            close_sent: false,
        }
    }

    pub fn get_ref(&self) -> &S {
        &self.sock
    }

    pub fn get_mut(&mut self) -> &mut S {
        &mut self.sock
    }

    pub fn protocol_version(&self) -> Option<u16> {
        self.version
    }

    pub fn send_close_notify(&mut self) -> io::Result<()> {
        if self.close_sent {
            return Ok(());
        }
        if matches!(self.state, State::Failed) {
            return Err(failed());
        }
        self.close_sent = true;
        self.close_notify().map_err(|fail| self.fail(fail))
    }

    pub fn handshake(&mut self) -> io::Result<()> {
        match self.state {
            State::Open | State::Closed => Ok(()),
            State::Failed => Err(failed()),
            State::Start => match self.run_handshake() {
                Ok(()) => {
                    self.state = State::Open;
                    Ok(())
                }
                Err(Fail::Eof) => {
                    self.state = State::Failed;
                    Err(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        "tls handshake eof",
                    ))
                }
                Err(fail) => Err(self.fail(fail)),
            },
        }
    }

    fn fail(&mut self, fail: Fail) -> io::Error {
        self.state = State::Failed;
        match fail {
            Fail::Io(err) => err,
            Fail::Eof => io::Error::new(
                ErrorKind::UnexpectedEof,
                "peer closed connection without sending TLS close_notify",
            ),
            Fail::Tls(err) => {
                if let Some(description) = err.alert() {
                    self.output.clear();
                    if self
                        .sealer
                        .seal(ALERT, &[2, description], &mut self.output)
                        .is_ok()
                    {
                        let _ = self.sock.write_all(&self.output);
                    }
                    self.output.clear();
                }
                io::Error::new(ErrorKind::InvalidData, err)
            }
        }
    }

    fn close_notify(&mut self) -> Res<()> {
        self.sealer.seal(ALERT, &[1, 0], &mut self.output)?;
        self.flush_output()
    }

    fn sni(&self) -> bool {
        matches!(self.name, ServerName::Dns(_))
    }

    fn cache(&self) -> MutexGuard<'_, Cache> {
        self.config
            .cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn flush_output(&mut self) -> Res<()> {
        if !self.output.is_empty() {
            self.sock.write_all(&self.output)?;
            self.output.clear();
        }
        Ok(())
    }

    fn fill(&mut self) -> Res<()> {
        if self.input.is_empty() {
            self.input = vec![0; INPUT_LEN];
        }
        if self.pos == self.filled {
            self.pos = 0;
            self.filled = 0;
        } else if self.pos + HEADER_LEN + MAX_CIPHERTEXT > INPUT_LEN {
            self.input.copy_within(self.pos..self.filled, 0);
            self.filled -= self.pos;
            self.pos = 0;
        }
        let read = loop {
            match self.sock.read(&mut self.input[self.filled..]) {
                Ok(read) => break read,
                Err(err) if err.kind() == ErrorKind::Interrupted => {}
                Err(err) => return Err(err.into()),
            }
        };
        if read == 0 {
            return Err(Fail::Eof);
        }
        self.filled += read;
        Ok(())
    }

    fn read_record(&mut self) -> Res<(u8, usize, usize)> {
        loop {
            let available = &self.input[self.pos..self.filled];
            if available.len() >= HEADER_LEN {
                let typ = available[0];
                if available[1] != 3 {
                    return Err(Error::Decode.into());
                }
                let len = usize::from(u16::from_be_bytes([available[3], available[4]]));
                let max = if self.opener.is_tls13() {
                    MAX_TLS13_CIPHERTEXT
                } else {
                    MAX_CIPHERTEXT
                };
                if len > max {
                    return Err(Error::RecordOverflow.into());
                }
                if available.len() >= HEADER_LEN + len {
                    let start = self.pos + HEADER_LEN;
                    let end = start + len;
                    self.pos = end;
                    if !matches!(
                        typ,
                        CHANGE_CIPHER_SPEC | ALERT | HANDSHAKE | APPLICATION_DATA
                    ) {
                        return Err(Error::UnexpectedMessage.into());
                    }
                    if typ == CHANGE_CIPHER_SPEC
                        && (self.opener.is_tls13() || self.opener.is_plain())
                    {
                        return Ok((typ, start, end));
                    }
                    let (inner, from, to) = self.opener.open(typ, &mut self.input[start..end])?;
                    return Ok((inner, start + from, start + to));
                }
            }
            self.fill()?;
        }
    }

    fn take_message(&mut self) -> Res<Option<Vec<u8>>> {
        if self.hs.len() < 4 {
            return Ok(None);
        }
        let len =
            usize::from(self.hs[1]) << 16 | usize::from(self.hs[2]) << 8 | usize::from(self.hs[3]);
        if len > MAX_HANDSHAKE {
            return Err(Error::MessageTooLarge.into());
        }
        if self.hs.len() < 4 + len {
            return Ok(None);
        }
        let rest = self.hs.split_off(4 + len);
        Ok(Some(std::mem::replace(&mut self.hs, rest)))
    }

    fn alert(&mut self, start: usize, end: usize) -> Res<bool> {
        let body = &self.input[start..end];
        if body.len() != 2 {
            return Err(Error::Decode.into());
        }
        let (level, description) = (body[0], body[1]);
        if description == 0 {
            return Ok(true);
        }
        let tls13 = self.version == Some(TLS13) || self.opener.is_tls13();
        if level == 1 && (!tls13 || description == 90) {
            return Ok(false);
        }
        Err(Error::AlertReceived(description).into())
    }

    fn next(&mut self) -> Res<Incoming> {
        loop {
            if let Some(msg) = self.take_message()? {
                return Ok(Incoming::Message(msg));
            }
            let (typ, start, end) = self.read_record()?;
            match typ {
                HANDSHAKE => {
                    if start == end {
                        return Err(Error::Decode.into());
                    }
                    self.hs.extend_from_slice(&self.input[start..end]);
                }
                CHANGE_CIPHER_SPEC => {
                    if !self.hs.is_empty() || self.input[start..end] != [1] {
                        return Err(Error::UnexpectedMessage.into());
                    }
                    return Ok(Incoming::ChangeCipherSpec);
                }
                ALERT => {
                    if self.alert(start, end)? {
                        return Err(Error::AlertReceived(0).into());
                    }
                }
                _ => return Err(Error::UnexpectedMessage.into()),
            }
        }
    }

    fn expect(&mut self, kind: u8) -> Res<Vec<u8>> {
        match self.next()? {
            Incoming::Message(msg) if msg[0] == kind => Ok(msg),
            _ => Err(Error::UnexpectedMessage.into()),
        }
    }

    fn next13(&mut self) -> Res<Vec<u8>> {
        loop {
            match self.next()? {
                Incoming::Message(msg) => return Ok(msg),
                Incoming::ChangeCipherSpec if self.middlebox_ccs > 0 => self.middlebox_ccs -= 1,
                Incoming::ChangeCipherSpec => return Err(Error::UnexpectedMessage.into()),
            }
        }
    }

    fn expect_ccs(&mut self) -> Res<()> {
        match self.next()? {
            Incoming::ChangeCipherSpec => Ok(()),
            Incoming::Message(_) => Err(Error::UnexpectedMessage.into()),
        }
    }

    fn send_handshake(&mut self, transcript: &mut Transcript, msg: &[u8]) -> Res<()> {
        transcript.add(msg);
        self.sealer.seal(HANDSHAKE, msg, &mut self.output)?;
        Ok(())
    }

    fn verify_chain(&self, certs: &[&[u8]]) -> Result<(), Error> {
        let Some(anchors) = self.config.anchors else {
            return Ok(());
        };
        let (leaf, intermediates) = certs.split_first().ok_or(Error::NoCertificate)?;
        let cert = Certificate::parse(leaf).map_err(Error::Certificate)?;
        cert.verify_for_server(intermediates, anchors, now_ms() / 1000)
            .map_err(Error::Certificate)?;
        cert.verify_name(&self.name).map_err(Error::Certificate)
    }

    fn run_handshake(&mut self) -> Res<()> {
        let key = cache_key(&self.name);
        let now = now_ms();
        let (ticket, tls12, hint) = {
            let mut cache = self.cache();
            let ticket = cache
                .take_ticket(&key)
                .filter(|ticket| !ticket.expired(now));
            let tls12 = if ticket.is_some() {
                None
            } else {
                cache
                    .tls12(&key)
                    .filter(|session| !session.expired(now / 1000))
            };
            (ticket, tls12, cache.kx_hint(&key))
        };
        let random = fill_random::<32>()?;
        let session_id: Vec<u8> = match &tls12 {
            Some(session) if session.ticket.is_empty() => session.session_id.clone(),
            _ => fill_random::<32>()?.to_vec(),
        };
        let tls12_ticket = tls12
            .as_ref()
            .map_or(&[][..], |session| &session.ticket[..]);
        let mut share = hint
            .unwrap_or(Group::X25519)
            .start()
            .map_err(|_| Error::Random)?;
        let mut transcript = Transcript::new();
        let age = |ticket: &Ticket| {
            let elapsed = now.saturating_sub(ticket.received_ms);
            ticket
                .age_add
                .wrapping_add(u32::try_from(elapsed).unwrap_or(u32::MAX))
        };
        let mut hello = client_hello(
            &self.name,
            &Offer {
                random: &random,
                session_id: &session_id,
                share: &share,
                cookie: None,
                tls12_ticket,
                psk: ticket.as_ref().map(|ticket| (ticket, age(ticket))),
            },
        );
        if let Some(ticket) = &ticket {
            fill_binder(&mut hello, &transcript, ticket);
        }
        transcript.add(&hello);
        record::plain(HANDSHAKE, 0x0301, &hello, &mut self.output);
        self.flush_output()?;
        let mut server_hello = self.expect(SERVER_HELLO)?;
        let mut sent_ccs = false;
        let mut retried = None;
        let mut ticket = ticket;
        if server_hello[4..].len() >= 34 && server_hello[6..38] == HRR_RANDOM {
            let retry = ServerHello::parse(&server_hello[4..])?;
            if retry.session_id != session_id.as_slice() || retry.version()? != TLS13 {
                return Err(Error::IllegalParameter.into());
            }
            retry
                .extensions
                .check(self.sni(), &IN_HELLO_RETRY_REQUEST)?;
            let suite = Suite::find(retry.suite)
                .filter(|suite| suite.is_tls13())
                .ok_or(Error::HandshakeFailure)?;
            let cookie = retry.extensions.get(EXT_COOKIE).map(|body| {
                let mut reader = Reader::new(body);
                reader.vec16().map(<[u8]>::to_vec)
            });
            let cookie = cookie.transpose()?;
            let group = match retry.extensions.get(EXT_KEY_SHARE) {
                Some(body) => {
                    let mut reader = Reader::new(body);
                    let id = reader.u16()?;
                    reader.finish()?;
                    let group = Group::from_id(id).ok_or(Error::IllegalParameter)?;
                    if group == share.group() {
                        return Err(Error::IllegalParameter.into());
                    }
                    Some(group)
                }
                None => None,
            };
            if group.is_none() && cookie.is_none() {
                return Err(Error::IllegalParameter.into());
            }
            transcript.retry(suite.hash)?;
            transcript.add(&server_hello);
            if let Some(group) = group {
                share = group.start().map_err(|_| Error::Random)?;
            }
            ticket = ticket.filter(|ticket| ticket.suite.hash == suite.hash);
            let mut hello = client_hello(
                &self.name,
                &Offer {
                    random: &random,
                    session_id: &session_id,
                    share: &share,
                    cookie: cookie.as_deref(),
                    tls12_ticket,
                    psk: ticket.as_ref().map(|ticket| (ticket, age(ticket))),
                },
            );
            if let Some(ticket) = &ticket {
                fill_binder(&mut hello, &transcript, ticket);
            }
            transcript.add(&hello);
            record::plain(CHANGE_CIPHER_SPEC, TLS12, &[1], &mut self.output);
            sent_ccs = true;
            record::plain(HANDSHAKE, TLS12, &hello, &mut self.output);
            self.flush_output()?;
            server_hello = self.next13()?;
            if server_hello[0] != SERVER_HELLO {
                return Err(Error::UnexpectedMessage.into());
            }
            retried = Some(suite);
        }
        let parsed = ServerHello::parse(&server_hello[4..])?;
        if parsed.random == HRR_RANDOM {
            return Err(Error::UnexpectedMessage.into());
        }
        if parsed.version()? == TLS13 {
            self.tls13(Tls13Start {
                transcript,
                server_hello: &server_hello,
                parsed: &parsed,
                session_id: &session_id,
                share: &share,
                ticket: ticket.as_ref(),
                retried,
                sent_ccs,
                key: &key,
            })
        } else {
            if retried.is_some() {
                return Err(Error::IllegalParameter.into());
            }
            self.tls12(Tls12Start {
                transcript,
                server_hello: &server_hello,
                parsed: &parsed,
                client_random: &random,
                session_id: &session_id,
                session: tls12.as_ref(),
                key: &key,
            })
        }
    }

    fn tls13(&mut self, start: Tls13Start<'_>) -> Res<()> {
        let Tls13Start {
            mut transcript,
            server_hello,
            parsed,
            session_id,
            share,
            ticket,
            retried,
            mut sent_ccs,
            key,
        } = start;
        if parsed.session_id != session_id {
            return Err(Error::IllegalParameter.into());
        }
        let suite = Suite::find(parsed.suite)
            .filter(|suite| suite.is_tls13())
            .ok_or(Error::HandshakeFailure)?;
        if retried.is_some_and(|hrr| hrr != suite) {
            return Err(Error::IllegalParameter.into());
        }
        parsed.extensions.check(self.sni(), &IN_SERVER_HELLO)?;
        let shared = {
            let body = parsed
                .extensions
                .get(EXT_KEY_SHARE)
                .ok_or(Error::HandshakeFailure)?;
            let mut reader = Reader::new(body);
            let group = reader.u16()?;
            let public = reader.vec16()?;
            reader.finish()?;
            if group != share.group().id() {
                return Err(Error::IllegalParameter.into());
            }
            share.complete(public).ok_or(Error::IllegalParameter)?
        };
        let psk = match parsed.extensions.get(EXT_PRE_SHARED_KEY) {
            Some(body) => {
                let mut reader = Reader::new(body);
                let selected = reader.u16()?;
                reader.finish()?;
                let ticket = ticket.ok_or(Error::UnsupportedExtension)?;
                if selected != 0 || ticket.suite.hash != suite.hash {
                    return Err(Error::IllegalParameter.into());
                }
                Some(ticket.psk.as_slice())
            }
            None => None,
        };
        let alg = suite.hash;
        transcript.start(alg)?;
        transcript.add(server_hello);
        let group = share.group();
        let early = early_secret(alg, psk);
        let derived = schedule::derive_secret(alg, &early, b"derived", &schedule::empty_hash(alg));
        let handshake_secret = hmac::hkdf_extract(alg, &derived, &shared);
        let hash = transcript.current()?;
        let client_hs = schedule::derive_secret(alg, &handshake_secret, b"c hs traffic", &hash);
        let server_hs = schedule::derive_secret(alg, &handshake_secret, b"s hs traffic", &hash);
        if !self.hs.is_empty() {
            return Err(Error::UnexpectedMessage.into());
        }
        let keys = schedule::traffic_keys(alg, &server_hs, suite.cipher.key_len());
        self.opener = Opener::tls13(suite.cipher, &keys.key, keys.iv)?;
        let encrypted = self.next13()?;
        if encrypted[0] != ENCRYPTED_EXTENSIONS {
            return Err(Error::UnexpectedMessage.into());
        }
        {
            let mut reader = Reader::new(&encrypted[4..]);
            let extensions = Extensions::parse(reader.vec16()?)?;
            reader.finish()?;
            extensions.check(self.sni(), &IN_ENCRYPTED_EXTENSIONS)?;
        }
        transcript.add(&encrypted);
        let mut request_context: Option<Vec<u8>> = None;
        let mut msg = self.next13()?;
        if psk.is_none() {
            if msg[0] == CERTIFICATE_REQUEST {
                let mut reader = Reader::new(&msg[4..]);
                request_context = Some(reader.vec8()?.to_vec());
                Extensions::parse(reader.vec16()?)?;
                reader.finish()?;
                transcript.add(&msg);
                msg = self.next13()?;
            }
            if msg[0] != CERTIFICATE {
                return Err(Error::UnexpectedMessage.into());
            }
            let certs = {
                let mut reader = Reader::new(&msg[4..]);
                if !reader.vec8()?.is_empty() {
                    return Err(Error::IllegalParameter.into());
                }
                let mut list = Reader::new(reader.vec24()?);
                reader.finish()?;
                let mut certs = Vec::new();
                while !list.is_empty() {
                    let cert = list.vec24()?;
                    if cert.is_empty() {
                        return Err(Error::Decode.into());
                    }
                    Extensions::parse(list.vec16()?)?.check(self.sni(), &IN_CERTIFICATE_ENTRY)?;
                    certs.push(cert.to_vec());
                }
                certs
            };
            if certs.is_empty() {
                return Err(Error::NoCertificate.into());
            }
            transcript.add(&msg);
            let verify = self.next13()?;
            if verify[0] != CERTIFICATE_VERIFY {
                return Err(Error::UnexpectedMessage.into());
            }
            let mut reader = Reader::new(&verify[4..]);
            let scheme = parse_scheme(reader.u16()?, true)?;
            let signature = reader.vec16()?;
            reader.finish()?;
            let chain: Vec<&[u8]> = certs.iter().map(Vec::as_slice).collect();
            self.verify_chain(&chain)?;
            let signed = signature_message(&transcript.current()?);
            verify_signature(&certs[0], scheme, true, &signed, signature)?;
            transcript.add(&verify);
            msg = self.next13()?;
        }
        if msg[0] != FINISHED {
            return Err(Error::UnexpectedMessage.into());
        }
        let expected = finished_mac(alg, &server_hs, &transcript.current()?);
        if !equal(&expected, &msg[4..]) {
            return Err(Error::BadFinished.into());
        }
        transcript.add(&msg);
        if !self.hs.is_empty() {
            return Err(Error::UnexpectedMessage.into());
        }
        let server_finished_hash = transcript.current()?;
        let derived = schedule::derive_secret(
            alg,
            &handshake_secret,
            b"derived",
            &schedule::empty_hash(alg),
        );
        let master = hmac::hkdf_extract(alg, &derived, &vec![0u8; alg.output_len()]);
        let client_ap =
            schedule::derive_secret(alg, &master, b"c ap traffic", &server_finished_hash);
        let server_ap =
            schedule::derive_secret(alg, &master, b"s ap traffic", &server_finished_hash);
        if !sent_ccs {
            record::plain(CHANGE_CIPHER_SPEC, TLS12, &[1], &mut self.output);
            sent_ccs = true;
        }
        let keys = schedule::traffic_keys(alg, &client_hs, suite.cipher.key_len());
        self.sealer = Sealer::tls13(suite.cipher, &keys.key, keys.iv)?;
        if let Some(context) = request_context {
            let mut body = Vec::with_capacity(context.len() + 4);
            codec::put_vec8(&mut body, &context);
            codec::put_u24(&mut body, 0);
            self.send_handshake(&mut transcript, &message(CERTIFICATE, &body))?;
        }
        let verify_data = finished_mac(alg, &client_hs, &transcript.current()?);
        self.send_handshake(&mut transcript, &message(FINISHED, &verify_data))?;
        {
            let mut cache = self.cache();
            cache.set_kx_hint(key, group);
            cache.remove_tls12(key);
        }
        let keys = schedule::traffic_keys(alg, &client_ap, suite.cipher.key_len());
        self.sealer = Sealer::tls13(suite.cipher, &keys.key, keys.iv)?;
        let keys = schedule::traffic_keys(alg, &server_ap, suite.cipher.key_len());
        self.opener = Opener::tls13(suite.cipher, &keys.key, keys.iv)?;
        let resumption =
            schedule::derive_secret(alg, &master, b"res master", &transcript.current()?);
        self.flush_output()?;
        debug_assert!(sent_ccs);
        self.traffic = Some(Traffic {
            suite,
            client: client_ap,
            server: server_ap,
            resumption,
        });
        self.limit = suite.cipher.limit();
        self.version = Some(TLS13);
        Ok(())
    }

    fn tls12(&mut self, start: Tls12Start<'_>) -> Res<()> {
        let Tls12Start {
            mut transcript,
            server_hello,
            parsed,
            client_random,
            session_id,
            session,
            key,
        } = start;
        if parsed.random[24..] == *b"DOWNGRD\x01" || parsed.random[24..] == *b"DOWNGRD\x00" {
            return Err(Error::Downgrade.into());
        }
        let suite = Suite::find(parsed.suite)
            .filter(|suite| !suite.is_tls13())
            .ok_or(Error::HandshakeFailure)?;
        parsed.extensions.check(self.sni(), &SENT_EXTENSIONS)?;
        if let Some(body) = parsed.extensions.get(EXT_RENEGOTIATION_INFO)
            && body != [0]
        {
            return Err(Error::HandshakeFailure.into());
        }
        if let Some(body) = parsed.extensions.get(EXT_EC_POINT_FORMATS) {
            let mut reader = Reader::new(body);
            if !reader.vec8()?.contains(&0) {
                return Err(Error::IllegalParameter.into());
            }
        }
        let ems = parsed.extensions.has(EXT_EXTENDED_MASTER_SECRET);
        let ticket_acked = parsed.extensions.has(EXT_SESSION_TICKET);
        let status_acked = parsed.extensions.has(EXT_STATUS_REQUEST);
        let alg = suite.hash;
        transcript.start(alg)?;
        transcript.add(server_hello);
        let server_random = parsed.random;
        let resumed =
            session.filter(|_| !parsed.session_id.is_empty() && parsed.session_id == session_id);
        if let Some(session) = resumed {
            if session.suite != suite || session.ems != ems {
                return Err(Error::IllegalParameter.into());
            }
            let master = session.master.clone();
            let mut ticket = session.ticket.clone();
            let mut lifetime = session.lifetime;
            let mut msg = self.next()?;
            if let Incoming::Message(nst) = &msg {
                if nst[0] != NEW_SESSION_TICKET || !ticket_acked {
                    return Err(Error::UnexpectedMessage.into());
                }
                let mut reader = Reader::new(&nst[4..]);
                lifetime = reader.u32()?;
                ticket = reader.vec16()?.to_vec();
                reader.finish()?;
                transcript.add(nst);
                msg = self.next()?;
            }
            if !matches!(msg, Incoming::ChangeCipherSpec) {
                return Err(Error::UnexpectedMessage.into());
            }
            let (client_sealer, server_opener) =
                tls12_keys(suite, &master, client_random, &server_random)?;
            self.opener = server_opener;
            let finished = match self.expect(FINISHED) {
                Err(Fail::Tls(Error::BadRecordMac)) => {
                    self.cache().remove_tls12(key);
                    return Err(Error::BadRecordMac.into());
                }
                other => other?,
            };
            let expected = schedule::prf(
                alg,
                &master,
                b"server finished",
                &[&transcript.current()?],
                12,
            );
            if !equal(&expected, &finished[4..]) {
                return Err(Error::BadFinished.into());
            }
            transcript.add(&finished);
            record::plain(CHANGE_CIPHER_SPEC, TLS12, &[1], &mut self.output);
            self.sealer = client_sealer;
            let verify_data = schedule::prf(
                alg,
                &master,
                b"client finished",
                &[&transcript.current()?],
                12,
            );
            self.send_handshake(&mut transcript, &message(FINISHED, &verify_data))?;
            self.flush_output()?;
            self.store_tls12(
                key,
                Tls12Session {
                    suite,
                    session_id: parsed.session_id.to_vec(),
                    ticket,
                    master,
                    ems,
                    lifetime,
                    received: now_ms() / 1000,
                },
            );
            self.limit = suite.cipher.limit();
            self.version = Some(TLS12);
            return Ok(());
        }
        let certificate = self.expect(CERTIFICATE)?;
        let certs = {
            let mut reader = Reader::new(&certificate[4..]);
            let mut list = Reader::new(reader.vec24()?);
            reader.finish()?;
            let mut certs = Vec::new();
            while !list.is_empty() {
                let cert = list.vec24()?;
                if cert.is_empty() {
                    return Err(Error::Decode.into());
                }
                certs.push(cert.to_vec());
            }
            certs
        };
        if certs.is_empty() {
            return Err(Error::NoCertificate.into());
        }
        transcript.add(&certificate);
        let mut msg = self.expect_message()?;
        if msg[0] == CERTIFICATE_STATUS && status_acked {
            transcript.add(&msg);
            msg = self.expect_message()?;
        }
        if msg[0] != SERVER_KEY_EXCHANGE {
            return Err(Error::UnexpectedMessage.into());
        }
        let exchange = msg;
        let (group, point, params_len, scheme, signature) = {
            let mut reader = Reader::new(&exchange[4..]);
            if reader.u8()? != 3 {
                return Err(Error::IllegalParameter.into());
            }
            let group = Group::from_id(reader.u16()?).ok_or(Error::IllegalParameter)?;
            let point = reader.vec8()?;
            let params_len = 4 + point.len();
            let scheme = parse_scheme(reader.u16()?, false)?;
            let signature = reader.vec16()?;
            reader.finish()?;
            (
                group,
                point.to_vec(),
                params_len,
                scheme,
                signature.to_vec(),
            )
        };
        if scheme.is_rsa() != (suite.auth == Auth::Rsa) {
            return Err(Error::IllegalParameter.into());
        }
        transcript.add(&exchange);
        let mut msg = self.expect_message()?;
        let mut requested = false;
        if msg[0] == CERTIFICATE_REQUEST {
            requested = true;
            transcript.add(&msg);
            msg = self.expect_message()?;
        }
        if msg[0] != SERVER_HELLO_DONE || msg.len() != 4 {
            return Err(Error::UnexpectedMessage.into());
        }
        transcript.add(&msg);
        let chain: Vec<&[u8]> = certs.iter().map(Vec::as_slice).collect();
        self.verify_chain(&chain)?;
        let mut signed = Vec::with_capacity(64 + params_len);
        signed.extend_from_slice(client_random);
        signed.extend_from_slice(&server_random);
        signed.extend_from_slice(&exchange[4..4 + params_len]);
        verify_signature(&certs[0], scheme, false, &signed, &signature)?;
        let share = group.start().map_err(|_| Error::Random)?;
        let premaster = share.complete(&point).ok_or(Error::IllegalParameter)?;
        if requested {
            self.send_handshake(&mut transcript, &message(CERTIFICATE, &[0, 0, 0]))?;
        }
        let mut body = Vec::with_capacity(1 + share.public().len());
        codec::put_vec8(&mut body, share.public());
        self.send_handshake(&mut transcript, &message(CLIENT_KEY_EXCHANGE, &body))?;
        let master = if ems {
            schedule::prf(
                alg,
                &premaster,
                b"extended master secret",
                &[&transcript.current()?],
                48,
            )
        } else {
            schedule::prf(
                alg,
                &premaster,
                b"master secret",
                &[client_random, &server_random],
                48,
            )
        };
        let (client_sealer, server_opener) =
            tls12_keys(suite, &master, client_random, &server_random)?;
        record::plain(CHANGE_CIPHER_SPEC, TLS12, &[1], &mut self.output);
        self.sealer = client_sealer;
        let verify_data = schedule::prf(
            alg,
            &master,
            b"client finished",
            &[&transcript.current()?],
            12,
        );
        self.send_handshake(&mut transcript, &message(FINISHED, &verify_data))?;
        self.flush_output()?;
        let mut ticket = Vec::new();
        let mut lifetime = 0;
        if ticket_acked {
            let nst = self.expect(NEW_SESSION_TICKET)?;
            let mut reader = Reader::new(&nst[4..]);
            lifetime = reader.u32()?;
            ticket = reader.vec16()?.to_vec();
            reader.finish()?;
            transcript.add(&nst);
        }
        self.expect_ccs()?;
        self.opener = server_opener;
        let finished = self.expect(FINISHED)?;
        let expected = schedule::prf(
            alg,
            &master,
            b"server finished",
            &[&transcript.current()?],
            12,
        );
        if !equal(&expected, &finished[4..]) {
            return Err(Error::BadFinished.into());
        }
        self.store_tls12(
            key,
            Tls12Session {
                suite,
                session_id: parsed.session_id.to_vec(),
                ticket,
                master,
                ems,
                lifetime,
                received: now_ms() / 1000,
            },
        );
        self.limit = suite.cipher.limit();
        self.version = Some(TLS12);
        Ok(())
    }

    fn expect_message(&mut self) -> Res<Vec<u8>> {
        match self.next()? {
            Incoming::Message(msg) => Ok(msg),
            Incoming::ChangeCipherSpec => Err(Error::UnexpectedMessage.into()),
        }
    }

    fn store_tls12(&self, key: &str, session: Tls12Session) {
        if session.session_id.is_empty() && session.ticket.is_empty() {
            return;
        }
        self.cache().set_tls12(key, session);
    }

    fn post_handshake(&mut self, msg: &[u8]) -> Res<()> {
        let Some(traffic) = &mut self.traffic else {
            if msg[0] == HELLO_REQUEST && msg.len() == 4 {
                self.sealer.seal(ALERT, &[1, 100], &mut self.output)?;
                return self.flush_output();
            }
            return Err(Error::UnexpectedMessage.into());
        };
        let alg = traffic.suite.hash;
        match msg[0] {
            NEW_SESSION_TICKET => {
                let mut reader = Reader::new(&msg[4..]);
                let lifetime = reader.u32()?;
                let age_add = reader.u32()?;
                let nonce = reader.vec8()?;
                let ticket = reader.vec16()?;
                Extensions::parse(reader.vec16()?)?;
                reader.finish()?;
                if ticket.is_empty() {
                    return Err(Error::Decode.into());
                }
                if lifetime == 0 {
                    return Ok(());
                }
                let psk = schedule::expand_label(
                    alg,
                    &traffic.resumption,
                    b"resumption",
                    nonce,
                    alg.output_len(),
                );
                let ticket = Ticket {
                    suite: traffic.suite,
                    identity: ticket.to_vec(),
                    psk,
                    age_add,
                    lifetime: lifetime.min(MAX_TICKET_LIFETIME),
                    received_ms: now_ms(),
                };
                let key = cache_key(&self.name);
                self.cache().add_ticket(&key, ticket);
                Ok(())
            }
            KEY_UPDATE => {
                if msg.len() != 5 {
                    return Err(Error::Decode.into());
                }
                if msg[4] > 1 {
                    return Err(Error::IllegalParameter.into());
                }
                if !self.hs.is_empty() {
                    return Err(Error::UnexpectedMessage.into());
                }
                let cipher = traffic.suite.cipher;
                traffic.server = schedule::expand_label(
                    alg,
                    &traffic.server,
                    b"traffic upd",
                    &[],
                    alg.output_len(),
                );
                let keys = schedule::traffic_keys(alg, &traffic.server, cipher.key_len());
                self.opener = Opener::tls13(cipher, &keys.key, keys.iv)?;
                if msg[4] == 1 {
                    self.update_client_keys()?;
                    self.flush_output()?;
                }
                Ok(())
            }
            _ => Err(Error::UnexpectedMessage.into()),
        }
    }

    fn update_client_keys(&mut self) -> Res<()> {
        let traffic = self.traffic.as_mut().ok_or(Error::Internal)?;
        let alg = traffic.suite.hash;
        let cipher = traffic.suite.cipher;
        self.sealer
            .seal(HANDSHAKE, &message(KEY_UPDATE, &[0]), &mut self.output)?;
        traffic.client =
            schedule::expand_label(alg, &traffic.client, b"traffic upd", &[], alg.output_len());
        let keys = schedule::traffic_keys(alg, &traffic.client, cipher.key_len());
        self.sealer = Sealer::tls13(cipher, &keys.key, keys.iv)?;
        Ok(())
    }

    fn read_more(&mut self) -> Res<()> {
        loop {
            if let Some(msg) = self.take_message()? {
                self.post_handshake(&msg)?;
                continue;
            }
            let (typ, start, end) = self.read_record()?;
            match typ {
                APPLICATION_DATA => {
                    if !self.hs.is_empty() {
                        return Err(Error::UnexpectedMessage.into());
                    }
                    self.plain_start = start;
                    self.plain_end = end;
                    if start != end {
                        return Ok(());
                    }
                }
                HANDSHAKE => {
                    if start == end {
                        return Err(Error::Decode.into());
                    }
                    self.hs.extend_from_slice(&self.input[start..end]);
                }
                ALERT => {
                    if self.alert(start, end)? {
                        self.state = State::Closed;
                        return Ok(());
                    }
                }
                _ => return Err(Error::UnexpectedMessage.into()),
            }
        }
    }

    fn write_data(&mut self, data: &[u8]) -> Res<()> {
        if self.sealer.seq() >= self.limit {
            if self.traffic.is_some() {
                self.update_client_keys()?;
            } else {
                return Err(Error::Internal.into());
            }
        }
        self.sealer.seal(APPLICATION_DATA, data, &mut self.output)?;
        self.flush_output()
    }
}

struct Tls13Start<'a> {
    transcript: Transcript,
    server_hello: &'a [u8],
    parsed: &'a ServerHello<'a>,
    session_id: &'a [u8],
    share: &'a KeyShare,
    ticket: Option<&'a Ticket>,
    retried: Option<Suite>,
    sent_ccs: bool,
    key: &'a str,
}

struct Tls12Start<'a> {
    transcript: Transcript,
    server_hello: &'a [u8],
    parsed: &'a ServerHello<'a>,
    client_random: &'a [u8; 32],
    session_id: &'a [u8],
    session: Option<&'a Tls12Session>,
    key: &'a str,
}

fn tls12_keys(
    suite: Suite,
    master: &[u8],
    client_random: &[u8; 32],
    server_random: &[u8; 32],
) -> Result<(Sealer, Opener), Error> {
    let cipher = suite.cipher;
    let key_len = cipher.key_len();
    let iv_len = cipher.tls12_iv_len();
    let explicit_len = cipher.tls12_explicit_len();
    let block = schedule::prf(
        suite.hash,
        master,
        b"key expansion",
        &[server_random, client_random],
        2 * key_len + 2 * iv_len + explicit_len,
    );
    let (client_key, rest) = block.split_at(key_len);
    let (server_key, rest) = rest.split_at(key_len);
    let (client_iv, rest) = rest.split_at(iv_len);
    let (server_iv, extra) = rest.split_at(iv_len);
    Ok((
        Sealer::tls12(cipher, client_key, client_iv, extra)?,
        Opener::tls12(cipher, server_key, server_iv)?,
    ))
}

impl<S: Read + Write> Read for Stream<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.handshake()?;
        loop {
            if self.plain_start < self.plain_end {
                let len = buf.len().min(self.plain_end - self.plain_start);
                buf[..len].copy_from_slice(&self.input[self.plain_start..self.plain_start + len]);
                self.plain_start += len;
                return Ok(len);
            }
            match self.state {
                State::Closed => return Ok(0),
                State::Failed => return Err(failed()),
                State::Start | State::Open => {}
            }
            if buf.is_empty() {
                return Ok(0);
            }
            if let Err(fail) = self.read_more() {
                return Err(self.fail(fail));
            }
        }
    }
}

impl<S: Read + Write> Write for Stream<S> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.handshake()?;
        if self.close_sent {
            return Err(io::Error::new(
                ErrorKind::BrokenPipe,
                "close_notify was already sent",
            ));
        }
        if buf.is_empty() {
            return Ok(0);
        }
        match self.write_data(buf) {
            Ok(()) => Ok(buf.len()),
            Err(fail) => Err(self.fail(fail)),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.sock.flush()
    }
}
