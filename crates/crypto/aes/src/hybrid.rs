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

const COUNTER_EXTRA: usize = 4;

const COUNTER_GROUP: usize = BATCH + COUNTER_EXTRA;

#[cfg(target_arch = "aarch64")]
const EXTRA: usize = 2;

#[cfg(not(target_arch = "aarch64"))]
const EXTRA: usize = 1;

const GROUP: usize = 2 * BATCH + EXTRA;

#[derive(Clone, Copy)]
struct Plan {
    paired_encryption: bool,
    paired_decryption: bool,
}

#[inline]
fn plan() -> Plan {
    static PLAN: OnceLock<Plan> = OnceLock::new();
    *PLAN.get_or_init(default_plan)
}

#[cfg(all(target_arch = "x86_64", not(fuzzing)))]
#[inline]
fn default_plan() -> Plan {
    use core::arch::x86_64::__cpuid;
    let vendor = __cpuid(0).ebx;
    let signature = __cpuid(1).eax;
    let family = (signature >> 8 & 0xf) + (signature >> 20 & 0xff);
    if vendor == u32::from_le_bytes(*b"Genu") {
        let model = (signature >> 4 & 0xf) | (signature >> 12 & 0xf0);
        return Plan {
            paired_encryption: family == 6 && matches!(model, 0x6a | 0x6c),
            paired_decryption: false,
        };
    }
    let paired = (vendor == u32::from_le_bytes(*b"Auth") || vendor == u32::from_le_bytes(*b"Hygo"))
        && family < 0x1a;
    Plan {
        paired_encryption: paired,
        paired_decryption: paired,
    }
}

#[cfg(target_arch = "aarch64")]
fn default_plan() -> Plan {
    Plan {
        paired_encryption: true,
        paired_decryption: true,
    }
}

#[cfg(not(any(all(target_arch = "x86_64", not(fuzzing)), target_arch = "aarch64")))]
fn default_plan() -> Plan {
    Plan {
        paired_encryption: false,
        paired_decryption: false,
    }
}

#[derive(Clone)]
pub struct HybridAes {
    table: TableAes,
    key: [u8; 32],
    fixsliced: OnceLock<Box<RoundKeys>>,
}

impl HybridAes {
    #[must_use]
    #[inline]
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

    #[inline]
    fn fixsliced(&self) -> &RoundKeys {
        self.fixsliced.get_or_init(|| {
            Box::new(
                RoundKeys::new(&self.key[..self.table.key_len()]).unwrap_or_else(|| unreachable!()),
            )
        })
    }

    #[inline]
    pub fn encrypt_blocks(&self, blocks: &mut [[u8; 16]]) {
        if plan().paired_encryption {
            self.encrypt_pairs(blocks);
        } else {
            self.table.encrypt_blocks(blocks);
        }
    }

    #[inline]
    fn encrypt_pairs(&self, blocks: &mut [[u8; 16]]) {
        let (groups, rest) = blocks.as_chunks_mut::<GROUP>();
        if !groups.is_empty() {
            let fixsliced = self.fixsliced();
            for group in groups {
                let (pairs, looked_up) = group.split_at_mut(2 * BATCH);
                if let ([first, second], [looked_up]) = (
                    pairs.as_chunks_mut::<BATCH>().0,
                    looked_up.as_chunks_mut::<EXTRA>().0,
                ) {
                    fixsliced.encrypt_pair_with(first, second, looked_up, &self.table);
                }
            }
        }
        self.table.encrypt_blocks(rest);
    }

    pub fn apply_ctr_le(&self, counter: u128, input: &[u8], output: &mut [u8]) {
        let mut counters = self.table.counters(counter);
        let mut chunks = output
            .chunks_mut(COUNTER_GROUP * BLOCK)
            .zip(input.chunks(COUNTER_GROUP * BLOCK))
            .peekable();
        if chunks
            .peek()
            .is_some_and(|(output, input)| output.len().min(input.len()) == COUNTER_GROUP * BLOCK)
        {
            let fixsliced = self.fixsliced();
            while let Some((output, input)) = chunks
                .next_if(|(output, input)| output.len().min(input.len()) == COUNTER_GROUP * BLOCK)
            {
                let second = from_fn(|_| counters.second());
                let words = from_fn(|_| counters.second());
                let mut bitsliced = [[0; BLOCK]; BATCH];
                let mut looked_up = [[0; BLOCK]; COUNTER_EXTRA];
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

    #[inline]
    pub fn decrypt_blocks(&self, blocks: &mut [[u8; 16]]) {
        if plan().paired_decryption {
            self.decrypt_pairs(blocks);
        } else {
            self.table.decrypt_blocks(blocks);
        }
    }

    #[inline]
    fn decrypt_pairs(&self, blocks: &mut [[u8; 16]]) {
        let (groups, rest) = blocks.as_chunks_mut::<GROUP>();
        if !groups.is_empty() {
            let fixsliced = self.fixsliced();
            for group in groups {
                let (pairs, looked_up) = group.split_at_mut(2 * BATCH);
                if let ([first, second], [looked_up]) = (
                    pairs.as_chunks_mut::<BATCH>().0,
                    looked_up.as_chunks_mut::<EXTRA>().0,
                ) {
                    fixsliced.decrypt_pair_with(first, second, looked_up, &self.table);
                }
            }
        }
        self.table.decrypt_blocks(rest);
    }
}
