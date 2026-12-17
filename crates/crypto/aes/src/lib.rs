mod fixslice;
mod hybrid;
mod sbox;
mod sliced;
mod table;
mod wide;

use fixslice::{BATCH, RoundKeys};

pub use hybrid::HybridAes;
pub use table::TableAes;

pub const BLOCK: usize = 16;

const WIDE: usize = wide::BLOCKS;

pub const SLICED: usize = sliced::BLOCKS;

#[derive(Clone)]
pub struct Aes {
    keys: RoundKeys,
}

pub struct Keystream<'a> {
    aes: &'a Aes,
    nonce: [u8; 12],
    head: Option<wide::Head>,
    sliced: Option<sliced::Head>,
}

impl Keystream<'_> {
    pub fn fill(&mut self, first: u32, mut blocks: &mut [[u8; BLOCK]]) {
        let mut counter = first;
        let skip = counter as usize % SLICED;
        if skip != 0 && skip <= WIDE && blocks.len() >= SLICED - skip {
            let mut chunk = [[0; BLOCK]; SLICED];
            self.sliced_chunk(counter - skip as u32, &mut chunk);
            let (now, rest) = blocks.split_at_mut(SLICED - skip);
            now.copy_from_slice(&chunk[skip..]);
            counter = counter.wrapping_add(now.len() as u32);
            blocks = rest;
        }
        if (counter as usize).is_multiple_of(SLICED) {
            let (chunks, rest) = blocks.as_chunks_mut::<SLICED>();
            for chunk in chunks {
                self.sliced_chunk(counter, chunk);
                counter = counter.wrapping_add(SLICED as u32);
            }
            blocks = rest;
        }
        self.fill_wide(counter, blocks);
    }

    fn sliced_chunk(&mut self, first: u32, chunk: &mut [[u8; BLOCK]; SLICED]) {
        let keys = &self.aes.keys;
        if self.sliced.as_ref().is_none_or(|head| !head.fits(first)) {
            self.sliced = Some(keys.sliced_head(&self.nonce, first));
        }
        if let Some(head) = &self.sliced {
            keys.encrypt_sliced(head, first, chunk);
        }
    }

    fn fill_wide(&mut self, first: u32, blocks: &mut [[u8; BLOCK]]) {
        let (chunks, rest) = blocks.as_chunks_mut::<WIDE>();
        let mut counter = first;
        if !chunks.is_empty() {
            let keys = &self.aes.keys;
            let head = self
                .head
                .get_or_insert_with(|| keys.counter_head(&self.nonce));
            for chunk in chunks {
                keys.encrypt_counters(head, counter, chunk);
                counter = counter.wrapping_add(WIDE as u32);
            }
        }
        for (index, block) in (0u32..).zip(rest.iter_mut()) {
            block[..12].copy_from_slice(&self.nonce);
            block[12..].copy_from_slice(&counter.wrapping_add(index).to_be_bytes());
        }
        self.aes.encrypt_blocks(rest);
    }
}

impl Aes {
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        Some(Self {
            keys: RoundKeys::new(key)?,
        })
    }

    #[must_use]
    pub fn keystream(&self, nonce: &[u8; 12]) -> Keystream<'_> {
        Keystream {
            aes: self,
            nonce: *nonce,
            head: None,
            sliced: None,
        }
    }

    pub fn encrypt_blocks(&self, blocks: &mut [[u8; BLOCK]]) {
        let (pairs, rest) = blocks.as_chunks_mut::<{ 2 * WIDE }>();
        for pair in pairs {
            self.keys.encrypt_pair(pair);
        }
        let (chunks, rest) = rest.as_chunks_mut::<WIDE>();
        for chunk in chunks {
            self.keys.encrypt_wide(chunk);
        }
        if rest.len() > 3 * BATCH {
            let mut chunk = [[0; BLOCK]; WIDE];
            chunk[..rest.len()].copy_from_slice(rest);
            self.keys.encrypt_wide(&mut chunk);
            rest.copy_from_slice(&chunk[..rest.len()]);
            return;
        }
        if !cfg!(target_arch = "aarch64") {
            self.apply(rest, RoundKeys::encrypt);
            return;
        }
        let (twos, rest) = rest.as_chunks_mut::<{ 2 * BATCH }>();
        for two in twos {
            self.keys.encrypt_two(two);
        }
        if rest.len() > BATCH {
            let mut two = [[0; BLOCK]; 2 * BATCH];
            two[..rest.len()].copy_from_slice(rest);
            self.keys.encrypt_two(&mut two);
            rest.copy_from_slice(&two[..rest.len()]);
        } else {
            self.apply(rest, RoundKeys::encrypt);
        }
    }

    pub fn decrypt_blocks(&self, blocks: &mut [[u8; BLOCK]]) {
        self.apply(blocks, RoundKeys::decrypt);
    }

    pub fn encrypt_block(&self, block: &mut [u8; BLOCK]) {
        self.encrypt_blocks(core::slice::from_mut(block));
    }

    pub fn decrypt_block(&self, block: &mut [u8; BLOCK]) {
        self.decrypt_blocks(core::slice::from_mut(block));
    }

    #[inline]
    fn apply(&self, blocks: &mut [[u8; BLOCK]], pass: fn(&RoundKeys, &mut [[u8; BLOCK]; BATCH])) {
        let (batches, tail) = blocks.as_chunks_mut::<BATCH>();
        for batch in batches {
            pass(&self.keys, batch);
        }
        if !tail.is_empty() {
            let mut batch = [[0; BLOCK]; BATCH];
            batch[..tail.len()].copy_from_slice(tail);
            pass(&self.keys, &mut batch);
            tail.copy_from_slice(&batch[..tail.len()]);
        }
    }
}
