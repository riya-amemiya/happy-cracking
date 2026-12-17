use core::array::from_fn;
use std::sync::OnceLock;

use crate::BLOCK;
use crate::fixslice::{BATCH, RoundKeys};
use crate::table::TableAes;

fn xor(output: &mut [u8], input: &[u8], stream: &[u8]) {
    for ((output, input), key) in output.iter_mut().zip(input).zip(stream) {
        *output = input ^ key;
    }
}

const ENCRYPT_EXTRA: usize = 4;

const DECRYPT_EXTRA: usize = 4;

const ENCRYPT_GROUP: usize = BATCH + ENCRYPT_EXTRA;

const DECRYPT_GROUP: usize = BATCH + DECRYPT_EXTRA;

#[derive(Clone)]
pub struct HybridAes {
    table: TableAes,
    key: [u8; 32],
    fixsliced: OnceLock<Box<RoundKeys>>,
}

impl HybridAes {
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        let table = TableAes::new(key)?;
        let mut stored = [0; 32];
        stored[..key.len()].copy_from_slice(key);
        Some(Self {
            table,
            key: stored,
            fixsliced: OnceLock::new(),
        })
    }

    fn fixsliced(&self) -> &RoundKeys {
        self.fixsliced.get_or_init(|| {
            Box::new(
                RoundKeys::new(&self.key[..self.table.key_len()]).unwrap_or_else(|| unreachable!()),
            )
        })
    }

    pub fn encrypt_blocks(&self, blocks: &mut [[u8; 16]]) {
        let (groups, rest) = blocks.as_chunks_mut::<ENCRYPT_GROUP>();
        if !groups.is_empty() {
            let fixsliced = self.fixsliced();
            for group in groups {
                let (bitsliced, looked_up) = group.split_at_mut(BATCH);
                for (bitsliced, looked_up) in bitsliced
                    .as_chunks_mut::<BATCH>()
                    .0
                    .iter_mut()
                    .zip(looked_up.as_chunks_mut::<ENCRYPT_EXTRA>().0)
                {
                    fixsliced.encrypt_with(bitsliced, looked_up, &self.table);
                }
            }
        }
        for block in rest {
            self.table.encrypt_block(block);
        }
    }

    pub fn apply_ctr_le(&self, counter: u128, input: &[u8], output: &mut [u8]) {
        let mut counters = self.table.counters(counter);
        let mut chunks = output
            .chunks_mut(ENCRYPT_GROUP * BLOCK)
            .zip(input.chunks(ENCRYPT_GROUP * BLOCK))
            .peekable();
        if chunks
            .peek()
            .is_some_and(|(output, input)| output.len().min(input.len()) == ENCRYPT_GROUP * BLOCK)
        {
            let fixsliced = self.fixsliced();
            while let Some((output, input)) = chunks
                .next_if(|(output, input)| output.len().min(input.len()) == ENCRYPT_GROUP * BLOCK)
            {
                let second = from_fn(|_| counters.second());
                let words = from_fn(|_| counters.second());
                let mut bitsliced = [[0; BLOCK]; BATCH];
                let mut looked_up = [[0; BLOCK]; ENCRYPT_EXTRA];
                fixsliced.encrypt_counters_with(
                    second,
                    words,
                    &mut bitsliced,
                    &mut looked_up,
                    &self.table,
                );
                let (output, rest) = output.split_at_mut(BATCH * BLOCK);
                let (input, others) = input.split_at(BATCH * BLOCK);
                xor(output, input, bitsliced.as_flattened());
                xor(rest, others, looked_up.as_flattened());
            }
        }
        for (output, input) in chunks {
            for (output, input) in output.chunks_mut(BLOCK).zip(input.chunks(BLOCK)) {
                let mut stream = [[0; BLOCK]];
                self.table
                    .finish_from::<1, 3>([counters.second()], &mut stream);
                xor(output, input, stream.as_flattened());
            }
        }
    }

    pub fn decrypt_blocks(&self, blocks: &mut [[u8; 16]]) {
        let (groups, rest) = blocks.as_chunks_mut::<DECRYPT_GROUP>();
        if !groups.is_empty() {
            let fixsliced = self.fixsliced();
            for group in groups {
                let (bitsliced, looked_up) = group.split_at_mut(BATCH);
                for (bitsliced, looked_up) in bitsliced
                    .as_chunks_mut::<BATCH>()
                    .0
                    .iter_mut()
                    .zip(looked_up.as_chunks_mut::<DECRYPT_EXTRA>().0)
                {
                    fixsliced.decrypt_with(bitsliced, looked_up, &self.table);
                }
            }
        }
        for block in rest {
            self.table.decrypt_block(block);
        }
    }
}
