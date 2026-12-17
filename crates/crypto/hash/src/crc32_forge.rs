use std::sync::LazyLock;

use hc_args::Subcommand;
use hc_error::{Context, Result};

use crate::crc32;

#[derive(Subcommand)]
pub enum Crc32ForgeAction {
    #[command(about = "Compute 4 bytes to append to data so the result has a target CRC32")]
    Forge {
        #[arg(help = "Input data (hex-encoded)")]
        input: String,
        #[arg(long, help = "Target CRC32 checksum (hex, e.g. 'deadbeef')")]
        target: String,
    },
    #[command(about = "Verify that appending the forge bytes produces the target CRC32")]
    Verify {
        #[arg(help = "Original data (hex-encoded)")]
        input: String,
        #[arg(long, help = "Forge bytes to append (hex-encoded, 4 bytes)")]
        suffix: String,
        #[arg(long, help = "Expected CRC32 checksum (hex)")]
        target: String,
    },
}

pub const MAX_CRC32_FORGE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_CRC32_TARGET_HEX_LEN: usize = 8;

fn bounded_crc32_hex(hex_str: &str, max_bytes: usize) -> Result<&str> {
    let hex_str = hex_str.trim();
    let max_bytes = max_bytes.min(MAX_CRC32_FORGE_BYTES);
    let max_chars = max_bytes.saturating_mul(2);
    if hex_str.len() > max_chars {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(hex_str)
}

fn crc32_hex_error(hex_str: &str) -> hc_error::Error {
    match hc_encoding::hex::decode_hex(hex_str) {
        Err(err) => err.context("Invalid hex input"),
        Ok(_) => hc_error::err!("Invalid hex input"),
    }
}

const HEX_NIBBLE: [u8; 256] = {
    let mut table = [0xFFu8; 256];
    let mut i = 0u8;
    while i < 10 {
        table[(b'0' + i) as usize] = i;
        i += 1;
    }
    i = 0;
    while i < 6 {
        table[(b'a' + i) as usize] = 10 + i;
        table[(b'A' + i) as usize] = 10 + i;
        i += 1;
    }
    table
};

fn crc32_update(crc: u32, byte: u8, table: &[u32; 256]) -> u32 {
    let index = ((crc ^ u32::from(byte)) & 0xFF) as usize;
    (crc >> 8) ^ table[index]
}

fn crc32_internal_from_hex(hex_str: &str, max_bytes: usize) -> Result<u32> {
    let hex_str = bounded_crc32_hex(hex_str, max_bytes)?;
    let bytes = hex_str.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(crc32_hex_error(hex_str));
    }
    let mut crc = 0xFFFF_FFFFu32;
    let (octets, rest) = bytes.as_chunks::<16>();
    for hex_chunk in octets {
        let mut decoded = [0u8; 8];
        for (slot, &[hi_ch, lo_ch]) in decoded.iter_mut().zip(hex_chunk.as_chunks::<2>().0) {
            let hi = HEX_NIBBLE[hi_ch as usize];
            let lo = HEX_NIBBLE[lo_ch as usize];
            if hi == 0xFF || lo == 0xFF {
                return Err(crc32_hex_error(hex_str));
            }
            *slot = (hi << 4) | lo;
        }
        crc = crc32::fold_chunk8(crc, decoded);
    }
    for &[hi_ch, lo_ch] in rest.as_chunks::<2>().0 {
        let hi = HEX_NIBBLE[hi_ch as usize];
        let lo = HEX_NIBBLE[lo_ch as usize];
        if hi == 0xFF || lo == 0xFF {
            return Err(crc32_hex_error(hex_str));
        }
        crc = crc32::fold_byte(crc, (hi << 4) | lo);
    }
    Ok(crc)
}

pub fn decode_crc32_hex_with_limit(hex_str: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let hex_str = bounded_crc32_hex(hex_str, max_bytes)?;
    hc_encoding::hex::decode_hex(hex_str).context("Invalid hex input")
}

pub fn parse_crc32_target(target: &str) -> Result<u32> {
    if target.len() > MAX_CRC32_TARGET_HEX_LEN {
        hc_error::bail!("Target exceeds maximum length of {MAX_CRC32_TARGET_HEX_LEN}");
    }
    u32::from_str_radix(target, 16).context("Invalid hex target CRC32")
}

pub fn run(action: Crc32ForgeAction) -> Result<()> {
    match action {
        Crc32ForgeAction::Forge { input, target } => {
            let crc_after_data = crc32_internal_from_hex(&input, MAX_CRC32_FORGE_BYTES)?;
            let target_crc = parse_crc32_target(&target)?;
            let forge_bytes = forge_from_internal_state(crc_after_data, target_crc);
            println!("{}", hc_encoding::hex::encode_bytes(&forge_bytes));
        }
        Crc32ForgeAction::Verify {
            input,
            suffix,
            target,
        } => {
            let mut crc = crc32_internal_from_hex(&input, MAX_CRC32_FORGE_BYTES)?;
            let suffix_bytes = decode_crc32_hex_with_limit(&suffix, MAX_CRC32_FORGE_BYTES)?;
            let target_crc = parse_crc32_target(&target)?;
            let table = &*CRC32_TABLE;
            for &byte in &suffix_bytes {
                crc = crc32_update(crc, byte, table);
            }
            let actual = crc ^ 0xFFFF_FFFF;
            if actual == target_crc {
                println!("Match");
            } else {
                println!("Mismatch (expected {target_crc:08x}, got {actual:08x})");
            }
        }
    }
    Ok(())
}

// CRC32 polynomial (reversed, IEEE 802.3).
const CRC32_POLY: u32 = 0xEDB8_8320;

static CRC32_TABLE: LazyLock<[u32; 256]> = LazyLock::new(|| {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut crc = i;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ CRC32_POLY;
            } else {
                crc >>= 1;
            }
        }
        table[i as usize] = crc;
    }
    table
});

static INV_TABLE: LazyLock<[u8; 256]> = LazyLock::new(|| {
    let table = &*CRC32_TABLE;
    let mut inv = [0u8; 256];
    for (i, &entry) in table.iter().enumerate() {
        inv[(entry >> 24) as usize] = i as u8;
    }
    inv
});

#[must_use]
pub fn crc32_compute(data: &[u8]) -> u32 {
    crc32::compute_bytes(data)
}

pub fn forge_crc32_hex(hex_str: &str, target_crc: u32) -> Result<[u8; 4]> {
    let crc_after_data = crc32_internal_from_hex(hex_str, MAX_CRC32_FORGE_BYTES)?;
    Ok(forge_from_internal_state(crc_after_data, target_crc))
}

// Uses reverse CRC32 computation. The CRC32 update is:
//   state_{i+1} = (state_i >> 8) ^ table[(state_i ^ byte_i) & 0xFF]
//
// By reversing 4 steps from the target internal state and matching to the current
// internal state, we can algebraically solve for the 4 unknown bytes.
// The key observation is that the unknown low bytes at each reverse level
// only affect lower bit positions, so they decouple byte-by-byte when
// we set the reversed result equal to the known current state.
fn forge_from_internal_state(crc_after_data: u32, target_crc: u32) -> [u8; 4] {
    let table = &*CRC32_TABLE;
    let target_state = target_crc ^ 0xFFFF_FFFF;
    let inv = &*INV_TABLE;

    // Reverse 4 CRC steps from target_state.
    // At each level, idx = inv[state >> 24], base = (state ^ table[idx]) << 8.
    // The actual previous state is base | L_unknown, where L is the unknown low byte.
    // Since L only occupies bits 0-7, it doesn't affect >> 24, so idx at the next
    // reverse level is independent of the unknowns.
    let i3 = inv[(target_state >> 24) as usize];
    let base3 = (target_state ^ table[i3 as usize]) << 8;

    let i2 = inv[(base3 >> 24) as usize];
    let base2 = (base3 ^ table[i2 as usize]) << 8;

    let i1 = inv[(base2 >> 24) as usize];
    let base1 = (base2 ^ table[i1 as usize]) << 8;

    let i0 = inv[(base1 >> 24) as usize];
    let base0 = (base1 ^ table[i0 as usize]) << 8;

    // After 4 reverses, the result (with all L's = 0) is base0.
    // The actual result with unknowns L0..L3 is:
    //   current_state = base0 ^ (L3 << 24) ^ (L2 << 16) ^ (L1 << 8) ^ L0
    // So the unknowns are simply the bytes of (current_state ^ base0).
    let delta = crc_after_data ^ base0;
    let l3 = ((delta >> 24) & 0xFF) as u8;
    let l2 = ((delta >> 16) & 0xFF) as u8;
    let l1 = ((delta >> 8) & 0xFF) as u8;
    let l0 = (delta & 0xFF) as u8;

    // Recover the actual bytes: byte_i = L_i ^ idx_i
    [l0 ^ i0, l1 ^ i1, l2 ^ i2, l3 ^ i3]
}

#[must_use]
pub fn forge_crc32(data: &[u8], target_crc: u32) -> [u8; 4] {
    let crc_after_data = crc32::compute_bytes(data) ^ 0xFFFF_FFFF;
    forge_from_internal_state(crc_after_data, target_crc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc32_compute_hello() {
        let crc = crc32_compute(b"hello");
        assert_eq!(crc, 0x3610a686);
    }

    #[test]
    fn test_forge_and_verify() {
        let data = b"Hello, World!";
        let target_crc = 0xDEADBEEF_u32;
        let forge_bytes = forge_crc32(data, target_crc);
        let mut combined = data.to_vec();
        combined.extend_from_slice(&forge_bytes);
        assert_eq!(crc32_compute(&combined), target_crc);
    }
}
