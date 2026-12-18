#![cfg(unix)]

use std::io::{self, ErrorKind, Read, Write};
use std::net::IpAddr;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use hc_tls::{Config, Error, ServerName, Stream};
use hc_tls_provider::aead::{Aead, TAG_LEN};
use hc_tls_provider::digest::HashAlg;
use hc_tls_provider::hmac;
use hc_tls_provider::kx::{Group, KeyShare};
use hc_tls_provider::nist::p256;

const SERVER_CERTIFICATE: &[u8] = include_bytes!("data/server.der");
const R_TIMES_KEY: [u8; 32] = [
    0x1f, 0x39, 0x26, 0xee, 0x06, 0x8d, 0x60, 0x95, 0x96, 0xfd, 0x4a, 0x49, 0xe2, 0x41, 0x81, 0x18,
    0x97, 0x87, 0x40, 0xcd, 0xeb, 0xe5, 0x9d, 0xb3, 0x17, 0x3a, 0xa4, 0xfd, 0x80, 0xb2, 0x18, 0x29,
];
const HRR_RANDOM: [u8; 32] = [
    0xcf, 0x21, 0xad, 0x74, 0xe5, 0x9a, 0x61, 0x11, 0xbe, 0x1d, 0x8c, 0x02, 0x1e, 0x65, 0xb8, 0x91,
    0xc2, 0xa2, 0x11, 0x16, 0x7a, 0xbb, 0x8c, 0x5e, 0x07, 0x9e, 0x09, 0xe2, 0xc8, 0xa8, 0x33, 0x9c,
];
const SERVER_RANDOM: [u8; 32] = [0x42; 32];
const SESSION_ID: [u8; 32] = [0x5e; 32];
const HOST: &str = "flag.ctf.example";
const CLIENT_DATA: &[u8] = b"flag{client}";
const SERVER_DATA: &[u8] = b"flag{server}";
const TICKET: &[u8] = b"flag{ticket}";
const RENEWED_TICKET: &[u8] = b"flag{renewed}";
const TICKET_NONCE: [u8; 2] = [0, 1];
const TICKET_LIFETIME: u32 = 7200;
const AGE_ADD: u32 = 0x5eed_f1a6;
const MAX_FRAGMENT: usize = 16_384;
const ECDSA_SECP256R1_SHA256: u16 = 0x0403;
const TIMEOUT: Duration = Duration::from_secs(30);

const CHANGE_CIPHER_SPEC: u8 = 20;
const ALERT: u8 = 21;
const HANDSHAKE: u8 = 22;
const APPLICATION_DATA: u8 = 23;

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
const KEY_UPDATE: u8 = 24;
const MESSAGE_HASH: u8 = 254;

const SERVER_NAME: u16 = 0;
const STATUS_REQUEST: u16 = 5;
const SUPPORTED_GROUPS: u16 = 10;
const EC_POINT_FORMATS: u16 = 11;
const SIGNATURE_ALGORITHMS: u16 = 13;
const APPLICATION_LAYER_PROTOCOL_NEGOTIATION: u16 = 16;
const SIGNED_CERTIFICATE_TIMESTAMP: u16 = 18;
const EXTENDED_MASTER_SECRET: u16 = 23;
const SESSION_TICKET: u16 = 35;
const PRE_SHARED_KEY: u16 = 41;
const SUPPORTED_VERSIONS: u16 = 43;
const COOKIE: u16 = 44;
const KEY_SHARE: u16 = 51;
const RENEGOTIATION_INFO: u16 = 0xff01;

#[derive(Clone, Copy)]
struct Suite {
    id: u16,
    alg: HashAlg,
    key_len: usize,
    chacha: bool,
}

impl Suite {
    fn aead(self, key: &[u8]) -> Aead {
        let aead = if self.chacha {
            Aead::chacha20_poly1305(key)
        } else {
            Aead::aes_gcm(key)
        };
        aead.expect("the key fits the cipher")
    }

    fn iv_len(self) -> usize {
        if self.chacha { 12 } else { 4 }
    }
}

const TLS_AES_128_GCM_SHA256: Suite = Suite {
    id: 0x1301,
    alg: HashAlg::Sha256,
    key_len: 16,
    chacha: false,
};
const TLS_AES_256_GCM_SHA384: Suite = Suite {
    id: 0x1302,
    alg: HashAlg::Sha384,
    key_len: 32,
    chacha: false,
};
const TLS_CHACHA20_POLY1305_SHA256: Suite = Suite {
    id: 0x1303,
    alg: HashAlg::Sha256,
    key_len: 32,
    chacha: true,
};
const ECDHE_ECDSA_AES_128_GCM_SHA256: Suite = Suite {
    id: 0xc02b,
    alg: HashAlg::Sha256,
    key_len: 16,
    chacha: false,
};
const ECDHE_ECDSA_AES_256_GCM_SHA384: Suite = Suite {
    id: 0xc02c,
    alg: HashAlg::Sha384,
    key_len: 32,
    chacha: false,
};
const ECDHE_ECDSA_CHACHA20_POLY1305_SHA256: Suite = Suite {
    id: 0xcca9,
    alg: HashAlg::Sha256,
    key_len: 32,
    chacha: true,
};

fn vec8(data: &[u8]) -> Vec<u8> {
    let mut out = vec![u8::try_from(data.len()).expect("a vector of at most 255 bytes")];
    out.extend_from_slice(data);
    out
}

fn vec16(data: &[u8]) -> Vec<u8> {
    let len = u16::try_from(data.len()).expect("a vector of at most 65535 bytes");
    let mut out = len.to_be_bytes().to_vec();
    out.extend_from_slice(data);
    out
}

fn vec24(data: &[u8]) -> Vec<u8> {
    let len = u32::try_from(data.len()).expect("a vector of at most 2^24 - 1 bytes");
    let mut out = len.to_be_bytes()[1..].to_vec();
    out.extend_from_slice(data);
    out
}

fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend(vec24(body));
    out
}

fn extension(kind: u16, body: &[u8]) -> Vec<u8> {
    let mut out = kind.to_be_bytes().to_vec();
    out.extend(vec16(body));
    out
}

fn header(typ: u8, len: usize) -> [u8; 5] {
    let [high, low] = u16::try_from(len)
        .expect("a record of at most 65535 bytes")
        .to_be_bytes();
    [typ, 3, 3, high, low]
}

fn list16(data: &[u8]) -> Vec<u16> {
    let mut list = Cursor::new(Cursor::new(data).vec16());
    let mut out = Vec::new();
    while !list.is_empty() {
        out.push(list.u16());
    }
    out
}

struct Cursor<'a> {
    data: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    fn take(&mut self, len: usize) -> &'a [u8] {
        let (head, rest) = self.data.split_at(len);
        self.data = rest;
        head
    }

    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }

    fn u16(&mut self) -> u16 {
        let bytes = self.take(2);
        u16::from_be_bytes([bytes[0], bytes[1]])
    }

    fn u32(&mut self) -> u32 {
        let bytes = self.take(4);
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    fn vec8(&mut self) -> &'a [u8] {
        let len = usize::from(self.u8());
        self.take(len)
    }

    fn vec16(&mut self) -> &'a [u8] {
        let len = usize::from(self.u16());
        self.take(len)
    }
}

struct Psk {
    identity: Vec<u8>,
    age: u32,
    binder: Vec<u8>,
    truncated: Vec<u8>,
}

struct Hello {
    message: Vec<u8>,
    random: Vec<u8>,
    session_id: Vec<u8>,
    suites: Vec<u16>,
    extensions: Vec<(u16, Vec<u8>)>,
}

impl Hello {
    fn read(peer: &mut Peer) -> Self {
        let message = peer.receive_handshake();
        assert_eq!(message[0], CLIENT_HELLO, "the client sends a ClientHello");
        let mut cursor = Cursor::new(&message[4..]);
        cursor.u16();
        let random = cursor.take(32).to_vec();
        let session_id = cursor.vec8().to_vec();
        let mut list = Cursor::new(cursor.vec16());
        let mut suites = Vec::new();
        while !list.is_empty() {
            suites.push(list.u16());
        }
        cursor.vec8();
        let mut list = Cursor::new(cursor.vec16());
        let mut extensions = Vec::new();
        while !list.is_empty() {
            let kind = list.u16();
            extensions.push((kind, list.vec16().to_vec()));
        }
        Self {
            message,
            random,
            session_id,
            suites,
            extensions,
        }
    }

    fn extension(&self, kind: u16) -> Option<&[u8]> {
        self.extensions
            .iter()
            .find(|(seen, _)| *seen == kind)
            .map(|(_, body)| body.as_slice())
    }

    fn key_shares(&self) -> Vec<(u16, Vec<u8>)> {
        let body = self.extension(KEY_SHARE).expect("a key_share extension");
        let mut list = Cursor::new(Cursor::new(body).vec16());
        let mut shares = Vec::new();
        while !list.is_empty() {
            let group = list.u16();
            shares.push((group, list.vec16().to_vec()));
        }
        shares
    }

    fn key_share(&self, group: Group) -> Vec<u8> {
        self.key_shares()
            .into_iter()
            .find(|(id, _)| *id == group.id())
            .map(|(_, key)| key)
            .expect("a key share of the group")
    }

    fn psk(&self) -> Psk {
        let body = self
            .extension(PRE_SHARED_KEY)
            .expect("a pre_shared_key extension");
        let mut cursor = Cursor::new(body);
        let mut identities = Cursor::new(cursor.vec16());
        let identity = identities.vec16().to_vec();
        let age = identities.u32();
        let binders = cursor.vec16();
        let binder = Cursor::new(binders).vec8().to_vec();
        let truncated = self.message[..self.message.len() - 2 - binders.len()].to_vec();
        Psk {
            identity,
            age,
            binder,
            truncated,
        }
    }
}

fn share_sizes(hello: &Hello) -> Vec<(u16, usize)> {
    hello
        .key_shares()
        .iter()
        .map(|(group, key)| (*group, key.len()))
        .collect()
}

fn nonce(iv: &[u8; 12], seq: u64) -> [u8; 12] {
    let mut out = *iv;
    for (byte, seq_byte) in out[4..].iter_mut().zip(seq.to_be_bytes()) {
        *byte ^= seq_byte;
    }
    out
}

fn tls12_aad(seq: u64, typ: u8, len: usize) -> Vec<u8> {
    let mut aad = seq.to_be_bytes().to_vec();
    aad.extend_from_slice(&[typ, 3, 3]);
    aad.extend_from_slice(
        &u16::try_from(len)
            .expect("a record of at most 65535 bytes")
            .to_be_bytes(),
    );
    aad
}

enum Keys {
    Plain,
    Tls13 {
        aead: Aead,
        iv: [u8; 12],
        seq: u64,
    },
    Tls12 {
        aead: Aead,
        iv: [u8; 12],
        explicit: bool,
        seq: u64,
    },
}

impl Keys {
    fn tls13(suite: Suite, secret: &[u8]) -> Self {
        let key = expand_label(suite.alg, secret, b"key", &[], suite.key_len);
        let iv = expand_label(suite.alg, secret, b"iv", &[], 12);
        Self::Tls13 {
            aead: suite.aead(&key),
            iv: iv.try_into().expect("a 12 byte iv"),
            seq: 0,
        }
    }

    fn tls12(suite: Suite, key: &[u8], salt: &[u8]) -> Self {
        let mut iv = [0u8; 12];
        iv[..salt.len()].copy_from_slice(salt);
        Self::Tls12 {
            aead: suite.aead(key),
            iv,
            explicit: !suite.chacha,
            seq: 0,
        }
    }

    fn seal(&mut self, typ: u8, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Plain => [header(typ, data.len()).as_slice(), data].concat(),
            Self::Tls13 { aead, iv, seq } => {
                let mut body = data.to_vec();
                body.push(typ);
                let head = header(APPLICATION_DATA, body.len() + TAG_LEN);
                let tag = aead.seal(&nonce(iv, *seq), &head, &mut body);
                *seq += 1;
                [head.as_slice(), body.as_slice(), tag.as_slice()].concat()
            }
            Self::Tls12 {
                aead,
                iv,
                explicit,
                seq,
            } => {
                let counter_nonce = nonce(iv, *seq);
                let mut body = data.to_vec();
                let tag = aead.seal(&counter_nonce, &tls12_aad(*seq, typ, data.len()), &mut body);
                *seq += 1;
                let explicit_nonce: &[u8] = if *explicit { &counter_nonce[4..] } else { &[] };
                let head = header(typ, explicit_nonce.len() + body.len() + TAG_LEN);
                [
                    head.as_slice(),
                    explicit_nonce,
                    body.as_slice(),
                    tag.as_slice(),
                ]
                .concat()
            }
        }
    }

    fn open(&mut self, typ: u8, mut body: Vec<u8>) -> (u8, Vec<u8>) {
        match self {
            Self::Plain => (typ, body),
            Self::Tls13 { aead, iv, seq } => {
                assert_eq!(typ, APPLICATION_DATA, "the client encrypts every record");
                let head = header(APPLICATION_DATA, body.len());
                let text = aead
                    .open_appended(&nonce(iv, *seq), &head, &mut body)
                    .expect("the client record decrypts");
                *seq += 1;
                let end = text
                    .iter()
                    .rposition(|&byte| byte != 0)
                    .expect("an inner content type");
                (text[end], text[..end].to_vec())
            }
            Self::Tls12 {
                aead,
                iv,
                explicit,
                seq,
            } => {
                let (counter_nonce, start) = if *explicit {
                    let mut full = *iv;
                    full[4..].copy_from_slice(&body[..8]);
                    (full, 8)
                } else {
                    (nonce(iv, *seq), 0)
                };
                let aad = tls12_aad(*seq, typ, body.len() - start - TAG_LEN);
                let text = aead
                    .open_appended(&counter_nonce, &aad, &mut body[start..])
                    .expect("the client record decrypts");
                *seq += 1;
                (typ, text.to_vec())
            }
        }
    }
}

struct Peer {
    sock: UnixStream,
    pending: Vec<u8>,
    transcript: Vec<u8>,
    seal: Keys,
    open: Keys,
}

impl Peer {
    fn new(sock: UnixStream) -> Self {
        Self {
            sock,
            pending: Vec::new(),
            transcript: Vec::new(),
            seal: Keys::Plain,
            open: Keys::Plain,
        }
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.sock.write_all(bytes).expect("the server writes");
    }

    fn send(&mut self, typ: u8, data: &[u8]) {
        let record = self.seal.seal(typ, data);
        self.raw(&record);
    }

    fn send_handshake(&mut self, message: &[u8]) {
        self.transcript.extend_from_slice(message);
        self.send(HANDSHAKE, message);
    }

    fn send_ccs(&mut self) {
        self.raw(&[CHANGE_CIPHER_SPEC, 3, 3, 0, 1, 1]);
    }

    fn transcript_hash(&self, alg: HashAlg) -> Vec<u8> {
        alg.digest(&[&self.transcript])
    }

    fn record(&mut self) -> (u8, Vec<u8>) {
        let mut head = [0u8; 5];
        self.sock
            .read_exact(&mut head)
            .expect("the client sends a record header");
        let mut body = vec![0u8; usize::from(u16::from_be_bytes([head[3], head[4]]))];
        self.sock
            .read_exact(&mut body)
            .expect("the client sends the record body");
        if head[0] == CHANGE_CIPHER_SPEC {
            return (CHANGE_CIPHER_SPEC, body);
        }
        self.open.open(head[0], body)
    }

    fn expect_ccs(&mut self) {
        assert_eq!(
            self.record(),
            (CHANGE_CIPHER_SPEC, vec![1]),
            "the client sends ChangeCipherSpec"
        );
    }

    fn message(&mut self) -> Vec<u8> {
        loop {
            if self.pending.len() >= 4 {
                let len = usize::from(self.pending[1]) << 16
                    | usize::from(self.pending[2]) << 8
                    | usize::from(self.pending[3]);
                if self.pending.len() >= 4 + len {
                    let rest = self.pending.split_off(4 + len);
                    return std::mem::replace(&mut self.pending, rest);
                }
            }
            let (typ, body) = self.record();
            if typ != CHANGE_CIPHER_SPEC {
                assert_eq!(typ, HANDSHAKE, "the client sends a handshake record");
                self.pending.extend_from_slice(&body);
            }
        }
    }

    fn receive_handshake(&mut self) -> Vec<u8> {
        let message = self.message();
        self.transcript.extend_from_slice(&message);
        message
    }

    fn data(&mut self) -> Vec<u8> {
        let (typ, body) = self.record();
        assert_eq!(typ, APPLICATION_DATA, "the client sends application data");
        body
    }
}

fn expand_label(alg: HashAlg, secret: &[u8], label: &[u8], context: &[u8], len: usize) -> Vec<u8> {
    let mut info = u16::try_from(len)
        .expect("a label output of at most 65535 bytes")
        .to_be_bytes()
        .to_vec();
    info.extend(vec8(&[b"tls13 ".as_slice(), label].concat()));
    info.extend(vec8(context));
    hmac::hkdf_expand(alg, secret, &[&info], len)
}

fn derive_secret(alg: HashAlg, secret: &[u8], label: &[u8], transcript_hash: &[u8]) -> Vec<u8> {
    expand_label(alg, secret, label, transcript_hash, alg.output_len())
}

fn extract(alg: HashAlg, salt: &[u8], ikm: &[u8]) -> Vec<u8> {
    hmac::sign(alg, salt, &[ikm])
}

fn zeros(alg: HashAlg) -> Vec<u8> {
    vec![0u8; alg.output_len()]
}

fn empty_hash(alg: HashAlg) -> Vec<u8> {
    alg.digest(&[])
}

fn finished(alg: HashAlg, secret: &[u8], transcript_hash: &[u8]) -> Vec<u8> {
    let key = expand_label(alg, secret, b"finished", &[], alg.output_len());
    hmac::sign(alg, &key, &[transcript_hash])
}

fn update_secret(alg: HashAlg, secret: &[u8]) -> Vec<u8> {
    expand_label(alg, secret, b"traffic upd", &[], alg.output_len())
}

fn binder(alg: HashAlg, psk: &[u8], truncated: &[u8]) -> Vec<u8> {
    let early = extract(alg, &[], psk);
    let key = derive_secret(alg, &early, b"res binder", &empty_hash(alg));
    finished(alg, &key, &alg.digest(&[truncated]))
}

fn prf(alg: HashAlg, secret: &[u8], label: &[u8], seed: &[u8], len: usize) -> Vec<u8> {
    let labeled = [label, seed].concat();
    let mut a = hmac::sign(alg, secret, &[&labeled]);
    let mut out = Vec::new();
    while out.len() < len {
        out.extend(hmac::sign(alg, secret, &[&a, &labeled]));
        a = hmac::sign(alg, secret, &[&a]);
    }
    out.truncate(len);
    out
}

fn subtract(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut difference = vec![0u8; a.len()];
    let mut borrow = 0i16;
    for ((digit, x), y) in difference
        .iter_mut()
        .rev()
        .zip(a.iter().rev())
        .zip(b.iter().rev())
    {
        let value = i16::from(*x) - i16::from(*y) - borrow;
        *digit = value.rem_euclid(256) as u8;
        borrow = i16::from(value < 0);
    }
    difference
}

fn add_mod(a: &[u8], b: &[u8], modulus: &[u8]) -> Vec<u8> {
    let mut sum = vec![0u8; a.len() + 1];
    let mut carry = 0u16;
    for ((digit, x), y) in sum.iter_mut().rev().zip(a.iter().rev()).zip(b.iter().rev()) {
        let total = u16::from(*x) + u16::from(*y) + carry;
        *digit = total as u8;
        carry = total >> 8;
    }
    sum[0] = carry as u8;
    let mut wide = vec![0u8];
    wide.extend_from_slice(modulus);
    while sum >= wide {
        sum = subtract(&sum, &wide);
    }
    sum.split_off(1)
}

fn der_integer(value: &[u8]) -> Vec<u8> {
    let start = value
        .iter()
        .position(|&byte| byte != 0)
        .unwrap_or(value.len() - 1);
    let mut content = Vec::new();
    if value[start] >= 0x80 {
        content.push(0);
    }
    content.extend_from_slice(&value[start..]);
    let mut integer = vec![0x02];
    integer.extend(vec8(&content));
    integer
}

fn sign(content: &[u8]) -> Vec<u8> {
    let curve = p256();
    let r = curve
        .affine_x(&curve.generator())
        .expect("the x coordinate of the generator");
    let digest = HashAlg::Sha256.digest(&[content]);
    let s = add_mod(&digest, &R_TIMES_KEY, &curve.order_be());
    let mut body = der_integer(&r);
    body.extend(der_integer(&s));
    let mut signature = vec![0x30];
    signature.extend(vec8(&body));
    signature
}

fn key_share_extension(share: &KeyShare) -> Vec<u8> {
    let mut body = share.group().id().to_be_bytes().to_vec();
    body.extend(vec16(share.public()));
    extension(KEY_SHARE, &body)
}

fn fresh_tls13_extensions() -> Vec<u8> {
    let share = Group::X25519.start().expect("a server key share");
    let mut extensions = extension(SUPPORTED_VERSIONS, &[3, 4]);
    extensions.extend(key_share_extension(&share));
    extensions
}

fn server_hello(session_id: &[u8], suite: u16, random: &[u8; 32], extensions: &[u8]) -> Vec<u8> {
    let mut body = vec![3, 3];
    body.extend_from_slice(random);
    body.extend(vec8(session_id));
    body.extend_from_slice(&suite.to_be_bytes());
    body.push(0);
    body.extend(vec16(extensions));
    message(SERVER_HELLO, &body)
}

fn encrypted_extensions(extensions: &[u8]) -> Vec<u8> {
    message(ENCRYPTED_EXTENSIONS, &vec16(extensions))
}

fn certificate13() -> Vec<u8> {
    certificate13_with_extensions(&[])
}

fn certificate13_with_extensions(extensions: &[u8]) -> Vec<u8> {
    let mut entry = vec24(SERVER_CERTIFICATE);
    entry.extend(vec16(extensions));
    let mut body = vec![0];
    body.extend(vec24(&entry));
    message(CERTIFICATE, &body)
}

fn certificate_verify(transcript_hash: &[u8]) -> Vec<u8> {
    let mut content = vec![0x20; 64];
    content.extend_from_slice(b"TLS 1.3, server CertificateVerify\0");
    content.extend_from_slice(transcript_hash);
    let mut body = ECDSA_SECP256R1_SHA256.to_be_bytes().to_vec();
    body.extend(vec16(&sign(&content)));
    message(CERTIFICATE_VERIFY, &body)
}

struct Handshake13 {
    suite: Suite,
    secret: Vec<u8>,
    client: Vec<u8>,
    server: Vec<u8>,
}

struct Traffic13 {
    suite: Suite,
    master: Vec<u8>,
    client: Vec<u8>,
    server: Vec<u8>,
    resumption: Vec<u8>,
}

fn server_hello13(
    peer: &mut Peer,
    hello: &Hello,
    suite: Suite,
    group: Group,
    psk: Option<&[u8]>,
) -> Handshake13 {
    let share = group.start().expect("a server key share");
    let shared = share
        .complete(&hello.key_share(group))
        .expect("a shared secret");
    let mut extensions = extension(SUPPORTED_VERSIONS, &[3, 4]);
    extensions.extend(key_share_extension(&share));
    if psk.is_some() {
        extensions.extend(extension(PRE_SHARED_KEY, &[0, 0]));
    }
    peer.send_handshake(&server_hello(
        &hello.session_id,
        suite.id,
        &SERVER_RANDOM,
        &extensions,
    ));
    let alg = suite.alg;
    let zero = zeros(alg);
    let early = extract(alg, &[], psk.unwrap_or(&zero));
    let derived = derive_secret(alg, &early, b"derived", &empty_hash(alg));
    let secret = extract(alg, &derived, &shared);
    let hash = peer.transcript_hash(alg);
    let client = derive_secret(alg, &secret, b"c hs traffic", &hash);
    let server = derive_secret(alg, &secret, b"s hs traffic", &hash);
    peer.open = Keys::tls13(suite, &client);
    peer.seal = Keys::tls13(suite, &server);
    Handshake13 {
        suite,
        secret,
        client,
        server,
    }
}

fn authenticate13(peer: &mut Peer, alg: HashAlg) {
    peer.send_handshake(&certificate13());
    let verify = certificate_verify(&peer.transcript_hash(alg));
    peer.send_handshake(&verify);
}

fn server_finished13(peer: &mut Peer, keys: &Handshake13) -> Traffic13 {
    let alg = keys.suite.alg;
    let verify = finished(alg, &keys.server, &peer.transcript_hash(alg));
    peer.send_handshake(&message(FINISHED, &verify));
    let derived = derive_secret(alg, &keys.secret, b"derived", &empty_hash(alg));
    let master = extract(alg, &derived, &zeros(alg));
    let hash = peer.transcript_hash(alg);
    let client = derive_secret(alg, &master, b"c ap traffic", &hash);
    let server = derive_secret(alg, &master, b"s ap traffic", &hash);
    Traffic13 {
        suite: keys.suite,
        master,
        client,
        server,
        resumption: Vec::new(),
    }
}

fn client_finished13(peer: &mut Peer, keys: &Handshake13, traffic: Traffic13) -> Traffic13 {
    let alg = keys.suite.alg;
    let expected = message(
        FINISHED,
        &finished(alg, &keys.client, &peer.transcript_hash(alg)),
    );
    assert_eq!(peer.receive_handshake(), expected, "the client Finished");
    peer.open = Keys::tls13(traffic.suite, &traffic.client);
    peer.seal = Keys::tls13(traffic.suite, &traffic.server);
    let resumption = derive_secret(
        alg,
        &traffic.master,
        b"res master",
        &peer.transcript_hash(alg),
    );
    Traffic13 {
        resumption,
        ..traffic
    }
}

fn start13(peer: &mut Peer) -> Handshake13 {
    let hello = Hello::read(peer);
    let keys = server_hello13(peer, &hello, TLS_AES_128_GCM_SHA256, Group::X25519, None);
    peer.send_ccs();
    keys
}

fn complete13(peer: &mut Peer, hello: &Hello, suite: Suite, group: Group) -> Traffic13 {
    let keys = server_hello13(peer, hello, suite, group, None);
    peer.send_ccs();
    peer.send_handshake(&encrypted_extensions(&[]));
    authenticate13(peer, suite.alg);
    let traffic = server_finished13(peer, &keys);
    client_finished13(peer, &keys, traffic)
}

fn accept13(peer: &mut Peer, suite: Suite, group: Group) -> (Hello, Traffic13) {
    let hello = Hello::read(peer);
    let traffic = complete13(peer, &hello, suite, group);
    (hello, traffic)
}

fn resume13(peer: &mut Peer, suite: Suite, psk: &[u8]) -> (Psk, Vec<u8>) {
    let hello = Hello::read(peer);
    let offered = hello.psk();
    let expected = binder(suite.alg, psk, &offered.truncated);
    let keys = server_hello13(peer, &hello, suite, Group::X25519, Some(psk));
    peer.send_ccs();
    peer.send_handshake(&encrypted_extensions(&[]));
    let traffic = server_finished13(peer, &keys);
    client_finished13(peer, &keys, traffic);
    (offered, expected)
}

fn ticket13(peer: &mut Peer, traffic: &Traffic13, lifetime: u32, ticket: &[u8]) -> Vec<u8> {
    let mut body = lifetime.to_be_bytes().to_vec();
    body.extend_from_slice(&AGE_ADD.to_be_bytes());
    body.extend(vec8(&TICKET_NONCE));
    body.extend(vec16(ticket));
    body.extend_from_slice(&[0, 0]);
    peer.send(HANDSHAKE, &message(NEW_SESSION_TICKET, &body));
    let alg = traffic.suite.alg;
    expand_label(
        alg,
        &traffic.resumption,
        b"resumption",
        &TICKET_NONCE,
        alg.output_len(),
    )
}

fn retry(peer: &mut Peer, hello: &Hello, suite: Suite, extensions: &[u8]) {
    let digest = peer.transcript_hash(suite.alg);
    peer.transcript = message(MESSAGE_HASH, &digest);
    let mut all = extension(SUPPORTED_VERSIONS, &[3, 4]);
    all.extend_from_slice(extensions);
    peer.send_handshake(&server_hello(
        &hello.session_id,
        suite.id,
        &HRR_RANDOM,
        &all,
    ));
}

fn retry_to_secp256r1(peer: &mut Peer) -> Hello {
    let first = Hello::read(peer);
    retry(
        peer,
        &first,
        TLS_AES_128_GCM_SHA256,
        &extension(KEY_SHARE, &Group::Secp256r1.id().to_be_bytes()),
    );
    peer.send_ccs();
    let second = Hello::read(peer);
    complete13(peer, &second, TLS_AES_128_GCM_SHA256, Group::Secp256r1);
    second
}

struct Reply12 {
    session_id: Vec<u8>,
    ems: bool,
    ticket: Option<Vec<u8>>,
}

struct Session12 {
    suite: Suite,
    master: Vec<u8>,
    ems: bool,
}

fn session_reply() -> Reply12 {
    Reply12 {
        session_id: SESSION_ID.to_vec(),
        ems: true,
        ticket: None,
    }
}

fn ticket_reply() -> Reply12 {
    Reply12 {
        session_id: Vec::new(),
        ems: true,
        ticket: Some(TICKET.to_vec()),
    }
}

fn keys12(session: &Session12, client_random: &[u8]) -> (Keys, Keys) {
    let suite = session.suite;
    let block = prf(
        suite.alg,
        &session.master,
        b"key expansion",
        &[SERVER_RANDOM.as_slice(), client_random].concat(),
        2 * suite.key_len + 2 * suite.iv_len(),
    );
    let (client_key, rest) = block.split_at(suite.key_len);
    let (server_key, rest) = rest.split_at(suite.key_len);
    let (client_iv, server_iv) = rest.split_at(suite.iv_len());
    (
        Keys::tls12(suite, client_key, client_iv),
        Keys::tls12(suite, server_key, server_iv),
    )
}

fn finished12(session: &Session12, label: &[u8], transcript_hash: &[u8]) -> Vec<u8> {
    message(
        FINISHED,
        &prf(
            session.suite.alg,
            &session.master,
            label,
            transcript_hash,
            12,
        ),
    )
}

fn ticket12(ticket: &[u8]) -> Vec<u8> {
    let mut body = TICKET_LIFETIME.to_be_bytes().to_vec();
    body.extend(vec16(ticket));
    message(NEW_SESSION_TICKET, &body)
}

fn accept12(peer: &mut Peer, suite: Suite, reply: &Reply12) -> (Hello, Session12) {
    let hello = Hello::read(peer);
    let mut extensions = Vec::new();
    if reply.ems {
        extensions.extend(extension(EXTENDED_MASTER_SECRET, &[]));
    }
    extensions.extend(extension(RENEGOTIATION_INFO, &[0]));
    extensions.extend(extension(EC_POINT_FORMATS, &[1, 0]));
    if reply.ticket.is_some() {
        extensions.extend(extension(SESSION_TICKET, &[]));
    }
    peer.send_handshake(&server_hello(
        &reply.session_id,
        suite.id,
        &SERVER_RANDOM,
        &extensions,
    ));
    peer.send_handshake(&message(CERTIFICATE, &vec24(&vec24(SERVER_CERTIFICATE))));
    let share = Group::X25519.start().expect("a server key share");
    let mut params = vec![3];
    params.extend_from_slice(&Group::X25519.id().to_be_bytes());
    params.extend(vec8(share.public()));
    let signed = [
        hello.random.as_slice(),
        SERVER_RANDOM.as_slice(),
        params.as_slice(),
    ]
    .concat();
    let mut body = params;
    body.extend_from_slice(&ECDSA_SECP256R1_SHA256.to_be_bytes());
    body.extend(vec16(&sign(&signed)));
    peer.send_handshake(&message(SERVER_KEY_EXCHANGE, &body));
    peer.send_handshake(&message(SERVER_HELLO_DONE, &[]));
    let exchange = peer.receive_handshake();
    assert_eq!(
        exchange[0], CLIENT_KEY_EXCHANGE,
        "the client sends ClientKeyExchange"
    );
    let premaster = share
        .complete(Cursor::new(&exchange[4..]).vec8())
        .expect("a premaster secret");
    let alg = suite.alg;
    let master = if reply.ems {
        prf(
            alg,
            &premaster,
            b"extended master secret",
            &peer.transcript_hash(alg),
            48,
        )
    } else {
        prf(
            alg,
            &premaster,
            b"master secret",
            &[hello.random.as_slice(), SERVER_RANDOM.as_slice()].concat(),
            48,
        )
    };
    let session = Session12 {
        suite,
        master,
        ems: reply.ems,
    };
    let (open, seal) = keys12(&session, &hello.random);
    peer.expect_ccs();
    peer.open = open;
    let expected = finished12(&session, b"client finished", &peer.transcript_hash(alg));
    assert_eq!(peer.receive_handshake(), expected, "the client Finished");
    if let Some(ticket) = &reply.ticket {
        peer.send_handshake(&ticket12(ticket));
    }
    peer.send_ccs();
    peer.seal = seal;
    let verify = finished12(&session, b"server finished", &peer.transcript_hash(alg));
    peer.send_handshake(&verify);
    (hello, session)
}

fn resume12(peer: &mut Peer, session: &Session12, renewed: Option<&[u8]>) -> Hello {
    let hello = Hello::read(peer);
    let mut extensions = Vec::new();
    if session.ems {
        extensions.extend(extension(EXTENDED_MASTER_SECRET, &[]));
    }
    extensions.extend(extension(RENEGOTIATION_INFO, &[0]));
    if renewed.is_some() {
        extensions.extend(extension(SESSION_TICKET, &[]));
    }
    peer.send_handshake(&server_hello(
        &hello.session_id,
        session.suite.id,
        &SERVER_RANDOM,
        &extensions,
    ));
    if let Some(ticket) = renewed {
        peer.send_handshake(&ticket12(ticket));
    }
    let alg = session.suite.alg;
    let (open, seal) = keys12(session, &hello.random);
    peer.send_ccs();
    peer.seal = seal;
    let verify = finished12(session, b"server finished", &peer.transcript_hash(alg));
    peer.send_handshake(&verify);
    peer.expect_ccs();
    peer.open = open;
    let expected = finished12(session, b"client finished", &peer.transcript_hash(alg));
    assert_eq!(peer.receive_handshake(), expected, "the client Finished");
    hello
}

fn answer(peer: &mut Peer) -> Vec<u8> {
    let received = peer.data();
    peer.send(APPLICATION_DATA, SERVER_DATA);
    received
}

fn insecure() -> Arc<Config> {
    Arc::new(Config::insecure())
}

fn host() -> ServerName {
    ServerName::Dns(HOST.to_string())
}

fn run_as<T: Send + 'static, R>(
    config: &Arc<Config>,
    name: ServerName,
    serve: impl FnOnce(Peer) -> T + Send + 'static,
    drive: impl FnOnce(&mut Stream<UnixStream>) -> R,
) -> (R, T) {
    let (client, server) = UnixStream::pair().expect("a socket pair");
    client
        .set_read_timeout(Some(TIMEOUT))
        .expect("a client read timeout");
    server
        .set_read_timeout(Some(TIMEOUT))
        .expect("a server read timeout");
    let handle = thread::spawn(move || serve(Peer::new(server)));
    let mut stream = Stream::new(Arc::clone(config), name, client);
    let result = drive(&mut stream);
    drop(stream);
    (result, handle.join().expect("the server thread finishes"))
}

fn run<T: Send + 'static, R>(
    config: &Arc<Config>,
    serve: impl FnOnce(Peer) -> T + Send + 'static,
    drive: impl FnOnce(&mut Stream<UnixStream>) -> R,
) -> (R, T) {
    run_as(config, host(), serve, drive)
}

fn complete_handshake(client: &mut Stream<UnixStream>) {
    client.handshake().expect("the handshake succeeds");
}

fn read_server_data(client: &mut Stream<UnixStream>) -> Vec<u8> {
    let mut data = vec![0u8; SERVER_DATA.len()];
    client
        .read_exact(&mut data)
        .expect("the client reads the server data");
    data
}

fn exchange(client: &mut Stream<UnixStream>) -> Vec<u8> {
    client
        .write_all(CLIENT_DATA)
        .expect("the client writes its data");
    read_server_data(client)
}

fn tls_error(err: &io::Error) -> Option<Error> {
    err.get_ref()
        .and_then(|inner| inner.downcast_ref::<Error>())
        .copied()
}

fn handshake_error(serve: impl FnOnce(Peer) + Send + 'static) -> io::Error {
    let (err, ()) = run(&insecure(), serve, |client| {
        client.handshake().expect_err("the handshake fails")
    });
    err
}

fn read_error(serve: impl FnOnce(Peer) + Send + 'static) -> io::Error {
    let (err, ()) = run(&insecure(), serve, |client| {
        client.read(&mut [0u8; 16]).expect_err("the read fails")
    });
    err
}

fn padded(data: &[u8], inner_len: usize) -> Vec<u8> {
    let mut inner = data.to_vec();
    inner.push(APPLICATION_DATA);
    inner.resize(inner_len - 1, 0);
    inner
}

fn alpn_h2() -> Vec<u8> {
    extension(APPLICATION_LAYER_PROTOCOL_NEGOTIATION, &vec16(&vec8(b"h2")))
}

fn exchange13(suite: Suite) -> (Vec<u8>, Vec<u8>) {
    run(
        &insecure(),
        move |mut peer| {
            accept13(&mut peer, suite, Group::X25519);
            answer(&mut peer)
        },
        exchange,
    )
}

fn exchange12(suite: Suite, ems: bool) -> (Vec<u8>, Vec<u8>) {
    run(
        &insecure(),
        move |mut peer| {
            let reply = Reply12 {
                session_id: SESSION_ID.to_vec(),
                ems,
                ticket: None,
            };
            accept12(&mut peer, suite, &reply);
            answer(&mut peer)
        },
        exchange,
    )
}

fn first_hello(name: ServerName) -> Hello {
    let ((), hello) = run_as(
        &insecure(),
        name,
        |mut peer| accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519).0,
        complete_handshake,
    );
    hello
}

fn issue_ticket(config: &Arc<Config>, lifetime: u32) -> Vec<u8> {
    let (_, psk) = run(
        config,
        move |mut peer| {
            let (_, traffic) = accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            let psk = ticket13(&mut peer, &traffic, lifetime, TICKET);
            peer.send(APPLICATION_DATA, SERVER_DATA);
            psk
        },
        read_server_data,
    );
    psk
}

fn resume_with_ticket() -> (Psk, Vec<u8>) {
    let config = insecure();
    let psk = issue_ticket(&config, TICKET_LIFETIME);
    let ((), result) = run(
        &config,
        move |mut peer| resume13(&mut peer, TLS_AES_128_GCM_SHA256, &psk),
        complete_handshake,
    );
    result
}

fn key_update_exchange() -> (Vec<u8>, (Vec<u8>, Vec<u8>)) {
    run(
        &insecure(),
        |mut peer| {
            let (_, traffic) = accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            let alg = traffic.suite.alg;
            peer.send(HANDSHAKE, &message(KEY_UPDATE, &[1]));
            peer.seal = Keys::tls13(traffic.suite, &update_secret(alg, &traffic.server));
            peer.send(APPLICATION_DATA, SERVER_DATA);
            let update = peer.message();
            peer.open = Keys::tls13(traffic.suite, &update_secret(alg, &traffic.client));
            (update, peer.data())
        },
        |client| {
            let received = read_server_data(client);
            client
                .write_all(CLIENT_DATA)
                .expect("the client writes after the key update");
            received
        },
    )
}

fn pattern(len: u32) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn tls13_aes_128_gcm_sha256_carries_data_both_ways() {
    assert_eq!(
        exchange13(TLS_AES_128_GCM_SHA256),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn tls13_aes_256_gcm_sha384_carries_data_both_ways() {
    assert_eq!(
        exchange13(TLS_AES_256_GCM_SHA384),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn tls13_chacha20_poly1305_sha256_carries_data_both_ways() {
    assert_eq!(
        exchange13(TLS_CHACHA20_POLY1305_SHA256),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn protocol_version_is_none_before_the_handshake() {
    let (socket, _server) = UnixStream::pair().expect("a socket pair");
    let stream = Stream::new(insecure(), host(), socket);
    assert_eq!(stream.protocol_version(), None);
}

#[test]
fn protocol_version_is_tls13_after_a_tls13_handshake() {
    let (version, ()) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
        },
        |client| {
            complete_handshake(client);
            client.protocol_version()
        },
    );
    assert_eq!(version, Some(0x0304));
}

#[test]
fn protocol_version_is_tls12_after_a_tls12_handshake() {
    let (version, ()) = run(
        &insecure(),
        |mut peer| {
            accept12(&mut peer, ECDHE_ECDSA_AES_128_GCM_SHA256, &session_reply());
        },
        |client| {
            complete_handshake(client);
            client.protocol_version()
        },
    );
    assert_eq!(version, Some(0x0303));
}

#[test]
fn get_mut_and_get_ref_reach_the_wrapped_socket() {
    let (socket, _server) = UnixStream::pair().expect("a socket pair");
    let mut stream = Stream::new(insecure(), host(), socket);
    stream
        .get_mut()
        .set_read_timeout(Some(TIMEOUT))
        .expect("a read timeout");
    assert_eq!(
        stream.get_ref().read_timeout().expect("the read timeout"),
        Some(TIMEOUT)
    );
}

#[test]
fn client_hello_offers_the_nine_suites_and_the_renegotiation_scsv() {
    assert_eq!(
        first_hello(host()).suites,
        [
            0x1302, 0x1301, 0x1303, 0xc02c, 0xc02b, 0xcca9, 0xc030, 0xc02f, 0xcca8, 0x00ff
        ]
    );
}

#[test]
fn client_hello_offers_x25519_secp256r1_and_secp384r1() {
    let hello = first_hello(host());
    assert_eq!(
        hello.extension(SUPPORTED_GROUPS).map(list16),
        Some(vec![0x001d, 0x0017, 0x0018])
    );
}

#[test]
fn client_hello_carries_one_x25519_key_share() {
    assert_eq!(share_sizes(&first_hello(host())), [(0x001d, 32)]);
}

#[test]
fn client_hello_offers_tls13_and_tls12() {
    let hello = first_hello(host());
    assert_eq!(
        hello.extension(SUPPORTED_VERSIONS),
        Some([4, 3, 4, 3, 3].as_slice())
    );
}

#[test]
fn client_hello_names_the_server() {
    let hello = first_hello(host());
    let mut entry = vec![0];
    entry.extend(vec16(HOST.as_bytes()));
    assert_eq!(hello.extension(SERVER_NAME), Some(vec16(&entry).as_slice()));
}

#[test]
fn client_hello_has_no_server_name_for_an_ip_address() {
    let hello = first_hello(ServerName::Ip(IpAddr::from([127, 0, 0, 1])));
    assert_eq!(hello.extension(SERVER_NAME), None);
}

#[test]
fn resumed_hello_offers_the_ticket_as_its_psk_identity() {
    let (offered, _) = resume_with_ticket();
    assert_eq!(offered.identity, TICKET);
}

#[test]
fn resumed_hello_carries_the_binder_of_the_resumption_psk() {
    let (offered, expected) = resume_with_ticket();
    assert_eq!(offered.binder, expected);
}

#[test]
fn resumed_hello_adds_age_add_to_the_ticket_age() {
    let (offered, _) = resume_with_ticket();
    assert!(offered.age.wrapping_sub(AGE_ADD) < 60_000);
}

#[test]
fn ticket_with_zero_lifetime_is_not_offered() {
    let config = insecure();
    issue_ticket(&config, 0);
    let ((), hello) = run(
        &config,
        |mut peer| accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519).0,
        complete_handshake,
    );
    assert_eq!(hello.extension(PRE_SHARED_KEY), None);
}

#[test]
fn ticket_is_offered_only_once() {
    let config = insecure();
    let psk = issue_ticket(&config, TICKET_LIFETIME);
    run(
        &config,
        move |mut peer| {
            resume13(&mut peer, TLS_AES_128_GCM_SHA256, &psk);
        },
        complete_handshake,
    );
    let ((), hello) = run(
        &config,
        |mut peer| accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519).0,
        complete_handshake,
    );
    assert_eq!(hello.extension(PRE_SHARED_KEY), None);
}

#[test]
fn hello_retry_request_for_secp256r1_completes_the_handshake_over_secp256r1() {
    let ((), second) = run(
        &insecure(),
        |mut peer| retry_to_secp256r1(&mut peer),
        complete_handshake,
    );
    assert_eq!(share_sizes(&second), [(0x0017, 65)]);
}

#[test]
fn hello_retry_request_cookie_is_echoed_in_the_second_client_hello() {
    let ((), second) = run(
        &insecure(),
        |mut peer| {
            let first = Hello::read(&mut peer);
            retry(
                &mut peer,
                &first,
                TLS_AES_128_GCM_SHA256,
                &extension(COOKIE, &vec16(b"flag{cookie}")),
            );
            peer.send_ccs();
            let second = Hello::read(&mut peer);
            complete13(&mut peer, &second, TLS_AES_128_GCM_SHA256, Group::X25519);
            second
        },
        complete_handshake,
    );
    assert_eq!(
        second.extension(COOKIE),
        Some(vec16(b"flag{cookie}").as_slice())
    );
}

#[test]
fn connection_after_a_hello_retry_request_starts_with_the_requested_group() {
    let config = insecure();
    run(
        &config,
        |mut peer| retry_to_secp256r1(&mut peer),
        complete_handshake,
    );
    let ((), hello) = run(
        &config,
        |mut peer| accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::Secp256r1).0,
        complete_handshake,
    );
    assert_eq!(share_sizes(&hello), [(0x0017, 65)]);
}

#[test]
fn hello_retry_request_for_the_offered_group_gives_illegal_parameter() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        retry(
            &mut peer,
            &hello,
            TLS_AES_128_GCM_SHA256,
            &extension(KEY_SHARE, &Group::X25519.id().to_be_bytes()),
        );
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn key_update_with_update_requested_is_answered_with_a_key_update() {
    let (_, (update, _)) = key_update_exchange();
    assert_eq!(update, message(KEY_UPDATE, &[0]));
}

#[test]
fn data_flows_both_ways_after_a_key_update() {
    let (received, (_, answered)) = key_update_exchange();
    assert_eq!(
        (received, answered),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn close_notify_makes_read_return_zero() {
    let (read, ()) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            peer.send(APPLICATION_DATA, SERVER_DATA);
            peer.send(ALERT, &[1, 0]);
        },
        |client| {
            read_server_data(client);
            client
                .read(&mut [0u8; 16])
                .expect("the read after close_notify succeeds")
        },
    );
    assert_eq!(read, 0);
}

#[test]
fn user_canceled_warning_is_ignored_in_tls13() {
    let (received, ()) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            peer.send(ALERT, &[1, 90]);
            peer.send(APPLICATION_DATA, SERVER_DATA);
        },
        read_server_data,
    );
    assert_eq!(received, SERVER_DATA);
}

#[test]
fn fatal_alert_from_the_server_gives_alert_received() {
    let err = handshake_error(|mut peer| {
        Hello::read(&mut peer);
        peer.raw(&[ALERT, 3, 3, 0, 2, 2, 40]);
    });
    assert_eq!(tls_error(&err), Some(Error::AlertReceived(40)));
}

#[test]
fn wrong_server_finished_gives_bad_finished() {
    let err = handshake_error(|mut peer| {
        let keys = start13(&mut peer);
        let alg = keys.suite.alg;
        peer.send_handshake(&encrypted_extensions(&[]));
        authenticate13(&mut peer, alg);
        let mut verify = finished(alg, &keys.server, &peer.transcript_hash(alg));
        verify[0] ^= 1;
        peer.send_handshake(&message(FINISHED, &verify));
    });
    assert_eq!(tls_error(&err), Some(Error::BadFinished));
}

#[test]
fn wrong_certificate_verify_signature_gives_bad_signature() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send_handshake(&encrypted_extensions(&[]));
        peer.send_handshake(&certificate13());
        let forged = HashAlg::Sha256.digest(&[b"flag{forged}".as_slice()]);
        peer.send_handshake(&certificate_verify(&forged));
    });
    assert_eq!(tls_error(&err), Some(Error::BadSignature));
}

#[test]
fn server_closing_during_the_handshake_gives_unexpected_eof() {
    let err = handshake_error(|mut peer| {
        Hello::read(&mut peer);
    });
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

#[test]
fn read_after_a_failed_handshake_reports_the_failed_connection() {
    let (again, ()) = run(
        &insecure(),
        |mut peer| {
            Hello::read(&mut peer);
        },
        |client| {
            let _ = client.handshake();
            let err = client
                .read(&mut [0u8; 16])
                .expect_err("the connection already failed");
            (err.kind(), tls_error(&err))
        },
    );
    assert_eq!(again, (ErrorKind::InvalidData, None));
}

#[test]
fn tls13_server_hello_with_an_unoffered_suite_gives_handshake_failure() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        peer.send_handshake(&server_hello(
            &hello.session_id,
            0x1304,
            &SERVER_RANDOM,
            &fresh_tls13_extensions(),
        ));
    });
    assert_eq!(tls_error(&err), Some(Error::HandshakeFailure));
}

#[test]
fn server_hello_without_the_session_id_echo_gives_illegal_parameter() {
    let err = handshake_error(|mut peer| {
        Hello::read(&mut peer);
        peer.send_handshake(&server_hello(
            &[],
            TLS_AES_128_GCM_SHA256.id,
            &SERVER_RANDOM,
            &fresh_tls13_extensions(),
        ));
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn tls13_server_hello_with_a_server_name_gives_illegal_parameter() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        let mut extensions = fresh_tls13_extensions();
        extensions.extend(extension(SERVER_NAME, &[]));
        peer.send_handshake(&server_hello(
            &hello.session_id,
            TLS_AES_128_GCM_SHA256.id,
            &SERVER_RANDOM,
            &extensions,
        ));
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn tls13_server_hello_with_an_unoffered_extension_gives_unsupported_extension() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        let mut extensions = fresh_tls13_extensions();
        extensions.extend(alpn_h2());
        peer.send_handshake(&server_hello(
            &hello.session_id,
            TLS_AES_128_GCM_SHA256.id,
            &SERVER_RANDOM,
            &extensions,
        ));
    });
    assert_eq!(tls_error(&err), Some(Error::UnsupportedExtension));
}

#[test]
fn hello_retry_request_with_signature_algorithms_gives_illegal_parameter() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        let mut extensions = extension(KEY_SHARE, &Group::Secp256r1.id().to_be_bytes());
        extensions.extend(extension(
            SIGNATURE_ALGORITHMS,
            &vec16(&ECDSA_SECP256R1_SHA256.to_be_bytes()),
        ));
        retry(&mut peer, &hello, TLS_AES_128_GCM_SHA256, &extensions);
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn hello_retry_request_with_an_unoffered_extension_gives_unsupported_extension() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        let mut extensions = extension(KEY_SHARE, &Group::Secp256r1.id().to_be_bytes());
        extensions.extend(alpn_h2());
        retry(&mut peer, &hello, TLS_AES_128_GCM_SHA256, &extensions);
    });
    assert_eq!(tls_error(&err), Some(Error::UnsupportedExtension));
}

#[test]
fn encrypted_extensions_with_a_key_share_gives_illegal_parameter() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send_handshake(&encrypted_extensions(&extension(KEY_SHARE, &[])));
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn encrypted_extensions_with_signature_algorithms_gives_illegal_parameter() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send_handshake(&encrypted_extensions(&extension(
            SIGNATURE_ALGORITHMS,
            &vec16(&ECDSA_SECP256R1_SHA256.to_be_bytes()),
        )));
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn encrypted_extensions_with_an_unoffered_extension_gives_unsupported_extension() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send_handshake(&encrypted_extensions(&alpn_h2()));
    });
    assert_eq!(tls_error(&err), Some(Error::UnsupportedExtension));
}

#[test]
fn encrypted_extensions_with_a_server_name_for_an_ip_address_gives_unsupported_extension() {
    let (err, ()) = run_as(
        &insecure(),
        ServerName::Ip(IpAddr::from([127, 0, 0, 1])),
        |mut peer| {
            start13(&mut peer);
            peer.send_handshake(&encrypted_extensions(&extension(SERVER_NAME, &[])));
        },
        |client| client.handshake().expect_err("the handshake fails"),
    );
    assert_eq!(tls_error(&err), Some(Error::UnsupportedExtension));
}

#[test]
fn encrypted_extensions_with_a_server_name_and_supported_groups_complete_the_handshake() {
    let (version, ()) = run(
        &insecure(),
        |mut peer| {
            let hello = Hello::read(&mut peer);
            let keys = server_hello13(
                &mut peer,
                &hello,
                TLS_AES_128_GCM_SHA256,
                Group::X25519,
                None,
            );
            peer.send_ccs();
            let mut extensions = extension(SERVER_NAME, &[]);
            extensions.extend(extension(
                SUPPORTED_GROUPS,
                &vec16(&Group::X25519.id().to_be_bytes()),
            ));
            peer.send_handshake(&encrypted_extensions(&extensions));
            authenticate13(&mut peer, keys.suite.alg);
            let traffic = server_finished13(&mut peer, &keys);
            client_finished13(&mut peer, &keys, traffic);
        },
        |client| {
            complete_handshake(client);
            client.protocol_version()
        },
    );
    assert_eq!(version, Some(0x0304));
}

#[test]
fn certificate_entry_with_an_ocsp_response_completes_the_handshake() {
    let (version, ()) = run(
        &insecure(),
        |mut peer| {
            let keys = start13(&mut peer);
            let alg = keys.suite.alg;
            peer.send_handshake(&encrypted_extensions(&[]));
            let mut status = vec![1];
            status.extend(vec24(b"flag{ocsp}"));
            peer.send_handshake(&certificate13_with_extensions(&extension(
                STATUS_REQUEST,
                &status,
            )));
            let verify = certificate_verify(&peer.transcript_hash(alg));
            peer.send_handshake(&verify);
            let traffic = server_finished13(&mut peer, &keys);
            client_finished13(&mut peer, &keys, traffic);
        },
        |client| {
            complete_handshake(client);
            client.protocol_version()
        },
    );
    assert_eq!(version, Some(0x0304));
}

#[test]
fn certificate_entry_with_a_signed_certificate_timestamp_gives_unsupported_extension() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send_handshake(&encrypted_extensions(&[]));
        peer.send_handshake(&certificate13_with_extensions(&extension(
            SIGNED_CERTIFICATE_TIMESTAMP,
            &vec16(b"flag{sct}"),
        )));
    });
    assert_eq!(tls_error(&err), Some(Error::UnsupportedExtension));
}

#[test]
fn encrypted_change_cipher_spec_gives_unexpected_message() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send(CHANGE_CIPHER_SPEC, &[1]);
    });
    assert_eq!(tls_error(&err), Some(Error::UnexpectedMessage));
}

#[test]
fn key_update_with_a_request_above_one_gives_illegal_parameter() {
    let err = read_error(|mut peer| {
        accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
        peer.send(HANDSHAKE, &message(KEY_UPDATE, &[2]));
    });
    assert_eq!(tls_error(&err), Some(Error::IllegalParameter));
}

#[test]
fn key_update_followed_by_more_handshake_data_in_its_record_gives_unexpected_message() {
    let err = read_error(|mut peer| {
        accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
        let mut record = message(KEY_UPDATE, &[0]);
        record.extend(message(KEY_UPDATE, &[0]));
        peer.send(HANDSHAKE, &record);
    });
    assert_eq!(tls_error(&err), Some(Error::UnexpectedMessage));
}

#[test]
fn send_close_notify_sends_a_close_notify_alert() {
    let ((), alert) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            peer.record()
        },
        |client| {
            complete_handshake(client);
            client
                .send_close_notify()
                .expect("the close_notify is sent");
        },
    );
    assert_eq!(alert, (ALERT, vec![1, 0]));
}

#[test]
fn write_after_close_notify_gives_broken_pipe() {
    let (kind, _) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            peer.record()
        },
        |client| {
            complete_handshake(client);
            client
                .send_close_notify()
                .expect("the close_notify is sent");
            client
                .write_all(CLIENT_DATA)
                .expect_err("the write after close_notify fails")
                .kind()
        },
    );
    assert_eq!(kind, ErrorKind::BrokenPipe);
}

#[test]
fn empty_server_certificate_gives_no_certificate() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.send_handshake(&encrypted_extensions(&[]));
        peer.send_handshake(&message(CERTIFICATE, &[0, 0, 0, 0]));
    });
    assert_eq!(tls_error(&err), Some(Error::NoCertificate));
}

#[test]
fn certificate_request_is_answered_with_an_empty_certificate() {
    let ((), certificate) = run(
        &insecure(),
        |mut peer| {
            let keys = start13(&mut peer);
            peer.send_handshake(&encrypted_extensions(&[]));
            let mut request = vec![0];
            request.extend(vec16(&extension(
                SIGNATURE_ALGORITHMS,
                &vec16(&ECDSA_SECP256R1_SHA256.to_be_bytes()),
            )));
            peer.send_handshake(&message(CERTIFICATE_REQUEST, &request));
            authenticate13(&mut peer, keys.suite.alg);
            let traffic = server_finished13(&mut peer, &keys);
            let certificate = peer.receive_handshake();
            client_finished13(&mut peer, &keys, traffic);
            certificate
        },
        complete_handshake,
    );
    assert_eq!(certificate, message(CERTIFICATE, &[0, 0, 0, 0]));
}

#[test]
fn record_longer_than_allowed_gives_record_overflow() {
    let err = handshake_error(|mut peer| {
        Hello::read(&mut peer);
        peer.raw(&header(HANDSHAKE, MAX_FRAGMENT + 2049));
    });
    assert_eq!(tls_error(&err), Some(Error::RecordOverflow));
}

#[test]
fn decrypted_record_longer_than_16384_bytes_gives_record_overflow() {
    let (err, ()) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            peer.send(APPLICATION_DATA, &vec![0u8; MAX_FRAGMENT + 1]);
        },
        |client| {
            client
                .read(&mut [0u8; 16])
                .expect_err("the record is too long")
        },
    );
    assert_eq!(tls_error(&err), Some(Error::RecordOverflow));
}

#[test]
fn tls13_record_longer_than_16640_bytes_gives_record_overflow() {
    let err = handshake_error(|mut peer| {
        start13(&mut peer);
        peer.raw(&header(APPLICATION_DATA, MAX_FRAGMENT + 257));
    });
    assert_eq!(tls_error(&err), Some(Error::RecordOverflow));
}

#[test]
fn record_padded_past_16385_bytes_gives_record_overflow() {
    let err = read_error(|mut peer| {
        accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
        peer.send(0, &padded(SERVER_DATA, MAX_FRAGMENT + 2));
    });
    assert_eq!(tls_error(&err), Some(Error::RecordOverflow));
}

#[test]
fn record_padded_to_16385_bytes_is_read() {
    let (received, ()) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            peer.send(0, &padded(SERVER_DATA, MAX_FRAGMENT + 1));
        },
        read_server_data,
    );
    assert_eq!(received, SERVER_DATA);
}

#[test]
fn handshake_message_longer_than_65535_bytes_gives_message_too_large() {
    let err = handshake_error(|mut peer| {
        Hello::read(&mut peer);
        peer.raw(&[HANDSHAKE, 3, 3, 0, 4, SERVER_HELLO, 1, 0, 0]);
    });
    assert_eq!(tls_error(&err), Some(Error::MessageTooLarge));
}

#[test]
fn write_larger_than_one_record_is_split_into_records_of_16384_bytes() {
    let data = pattern(40_000);
    let expected = data.clone();
    let ((), (lengths, received)) = run(
        &insecure(),
        |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            let mut lengths = Vec::new();
            let mut received = Vec::new();
            while received.len() < 40_000 {
                let chunk = peer.data();
                lengths.push(chunk.len());
                received.extend(chunk);
            }
            (lengths, received)
        },
        move |client| client.write_all(&data).expect("the client writes"),
    );
    assert_eq!(
        (lengths, received),
        (vec![MAX_FRAGMENT, MAX_FRAGMENT, 7232], expected)
    );
}

#[test]
fn read_collects_data_sent_across_several_records() {
    let data = pattern(40_000);
    let expected = data.clone();
    let (received, ()) = run(
        &insecure(),
        move |mut peer| {
            accept13(&mut peer, TLS_AES_128_GCM_SHA256, Group::X25519);
            for chunk in data.chunks(MAX_FRAGMENT) {
                peer.send(APPLICATION_DATA, chunk);
            }
        },
        |client| {
            let mut received = vec![0u8; 40_000];
            client
                .read_exact(&mut received)
                .expect("the client reads every record");
            received
        },
    );
    assert_eq!(received, expected);
}

#[test]
fn tls12_ecdhe_ecdsa_aes_128_gcm_sha256_carries_data_both_ways() {
    assert_eq!(
        exchange12(ECDHE_ECDSA_AES_128_GCM_SHA256, true),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn tls12_ecdhe_ecdsa_aes_256_gcm_sha384_carries_data_both_ways() {
    assert_eq!(
        exchange12(ECDHE_ECDSA_AES_256_GCM_SHA384, true),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn tls12_ecdhe_ecdsa_chacha20_poly1305_sha256_carries_data_both_ways() {
    assert_eq!(
        exchange12(ECDHE_ECDSA_CHACHA20_POLY1305_SHA256, true),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn tls12_handshake_without_extended_master_secret_carries_data_both_ways() {
    assert_eq!(
        exchange12(ECDHE_ECDSA_AES_128_GCM_SHA256, false),
        (SERVER_DATA.to_vec(), CLIENT_DATA.to_vec())
    );
}

#[test]
fn tls12_second_connection_resumes_by_session_id() {
    let config = insecure();
    let ((), (_, session)) = run(
        &config,
        |mut peer| accept12(&mut peer, ECDHE_ECDSA_AES_128_GCM_SHA256, &session_reply()),
        complete_handshake,
    );
    let (received, hello) = run(
        &config,
        move |mut peer| {
            let hello = resume12(&mut peer, &session, None);
            peer.send(APPLICATION_DATA, SERVER_DATA);
            hello
        },
        read_server_data,
    );
    assert_eq!(
        (hello.session_id, received),
        (SESSION_ID.to_vec(), SERVER_DATA.to_vec())
    );
}

#[test]
fn tls12_second_connection_resumes_by_session_ticket() {
    let config = insecure();
    let ((), (_, session)) = run(
        &config,
        |mut peer| accept12(&mut peer, ECDHE_ECDSA_AES_128_GCM_SHA256, &ticket_reply()),
        complete_handshake,
    );
    let (received, hello) = run(
        &config,
        move |mut peer| {
            let hello = resume12(&mut peer, &session, None);
            peer.send(APPLICATION_DATA, SERVER_DATA);
            hello
        },
        read_server_data,
    );
    assert_eq!(
        (hello.extension(SESSION_TICKET), received),
        (Some(TICKET), SERVER_DATA.to_vec())
    );
}

#[test]
fn tls12_resumption_takes_a_renewed_session_ticket() {
    let config = insecure();
    let ((), (_, session)) = run(
        &config,
        |mut peer| accept12(&mut peer, ECDHE_ECDSA_AES_128_GCM_SHA256, &ticket_reply()),
        complete_handshake,
    );
    let ((), session) = run(
        &config,
        move |mut peer| {
            resume12(&mut peer, &session, Some(RENEWED_TICKET));
            session
        },
        complete_handshake,
    );
    let ((), hello) = run(
        &config,
        move |mut peer| resume12(&mut peer, &session, None),
        complete_handshake,
    );
    assert_eq!(hello.extension(SESSION_TICKET), Some(RENEWED_TICKET));
}

#[test]
fn tls12_server_hello_with_the_downgrade_sentinel_gives_downgrade() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        let mut random = SERVER_RANDOM;
        random[24..].copy_from_slice(b"DOWNGRD\x01");
        peer.send_handshake(&server_hello(
            &hello.session_id,
            ECDHE_ECDSA_AES_128_GCM_SHA256.id,
            &random,
            &extension(RENEGOTIATION_INFO, &[0]),
        ));
    });
    assert_eq!(tls_error(&err), Some(Error::Downgrade));
}

#[test]
fn tls12_server_hello_with_an_unoffered_suite_gives_handshake_failure() {
    let err = handshake_error(|mut peer| {
        let hello = Hello::read(&mut peer);
        peer.send_handshake(&server_hello(
            &hello.session_id,
            0x009c,
            &SERVER_RANDOM,
            &extension(RENEGOTIATION_INFO, &[0]),
        ));
    });
    assert_eq!(tls_error(&err), Some(Error::HandshakeFailure));
}

#[test]
fn tls12_hello_request_is_answered_with_a_no_renegotiation_warning() {
    let (_, alert) = run(
        &insecure(),
        |mut peer| {
            accept12(&mut peer, ECDHE_ECDSA_AES_128_GCM_SHA256, &session_reply());
            peer.send(HANDSHAKE, &message(HELLO_REQUEST, &[]));
            peer.send(APPLICATION_DATA, SERVER_DATA);
            peer.record()
        },
        read_server_data,
    );
    assert_eq!(alert, (ALERT, vec![1, 100]));
}
