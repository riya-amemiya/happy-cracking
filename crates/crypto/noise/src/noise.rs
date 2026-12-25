use std::fmt;
use std::hint::black_box;
use std::io;

use crate::blake2s::{self, Blake2s};
use crate::{aead, random, x25519};

pub const KEY: usize = 32;
pub const HASH: usize = 32;
pub const TAG: usize = aead::TAG;
pub const MESSAGE: usize = 65535;
pub const NAME: &[u8] = b"Noise_XX_25519_ChaChaPoly_BLAKE2s";

const SEALED: usize = KEY + TAG;
const BROKEN: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Order,
    Length,
    Decrypt,
    Nonce,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Order => "the handshake is not at a step that allows this call",
            Error::Length => "the message or its buffer has the wrong length",
            Error::Decrypt => "the message failed authentication",
            Error::Nonce => "the nonce is the reserved value 2^64 - 1",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Initiator,
    Responder,
}

#[derive(Clone)]
pub struct Keypair {
    secret: [u8; KEY],
    public: [u8; KEY],
}

impl Keypair {
    pub fn generate() -> io::Result<Keypair> {
        let mut secret = [0; KEY];
        random::fill(&mut secret)?;
        Ok(Keypair::from_secret(secret))
    }

    #[must_use]
    pub fn from_secret(secret: [u8; KEY]) -> Keypair {
        Keypair {
            public: x25519::public_key(&secret),
            secret,
        }
    }

    #[must_use]
    pub fn secret(&self) -> &[u8; KEY] {
        &self.secret
    }

    #[must_use]
    pub fn public(&self) -> &[u8; KEY] {
        &self.public
    }

    fn agree(&self, public: &[u8; KEY]) -> [u8; KEY] {
        x25519::x25519(&self.secret, public)
    }
}

impl Drop for Keypair {
    fn drop(&mut self) {
        self.secret.fill(0);
        black_box(&self.secret);
    }
}

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

fn nonce(counter: u64) -> [u8; 12] {
    let mut bytes = [0; 12];
    bytes[4..].copy_from_slice(&counter.to_le_bytes());
    bytes
}

fn hmac(key: &[u8; HASH], parts: &[&[u8]]) -> [u8; HASH] {
    let mut inner_pad = [0x36; blake2s::BLOCK];
    let mut outer_pad = [0x5c; blake2s::BLOCK];
    for ((inner, outer), byte) in inner_pad.iter_mut().zip(&mut outer_pad).zip(key) {
        *inner ^= byte;
        *outer ^= byte;
    }
    let mut inner = Blake2s::new();
    inner.update(&inner_pad);
    wipe_secret(&mut inner_pad);
    for part in parts {
        inner.update(part);
    }
    let tag = blake2s::hash(&[&outer_pad, &inner.finalize()]);
    wipe_secret(&mut outer_pad);
    tag
}

fn hkdf(chaining: &[u8; HASH], material: &[u8]) -> ([u8; HASH], [u8; HASH]) {
    let mut temporary = hmac(chaining, &[material]);
    let first = hmac(&temporary, &[&[1]]);
    let second = hmac(&temporary, &[&first, &[2]]);
    wipe_secret(&mut temporary);
    (first, second)
}

struct Symmetric {
    chaining: [u8; HASH],
    hash: [u8; HASH],
    key: Option<[u8; KEY]>,
    counter: u64,
}

impl Symmetric {
    fn new(prologue: &[u8]) -> Symmetric {
        let hash = blake2s::hash(&[NAME]);
        let mut state = Symmetric {
            chaining: hash,
            hash,
            key: None,
            counter: 0,
        };
        state.mix_hash(prologue);
        state
    }

    fn mix_hash(&mut self, data: &[u8]) {
        self.hash = blake2s::hash(&[&self.hash, data]);
    }

    fn mix_key(&mut self, material: &[u8]) {
        let (chaining, key) = hkdf(&self.chaining, material);
        self.chaining = chaining;
        self.key = Some(key);
        self.counter = 0;
    }

    fn encrypt(&mut self, plain: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        let length = if let Some(key) = self.key {
            let length = aead::seal(&key, &nonce(self.counter), &self.hash, plain, out)
                .ok_or(Error::Length)?;
            self.counter += 1;
            length
        } else {
            out.get_mut(..plain.len())
                .ok_or(Error::Length)?
                .copy_from_slice(plain);
            plain.len()
        };
        self.mix_hash(&out[..length]);
        Ok(length)
    }

    fn decrypt(&mut self, message: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        let length = if let Some(key) = self.key {
            let length = message.len().checked_sub(TAG).ok_or(Error::Decrypt)?;
            if out.len() < length {
                return Err(Error::Length);
            }
            aead::open(&key, &nonce(self.counter), &self.hash, message, out)
                .ok_or(Error::Decrypt)?;
            self.counter += 1;
            length
        } else {
            out.get_mut(..message.len())
                .ok_or(Error::Length)?
                .copy_from_slice(message);
            message.len()
        };
        self.mix_hash(message);
        Ok(length)
    }
}

impl Drop for Symmetric {
    fn drop(&mut self) {
        wipe_secret(&mut self.chaining);
        if let Some(key) = self.key.as_mut() {
            wipe_secret(key);
        }
    }
}

pub struct Handshake {
    symmetric: Symmetric,
    role: Role,
    step: u8,
    local: Keypair,
    ephemeral: Keypair,
    remote_ephemeral: [u8; KEY],
    remote: [u8; KEY],
}

impl Handshake {
    #[must_use]
    pub fn new(role: Role, local: &Keypair, ephemeral: Keypair, prologue: &[u8]) -> Handshake {
        Handshake {
            symmetric: Symmetric::new(prologue),
            role,
            step: 0,
            local: local.clone(),
            ephemeral,
            remote_ephemeral: [0; KEY],
            remote: [0; KEY],
        }
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.step == 3
    }

    #[must_use]
    pub fn hash(&self) -> &[u8; HASH] {
        &self.symmetric.hash
    }

    fn writes(&self) -> bool {
        self.step < 3 && (self.step == 1) == (self.role == Role::Responder)
    }

    pub fn write_message(&mut self, payload: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        if !self.writes() {
            return Err(Error::Order);
        }
        let result = self.compose(payload, out);
        self.step = if result.is_ok() {
            self.step + 1
        } else {
            BROKEN
        };
        result
    }

    fn compose(&mut self, payload: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        let fixed = match self.step {
            0 => KEY,
            1 => KEY + SEALED + TAG,
            _ => SEALED + TAG,
        };
        if fixed + payload.len() > MESSAGE.min(out.len()) {
            return Err(Error::Length);
        }
        let mut at = 0;
        if self.step < 2 {
            out[..KEY].copy_from_slice(&self.ephemeral.public);
            self.symmetric.mix_hash(&self.ephemeral.public);
            at = KEY;
        }
        if self.step == 1 {
            let mut shared = self.ephemeral.agree(&self.remote_ephemeral);
            self.symmetric.mix_key(&shared);
            wipe_secret(&mut shared);
        }
        if self.step > 0 {
            let public = self.local.public;
            at += self.symmetric.encrypt(&public, &mut out[at..])?;
            let mut shared = self.local.agree(&self.remote_ephemeral);
            self.symmetric.mix_key(&shared);
            wipe_secret(&mut shared);
        }
        Ok(at + self.symmetric.encrypt(payload, &mut out[at..])?)
    }

    pub fn read_message(&mut self, message: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        if self.step >= 3 || self.writes() {
            return Err(Error::Order);
        }
        let result = self.parse(message, out);
        self.step = if result.is_ok() {
            self.step + 1
        } else {
            BROKEN
        };
        result
    }

    fn parse(&mut self, message: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        if message.len() > MESSAGE {
            return Err(Error::Length);
        }
        let mut rest = message;
        if self.step < 2 {
            let (ephemeral, tail) = rest.split_first_chunk::<KEY>().ok_or(Error::Length)?;
            self.remote_ephemeral = *ephemeral;
            self.symmetric.mix_hash(ephemeral);
            rest = tail;
        }
        if self.step == 1 {
            let mut shared = self.ephemeral.agree(&self.remote_ephemeral);
            self.symmetric.mix_key(&shared);
            wipe_secret(&mut shared);
        }
        if self.step > 0 {
            let (sealed, tail) = rest.split_first_chunk::<SEALED>().ok_or(Error::Length)?;
            let mut remote = [0; KEY];
            self.symmetric.decrypt(sealed, &mut remote)?;
            self.remote = remote;
            let mut shared = self.ephemeral.agree(&self.remote);
            self.symmetric.mix_key(&shared);
            wipe_secret(&mut shared);
            rest = tail;
        }
        self.symmetric.decrypt(rest, out)
    }

    pub fn into_transport(self) -> Result<Transport, Error> {
        if !self.is_finished() {
            return Err(Error::Order);
        }
        let (first, second) = hkdf(&self.symmetric.chaining, &[]);
        let (send, receive) = match self.role {
            Role::Initiator => (first, second),
            Role::Responder => (second, first),
        };
        Ok(Transport {
            send,
            receive,
            remote: self.remote,
            hash: self.symmetric.hash,
        })
    }
}

pub struct Transport {
    send: [u8; KEY],
    receive: [u8; KEY],
    remote: [u8; KEY],
    hash: [u8; HASH],
}

impl Transport {
    #[must_use]
    pub fn remote_static(&self) -> &[u8; KEY] {
        &self.remote
    }

    #[must_use]
    pub fn hash(&self) -> &[u8; HASH] {
        &self.hash
    }

    pub fn write_message(
        &self,
        counter: u64,
        payload: &[u8],
        out: &mut [u8],
    ) -> Result<usize, Error> {
        if counter == u64::MAX {
            return Err(Error::Nonce);
        }
        if payload.len() + TAG > MESSAGE {
            return Err(Error::Length);
        }
        aead::seal(&self.send, &nonce(counter), &[], payload, out).ok_or(Error::Length)
    }

    pub fn read_message(
        &self,
        counter: u64,
        message: &[u8],
        out: &mut [u8],
    ) -> Result<usize, Error> {
        if counter == u64::MAX {
            return Err(Error::Nonce);
        }
        if message.len() > MESSAGE {
            return Err(Error::Length);
        }
        let length = message.len().checked_sub(TAG).ok_or(Error::Decrypt)?;
        if out.len() < length {
            return Err(Error::Length);
        }
        aead::open(&self.receive, &nonce(counter), &[], message, out).ok_or(Error::Decrypt)
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.send.fill(0);
        self.receive.fill(0);
        black_box(&self.send);
        black_box(&self.receive);
    }
}

#[cfg(test)]
mod tests {
    use super::wipe_secret;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut bytes = [0xA5u8; super::KEY];
        wipe_secret(&mut bytes);
        assert_eq!(bytes, [0; super::KEY]);
    }

    #[test]
    fn wipe_secret_overwrites_a_filled_key() {
        let mut bytes = [0x5Au8; super::KEY];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn wipe_secret_overwrites_a_blake2s_block() {
        let mut bytes = [0x5Au8; crate::blake2s::BLOCK];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn mix_key_keeps_its_chaining_and_cipher_key() {
        let mut state = super::Symmetric::new(b"");
        let material = [0xA5u8; super::KEY];
        let expected = super::hkdf(&state.chaining, &material);
        let mut shared = material;
        state.mix_key(&shared);
        super::wipe_secret(&mut shared);
        assert_eq!(shared, [0; super::KEY]);
        assert_eq!(state.chaining, expected.0);
        assert_eq!(state.key, Some(expected.1));
        assert_eq!(state.counter, 0);
    }

    #[test]
    fn hkdf_keeps_its_two_keys() {
        let chaining = [0x11u8; super::HASH];
        let (first, second) = super::hkdf(&chaining, b"material");
        assert_eq!(
            first,
            [
                0xd0, 0x7d, 0x36, 0x59, 0x75, 0x88, 0x7c, 0xdf, 0xe2, 0xfd, 0x9a, 0x9a, 0xc2, 0x0b,
                0x8a, 0x7a, 0xc0, 0x27, 0xfb, 0xd5, 0xc8, 0xe7, 0x7c, 0x8b, 0x57, 0xad, 0x6d, 0x58,
                0xad, 0x0b, 0x79, 0x0a
            ]
        );
        assert_eq!(
            second,
            [
                0x62, 0xda, 0x45, 0x4a, 0x3d, 0x13, 0xd2, 0xe5, 0x61, 0xd7, 0x96, 0x39, 0x6f, 0x69,
                0x73, 0x60, 0x35, 0x43, 0xe2, 0x84, 0xf0, 0x6b, 0xa4, 0x88, 0xd6, 0xf5, 0x66, 0x89,
                0x06, 0x67, 0xf9, 0x5f
            ]
        );
    }
}
