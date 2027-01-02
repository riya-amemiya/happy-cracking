use std::array::from_fn;
use std::hint::black_box;
use std::iter;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;

use hc_aes::HybridAes;
use hc_digest::sha1::{INIT, compress, compress_lanes};
use hc_digest::{Digest, LANES, Sha1};

use crate::Strength;

const ITERATIONS: usize = 1000;
const VERIFIER: usize = 2;
const AUTH: usize = 10;
const BLOCK: usize = 20;
const AES_BLOCK: usize = 16;
const PIECE: usize = 1 << 14;

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

struct Prf {
    inner: [u32; 5],
    outer: [u32; 5],
}

impl Prf {
    fn new(password: &[u8]) -> Self {
        let mut key = [0; 64];
        if let Some(slot) = key.get_mut(..password.len()) {
            slot.copy_from_slice(password);
        } else {
            key[..BLOCK].copy_from_slice(&Sha1::digest(password));
        }
        let state = |pad: u8| {
            let mut state = INIT;
            compress(&mut state, &[key.map(|byte| byte ^ pad)]);
            state
        };
        let inner = state(0x36);
        let outer = state(0x5c);
        wipe_secret(&mut key);
        Self { inner, outer }
    }

    fn mac(&self, message: &[u8]) -> [u8; BLOCK] {
        finish(self.outer, &finish(self.inner, message))
    }

    fn block(&self, salt: &[u8], index: u32) -> [u8; BLOCK] {
        let mut first = [0; BLOCK];
        let length = salt.len() + 4;
        first[..salt.len()].copy_from_slice(salt);
        first[salt.len()..length].copy_from_slice(&index.to_be_bytes());
        let mut next = self.mac(&first[..length]);
        let mut sum = next;
        for _ in 1..ITERATIONS {
            next = self.mac(&next);
            for (sum, byte) in sum.iter_mut().zip(next) {
                *sum ^= byte;
            }
        }
        sum
    }
}

fn finish(mut state: [u32; 5], message: &[u8]) -> [u8; BLOCK] {
    let mut block = [0; 64];
    block[..message.len()].copy_from_slice(message);
    block[message.len()] = 0x80;
    block[56..].copy_from_slice(&((64 + message.len() as u64) * 8).to_be_bytes());
    compress(&mut state, &[block]);
    let mut out = [0; BLOCK];
    for (out, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *out = word.to_be_bytes();
    }
    out
}

const fn verifier_at(strength: Strength) -> (u32, usize) {
    match strength {
        Strength::Aes128 => (2, 12),
        Strength::Aes192 => (3, 8),
        Strength::Aes256 => (4, 4),
    }
}

struct Parts<'a> {
    salt: &'a [u8],
    verifier: &'a [u8; VERIFIER],
    body: &'a [u8],
    auth: &'a [u8; AUTH],
}

impl<'a> Parts<'a> {
    fn split(data: &'a [u8], strength: Strength) -> Option<Self> {
        let (salt, rest) = data.split_at_checked(strength.salt_len())?;
        let (verifier, rest) = rest.split_first_chunk::<VERIFIER>()?;
        let (body, auth) = rest.split_last_chunk::<AUTH>()?;
        Some(Self {
            salt,
            verifier,
            body,
            auth,
        })
    }
}

pub(crate) fn check(data: &[u8], password: &[u8], strength: Strength) -> bool {
    let Some(Parts { salt, verifier, .. }) = Parts::split(data, strength) else {
        return false;
    };
    let (index, at) = verifier_at(strength);
    Prf::new(password).block(salt, index)[at..at + VERIFIER] == *verifier
}

type Words = [[u32; LANES]; 5];

fn keyed(keys: &[[u8; 64]; LANES], pad: u8) -> Words {
    let mut state = INIT.map(|word| [word; LANES]);
    let block: [[u32; LANES]; 16] = from_fn(|n| {
        from_fn(|lane| {
            let bytes: [u8; 4] = from_fn(|at| keys[lane][4 * n + at] ^ pad);
            u32::from_be_bytes(bytes)
        })
    });
    compress_lanes(&mut state, &block);
    state
}

fn mac_lanes(inner: &Words, outer: &Words, block: &mut [[u32; LANES]; 16]) -> Words {
    let mut state = *inner;
    compress_lanes(&mut state, block);
    block[..5].copy_from_slice(&state);
    block[5] = [0x8000_0000; LANES];
    block[6..15].fill([0; LANES]);
    block[15] = [(64 + 20) * 8; LANES];
    let mut state = *outer;
    compress_lanes(&mut state, block);
    block[..5].copy_from_slice(&state);
    state
}

fn block_lanes(passwords: [&[u8]; LANES], salt: &[u8], index: u32) -> [[u8; BLOCK]; LANES] {
    let mut keys = passwords.map(|password| {
        let mut key = [0; 64];
        if let Some(slot) = key.get_mut(..password.len()) {
            slot.copy_from_slice(password);
        } else {
            key[..BLOCK].copy_from_slice(&Sha1::digest(password));
        }
        key
    });
    let inner = keyed(&keys, 0x36);
    let outer = keyed(&keys, 0x5c);
    wipe_secret(keys.as_flattened_mut());
    let mut first = [0; 64];
    let length = salt.len() + 4;
    first[..salt.len()].copy_from_slice(salt);
    first[salt.len()..length].copy_from_slice(&index.to_be_bytes());
    first[length] = 0x80;
    first[56..].copy_from_slice(&((64 + length as u64) * 8).to_be_bytes());
    let bytes = first.as_chunks::<4>().0;
    let mut block: [[u32; LANES]; 16] = from_fn(|n| [u32::from_be_bytes(bytes[n]); LANES]);
    let mut sum = mac_lanes(&inner, &outer, &mut block);
    for _ in 1..ITERATIONS {
        let next = mac_lanes(&inner, &outer, &mut block);
        for (sum, next) in sum.iter_mut().zip(next) {
            *sum = from_fn(|lane| sum[lane] ^ next[lane]);
        }
    }
    from_fn(|lane| {
        let mut out = [0; BLOCK];
        for (out, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(sum) {
            *out = word[lane].to_be_bytes();
        }
        out
    })
}

pub(crate) fn check_lanes(
    data: &[u8],
    passwords: [&[u8]; LANES],
    strength: Strength,
) -> [bool; LANES] {
    if !Sha1::batched() {
        return passwords.map(|password| check(data, password, strength));
    }
    let Some(Parts { salt, verifier, .. }) = Parts::split(data, strength) else {
        return [false; LANES];
    };
    let (index, at) = verifier_at(strength);
    block_lanes(passwords, salt, index).map(|block| block[at..at + VERIFIER] == *verifier)
}

struct Derivation<'a> {
    prf: Prf,
    salt: &'a [u8],
    next: AtomicUsize,
    blocks: [OnceLock<[u8; BLOCK]>; 4],
    count: usize,
}

impl<'a> Derivation<'a> {
    fn new(password: &[u8], salt: &'a [u8], strength: Strength) -> Self {
        Self {
            prf: Prf::new(password),
            salt,
            next: AtomicUsize::new(0),
            blocks: from_fn(|_| OnceLock::new()),
            count: (2 * strength.key_len() + VERIFIER).div_ceil(BLOCK),
        }
    }

    fn work(&self) {
        while let Some((index, slot)) = (1..)
            .zip(&self.blocks[..self.count])
            .nth(self.next.fetch_add(1, Ordering::Relaxed))
        {
            slot.get_or_init(|| self.prf.block(self.salt, index));
        }
    }

    fn keys(&self) -> [u8; 4 * BLOCK] {
        self.work();
        let mut keys = [0; 4 * BLOCK];
        for (key, slot) in keys
            .as_chunks_mut::<BLOCK>()
            .0
            .iter_mut()
            .zip(&self.blocks[..self.count])
        {
            *key = *slot.wait();
        }
        keys
    }
}

struct Session<'a> {
    cipher: HybridAes,
    keys: [u8; 4 * BLOCK],
    key_len: usize,
    body: &'a [u8],
    auth: &'a [u8; AUTH],
}

impl<'a> Session<'a> {
    fn new(keys: [u8; 4 * BLOCK], strength: Strength, parts: &Parts<'a>) -> Option<Self> {
        let key_len = strength.key_len();
        if keys[2 * key_len..2 * key_len + VERIFIER] != *parts.verifier {
            return None;
        }
        Some(Self {
            cipher: HybridAes::new(&keys[..key_len])?,
            keys,
            key_len,
            body: parts.body,
            auth: parts.auth,
        })
    }

    fn open(parts: &Parts<'a>, password: &[u8], strength: Strength) -> Option<Self> {
        let derivation = Derivation::new(password, parts.salt, strength);
        let keys = thread::scope(|scope| {
            if hc_par::threads() > 1 {
                for _ in 1..derivation.count {
                    scope.spawn(|| derivation.work());
                }
            }
            derivation.keys()
        });
        Self::new(keys, strength, parts)
    }

    fn authentic(&self) -> bool {
        let mac = &self.keys[self.key_len..2 * self.key_len];
        let tag = hc_hash::hmac::hmac::<Sha1>(mac, self.body, Sha1::BLOCK_SIZE);
        hc_hash::hmac::ct_eq(&tag[..AUTH], self.auth)
    }
}

fn pipeline<'a, T>(
    parts: &Parts<'a>,
    password: &[u8],
    strength: Strength,
    workers: usize,
    work: &(impl Fn(&Session<'a>) + Sync),
    check: impl FnOnce(&Session<'a>) -> bool + Send,
    lead: impl FnOnce(&Session<'a>) -> Option<T>,
) -> Option<T> {
    let derivation = &Derivation::new(password, parts.salt, strength);
    let session: &OnceLock<Option<Session<'a>>> = &OnceLock::new();
    thread::scope(|scope| {
        let check = scope.spawn(move || {
            derivation.work();
            session.wait().as_ref().is_some_and(check)
        });
        for helper in 0..workers.max(derivation.count.saturating_sub(2)) {
            scope.spawn(move || {
                derivation.work();
                if helper < workers
                    && let Some(session) = session.wait()
                {
                    work(session);
                }
            });
        }
        let out = session
            .get_or_init(|| Session::new(derivation.keys(), strength, parts))
            .as_ref()
            .and_then(lead);
        let authentic = matches!(check.join(), Ok(true));
        out.filter(|_| authentic)
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn decrypt(data: &[u8], password: &[u8], strength: Strength) -> Option<Vec<u8>> {
    let parts = Parts::split(data, strength)?;
    let body = parts.body;
    let mut out = vec![0; body.len()];
    let pieces = out.len().div_ceil(PIECE);
    if pieces < 2 || hc_par::threads() < 2 {
        let session = Session::open(&parts, password, strength)?;
        if !session.authentic() {
            return None;
        }
        session.cipher.apply_ctr_le(1, body, &mut out);
        return Some(out);
    }
    let next = Mutex::new(
        (1_u128..)
            .step_by(PIECE / AES_BLOCK)
            .zip(body.chunks(PIECE).zip(out.chunks_mut(PIECE))),
    );
    let work = |session: &Session<'_>| {
        while let Some((first, (text, piece))) = lock(&next).next() {
            session.cipher.apply_ctr_le(first, text, piece);
        }
    };
    let workers = hc_par::threads().min(pieces) - 1;
    pipeline(
        &parts,
        password,
        strength,
        workers,
        &work,
        Session::authentic,
        |session| {
            work(session);
            Some(())
        },
    )?;
    Some(out)
}

pub(crate) fn inflate(
    data: &[u8],
    password: &[u8],
    strength: Strength,
    limit: usize,
    size: usize,
) -> Option<Vec<u8>> {
    let parts = Parts::split(data, strength)?;
    let body = parts.body;
    let mut plain = vec![0; body.len()];
    let pieces = plain.len().div_ceil(PIECE);
    if pieces < 2 || hc_par::threads() < 2 {
        let session = Session::open(&parts, password, strength)?;
        if !session.authentic() {
            return None;
        }
        session.cipher.apply_ctr_le(1, body, &mut plain);
        return hc_inflate::inflate_pieces([plain.as_slice()], limit, size);
    }
    let ready: Vec<OnceLock<&[u8]>> = iter::repeat_with(OnceLock::new).take(pieces).collect();
    let next = Mutex::new(
        (1_u128..)
            .step_by(PIECE / AES_BLOCK)
            .zip(body.chunks(PIECE))
            .zip(plain.chunks_mut(PIECE).zip(&ready)),
    );
    let work = |session: &Session<'_>| {
        while let Some(((first, text), (piece, slot))) = lock(&next).next() {
            session.cipher.apply_ctr_le(first, text, piece);
            let piece: &[u8] = piece;
            slot.get_or_init(|| piece);
        }
    };
    pipeline(
        &parts,
        password,
        strength,
        0,
        &work,
        |session| {
            work(session);
            session.authentic()
        },
        |_| {
            let out =
                hc_inflate::inflate_pieces(ready.iter().map(|slot| *slot.wait()), limit, size);
            lock(&next).by_ref().for_each(drop);
            out
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut bytes = [0xA5u8; 64];
        wipe_secret(&mut bytes);
        assert_eq!(bytes, [0; 64]);
    }

    #[test]
    fn wipe_secret_overwrites_a_hmac_key_block() {
        let mut bytes = [0x5Au8; 64];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn prf_keeps_its_block() {
        let password: [u8; 8] = from_fn(|at| (at * 29 + 7) as u8);
        let salt: [u8; 16] = from_fn(|at| (at * 17 + 3) as u8);
        let block = Prf::new(&password).block(&salt, 1);
        assert_eq!(
            block,
            [
                0x21, 0x56, 0x99, 0x6a, 0xfe, 0xe4, 0x2b, 0x0b, 0x05, 0x96, 0xf0, 0x25, 0xb5, 0x00,
                0x71, 0xce, 0xc7, 0x71, 0x67, 0x98,
            ]
        );
    }

    #[test]
    fn block_lanes_matches_block_for_every_salt_length() {
        let long = [0x61; 80];
        let passwords: [&[u8]; LANES] = [
            b"",
            b"a",
            b"s3cret",
            b"flag{winzip}",
            &long[..63],
            &long[..64],
            &long[..65],
            &long,
        ];
        let salt: [u8; 16] = from_fn(|at| (at * 17 + 3) as u8);
        for (length, index) in [(8, 2), (12, 3), (16, 4), (16, 1)] {
            assert_eq!(
                block_lanes(passwords, &salt[..length], index),
                passwords.map(|password| Prf::new(password).block(&salt[..length], index)),
                "salt of {length} bytes, block {index}"
            );
        }
    }
}
