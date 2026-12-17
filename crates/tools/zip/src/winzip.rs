use std::array::from_fn;

use aes::cipher::consts::U16;
use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes192, Aes256};
use hc_digest::sha1::{INIT, compress};
use hc_digest::{Digest, Sha1};

use crate::Strength;

const ITERATIONS: usize = 1000;
const VERIFIER: usize = 2;
const AUTH: usize = 10;
const BLOCK: usize = 20;
const AES_BLOCK: usize = 16;
const BATCH: usize = 32;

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
        Self {
            inner: state(0x36),
            outer: state(0x5c),
        }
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

pub(crate) fn decrypt(data: &[u8], password: &[u8], strength: Strength) -> Option<Vec<u8>> {
    let Parts {
        salt,
        verifier,
        body,
        auth,
    } = Parts::split(data, strength)?;
    let key_len = strength.key_len();
    let length = 2 * key_len + VERIFIER;
    let prf = Prf::new(password);
    let mut keys = [0; 4 * BLOCK];
    for (index, block) in (1..)
        .zip(keys.as_chunks_mut::<BLOCK>().0)
        .take(length.div_ceil(BLOCK))
    {
        *block = prf.block(salt, index);
    }
    if keys[2 * key_len..length] != *verifier {
        return None;
    }
    let (cipher, mac) = keys[..2 * key_len].split_at(key_len);
    if hc_hash::hmac::hmac::<Sha1>(mac, body, Sha1::BLOCK_SIZE)[..AUTH] != *auth {
        return None;
    }
    Some(match strength {
        Strength::Aes128 => ctr(&Aes128::new_from_slice(cipher).ok()?, body),
        Strength::Aes192 => ctr(&Aes192::new_from_slice(cipher).ok()?, body),
        Strength::Aes256 => ctr(&Aes256::new_from_slice(cipher).ok()?, body),
    })
}

fn ctr<C: BlockCipherEncrypt<BlockSize = U16>>(cipher: &C, body: &[u8]) -> Vec<u8> {
    let mut out = body.to_vec();
    for (first, chunk) in (1_u128..)
        .step_by(BATCH)
        .zip(out.chunks_mut(BATCH * AES_BLOCK))
    {
        let mut stream: [Array<u8, U16>; BATCH] =
            from_fn(|index| Array::from((first + index as u128).to_le_bytes()));
        cipher.encrypt_blocks(&mut stream);
        for (byte, key) in chunk.iter_mut().zip(Array::slice_as_flattened(&stream)) {
            *byte ^= key;
        }
    }
    out
}
