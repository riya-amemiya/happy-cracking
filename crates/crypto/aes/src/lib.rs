mod fixslice;
mod hybrid;
mod sbox;
mod table;

use fixslice::{BATCH, RoundKeys};

pub use hybrid::HybridAes;
pub use table::TableAes;

pub const BLOCK: usize = 16;

#[derive(Clone)]
pub struct Aes {
    keys: RoundKeys,
}

impl Aes {
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        Some(Self {
            keys: RoundKeys::new(key)?,
        })
    }

    pub fn encrypt_blocks(&self, blocks: &mut [[u8; BLOCK]]) {
        self.apply(blocks, RoundKeys::encrypt);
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
