use core::array::from_fn;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use hc_aes::{Aes, SLICED};

use crate::ghash::{Acc, Key, Power, ROWS, Sums, Tables, finish, total};

const CHUNK_BYTES: usize = 16 * SLICED;
const FIRST_BYTES: usize = CHUNK_BYTES - 32;
const SHORT: usize = 8;
const SHORT_BYTES: usize = 16 * (SHORT - 2);
const TABLE_BYTES: usize = 1 << 15;

fn lengths(aad_len: usize, text_len: usize) -> [u8; 16] {
    (u128::from((aad_len as u64) * 8) << 64 | u128::from((text_len as u64) * 8)).to_be_bytes()
}

fn xor(data: &mut [u8], stream: &[[u8; 16]]) {
    for (byte, k) in data.iter_mut().zip(stream.as_flattened()) {
        *byte ^= k;
    }
}

struct Ghash<'a> {
    powers: &'a [Power],
    tables: Option<&'a Tables>,
    y: u128,
    sums: Sums,
    acc: Acc,
    slot: usize,
    carried: bool,
}

impl<'a> Ghash<'a> {
    fn new(key: &'a Key, tables: Option<&'a Tables>, aad: &[u8], text_len: usize) -> Self {
        let blocks = aad.len().div_ceil(16) + text_len.div_ceil(16) + 1;
        let powers = key.powers(if tables.is_some() { 0 } else { blocks });
        let group = if tables.is_some() { ROWS } else { powers.len() };
        let mut ghash = Self {
            powers,
            tables,
            y: 0,
            sums: Sums::default(),
            acc: Acc::default(),
            slot: (group - blocks % group) % group,
            carried: false,
        };
        ghash.absorb_padded(aad);
        ghash
    }

    fn absorb(&mut self, block: &[u8; 16]) {
        if let Some(tables) = self.tables {
            self.look_up(tables, core::slice::from_ref(block));
            return;
        }
        self.multiply(block);
    }

    #[inline(never)]
    fn multiply(&mut self, block: &[u8; 16]) {
        self.powers[self.slot].absorb(&mut self.sums, u128::from_be_bytes(*block) ^ self.y);
        self.y = 0;
        self.slot += 1;
        if self.slot == self.powers.len() {
            self.y = finish(&self.sums);
            self.sums = Sums::default();
            self.slot = 0;
        }
    }

    fn absorb_blocks(&mut self, blocks: &[[u8; 16]]) {
        if let Some(tables) = self.tables {
            self.look_up(tables, blocks);
            return;
        }
        for block in blocks {
            self.absorb(block);
        }
    }

    fn look_up(&mut self, tables: &Tables, mut blocks: &[[u8; 16]]) {
        while !blocks.is_empty() {
            let (now, rest) = blocks.split_at(blocks.len().min(ROWS - self.slot));
            tables.lookups(self.slot, now, &mut self.acc);
            self.slot += now.len();
            if self.slot == ROWS {
                self.carry(tables);
            }
            blocks = rest;
        }
    }

    #[inline(never)]
    fn carry(&mut self, tables: &Tables) {
        let sum = total(&self.acc);
        self.y = if self.carried {
            tables.jump(self.y) ^ sum
        } else {
            sum
        };
        self.carried = true;
        self.acc = Acc::default();
        self.slot = 0;
    }

    fn absorb_padded(&mut self, data: &[u8]) {
        let (blocks, rest) = data.as_chunks::<16>();
        self.absorb_blocks(blocks);
        if !rest.is_empty() {
            let mut block = [0u8; 16];
            block[..rest.len()].copy_from_slice(rest);
            self.absorb(&block);
        }
    }

    fn tag(mut self, mask: &[u8; 16], aad_len: usize, text_len: usize) -> [u8; 16] {
        self.absorb(&lengths(aad_len, text_len));
        (self.y ^ u128::from_be_bytes(*mask)).to_be_bytes()
    }
}

pub struct AesGcm {
    cipher: Aes,
    key: OnceLock<Key>,
    tables: OnceLock<Tables>,
    hashed: AtomicUsize,
}

impl AesGcm {
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        if key.len() != 16 && key.len() != 32 {
            return None;
        }
        Some(Self {
            cipher: Aes::new(key)?,
            key: OnceLock::new(),
            tables: OnceLock::new(),
            hashed: AtomicUsize::new(0),
        })
    }

    fn key(&self) -> &Key {
        self.key.get_or_init(|| {
            let mut h = [0u8; 16];
            self.cipher.encrypt_block(&mut h);
            Key::new(u128::from_be_bytes(h))
        })
    }

    fn tables(&self, len: usize) -> Option<&Tables> {
        if let Some(tables) = self.tables.get() {
            return Some(tables);
        }
        if self.hashed.fetch_add(len, Ordering::Relaxed) + len < TABLE_BYTES {
            return None;
        }
        Some(self.tables.get_or_init(|| Tables::new(self.key())))
    }

    fn ctr(
        &self,
        nonce: &[u8; 12],
        data: &mut [u8],
        mut piece: impl FnMut(&mut [u8], &[[u8; 16]]),
    ) -> [u8; 16] {
        let mut keystream = self.cipher.keystream(nonce);
        let mut stream = [[0u8; 16]; SLICED];
        let (first, rest) = data.split_at_mut(data.len().min(FIRST_BYTES));
        let blocks = &mut stream[..=first.len().div_ceil(16)];
        keystream.fill(1, blocks);
        let mask = blocks[0];
        piece(first, &blocks[1..]);
        let mut counter = SLICED as u32;
        for chunk in rest.chunks_mut(CHUNK_BYTES) {
            let blocks = &mut stream[..chunk.len().div_ceil(16)];
            keystream.fill(counter, blocks);
            piece(chunk, blocks);
            counter = counter.wrapping_add(SLICED as u32);
        }
        mask
    }

    fn short_stream(&self, nonce: &[u8; 12]) -> [[u8; 16]; SHORT] {
        let mut stream: [[u8; 16]; SHORT] = from_fn(|index| {
            let mut block = [0u8; 16];
            block[..12].copy_from_slice(nonce);
            block[12..].copy_from_slice(&(index as u32 + 1).to_be_bytes());
            block
        });
        stream[SHORT - 1] = [0; 16];
        self.cipher.encrypt_blocks(&mut stream);
        self.key
            .get_or_init(|| Key::new(u128::from_be_bytes(stream[SHORT - 1])));
        stream
    }

    fn short_tag(&self, mask: &[u8; 16], aad: &[u8], ciphertext: &[u8]) -> [u8; 16] {
        let tables = self.tables(ciphertext.len());
        let mut ghash = Ghash::new(self.key(), tables, aad, ciphertext.len());
        ghash.absorb_padded(ciphertext);
        ghash.tag(mask, aad.len(), ciphertext.len())
    }

    fn short(aad: &[u8], in_out: &[u8]) -> bool {
        aad.len() <= 16 && in_out.len() <= SHORT_BYTES
    }

    #[must_use]
    pub fn seal(&self, nonce: &[u8; 12], aad: &[u8], in_out: &mut [u8]) -> [u8; 16] {
        if Self::short(aad, in_out) {
            let stream = self.short_stream(nonce);
            xor(in_out, &stream[1..]);
            return self.short_tag(&stream[0], aad, in_out);
        }
        let len = in_out.len();
        let mut ghash = Ghash::new(self.key(), self.tables(len), aad, len);
        let mask = self.ctr(nonce, in_out, |chunk, stream| {
            xor(chunk, stream);
            ghash.absorb_padded(chunk);
        });
        ghash.tag(&mask, aad.len(), len)
    }

    pub fn open(
        &self,
        nonce: &[u8; 12],
        aad: &[u8],
        in_out: &mut [u8],
        tag: &[u8],
    ) -> Result<(), crate::aead::AeadError> {
        if Self::short(aad, in_out) {
            let stream = self.short_stream(nonce);
            if !crate::ct::eq(&self.short_tag(&stream[0], aad, in_out), tag) {
                return Err(crate::aead::AeadError);
            }
            xor(in_out, &stream[1..]);
            return Ok(());
        }
        let len = in_out.len();
        let mut ghash = Ghash::new(self.key(), self.tables(len), aad, len);
        let mask = self.ctr(nonce, in_out, |chunk, stream| {
            ghash.absorb_padded(chunk);
            xor(chunk, stream);
        });
        if !crate::ct::eq(&ghash.tag(&mask, aad.len(), len), tag) {
            self.ctr(nonce, in_out, xor);
            return Err(crate::aead::AeadError);
        }
        Ok(())
    }
}
