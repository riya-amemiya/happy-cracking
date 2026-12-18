use std::collections::HashSet;
use std::io::{IoSlice, Write};

use hc_aes::{HybridAes, TableAes};
use hc_args::Subcommand;
use hc_error::Result;

#[derive(Subcommand)]
pub enum AesCipherAction {
    #[command(about = "AES-128 ECB encrypt (hex key, hex plaintext)")]
    EcbEncrypt {
        #[arg(help = "Plaintext (hex string, must be multiple of 16 bytes)")]
        input: String,
        #[arg(short, long, help = "Key (hex string, 16 bytes / 32 hex chars)")]
        key: String,
    },
    #[command(about = "AES-128 ECB decrypt (hex key, hex ciphertext)")]
    EcbDecrypt {
        #[arg(help = "Ciphertext (hex string, must be multiple of 16 bytes)")]
        input: String,
        #[arg(short, long, help = "Key (hex string, 16 bytes / 32 hex chars)")]
        key: String,
    },
    #[command(about = "AES-128 CBC encrypt (hex key, hex IV, hex plaintext)")]
    CbcEncrypt {
        #[arg(help = "Plaintext (hex string, must be multiple of 16 bytes)")]
        input: String,
        #[arg(short, long, help = "Key (hex string, 16 bytes)")]
        key: String,
        #[arg(long, help = "Initialization vector (hex string, 16 bytes)")]
        iv: String,
    },
    #[command(about = "AES-128 CBC decrypt (hex key, hex IV, hex ciphertext)")]
    CbcDecrypt {
        #[arg(help = "Ciphertext (hex string, must be multiple of 16 bytes)")]
        input: String,
        #[arg(short, long, help = "Key (hex string, 16 bytes)")]
        key: String,
        #[arg(long, help = "Initialization vector (hex string, 16 bytes)")]
        iv: String,
    },
    #[command(about = "Detect ECB mode by finding duplicate 16-byte blocks")]
    EcbDetect {
        #[arg(help = "Ciphertext (hex string)")]
        input: String,
    },
}

pub fn run(action: AesCipherAction) -> Result<()> {
    match action {
        AesCipherAction::EcbEncrypt { input, key } => {
            print_aes_blocks(input, &parse_key(&key)?, Mode::EcbEncrypt)?;
        }
        AesCipherAction::EcbDecrypt { input, key } => {
            print_aes_blocks(input, &parse_key(&key)?, Mode::EcbDecrypt)?;
        }
        AesCipherAction::CbcEncrypt { input, key, iv } => {
            let key = parse_key(&key)?;
            print_aes_blocks(input, &key, Mode::CbcEncrypt(parse_iv(&iv)?))?;
        }
        AesCipherAction::CbcDecrypt { input, key, iv } => {
            let key = parse_key(&key)?;
            print_aes_blocks(input, &key, Mode::CbcDecrypt(parse_iv(&iv)?))?;
        }
        AesCipherAction::EcbDetect { input } => {
            let (detected, duplicates) = ecb_detect(&input)?;
            if detected {
                println!("ECB mode detected! Found {duplicates} duplicate block(s):");
                println!("The ciphertext contains repeated 16-byte blocks, suggesting ECB mode.");
            } else {
                println!("No duplicate blocks found. Likely not ECB mode.");
            }
        }
    }
    Ok(())
}

pub const MAX_AES_BYTES: usize = 16 * 1024 * 1024;
const AES128_KEY_BYTES: usize = 16;
const AES_BLOCK_BYTES: usize = 16;
const CHUNK_BYTES: usize = 4096;
const FIRST_BYTES: usize = 16;
const STREAM_BYTES: usize = 16 * 1024;

const CBC_DECRYPT_BLOCKS: usize = 160;
#[cfg(target_arch = "x86_64")]
const ENCRYPT_HYBRID_BLOCKS: usize = 1024;
#[cfg(not(target_arch = "x86_64"))]
const ENCRYPT_HYBRID_BLOCKS: usize = 2048;
const DECRYPT_HYBRID_BLOCKS: usize = 2048;

fn bounded_aes_hex(hex_str: &str, max_bytes: usize) -> Result<&str> {
    let hex_str = hex_str.trim();
    let max_bytes = max_bytes.min(MAX_AES_BYTES);
    let max_chars = max_bytes.saturating_mul(2);
    if hex_str.len() > max_chars {
        hc_error::bail!(
            "Input exceeds maximum size of {max_bytes} bytes to prevent Denial of Service"
        );
    }
    Ok(hex_str)
}

fn invalid_aes_hex<T>(hex_str: &str) -> Result<T> {
    match hc_encoding::hex::decode_hex(hex_str) {
        Err(err) => Err(err.context("Failed to decode hex input")),
        Ok(_) => Err(hc_error::err!("Failed to decode hex input")),
    }
}

pub fn decode_aes_hex_with_limit(hex_str: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let hex_str = bounded_aes_hex(hex_str, max_bytes)?;
    hc_encoding::hex::decode_hex_with_limit(hex_str, max_bytes)
        .or_else(|_| invalid_aes_hex(hex_str))
}

fn require_aes_block_hex(hex_input: &str) -> Result<&str> {
    let hex_str = bounded_aes_hex(hex_input, MAX_AES_BYTES)?;
    if hex_str.is_empty() {
        hc_error::bail!("Input must not be empty");
    }
    let bytes = hex_str.as_bytes();
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return invalid_aes_hex(hex_str);
    }
    if !pairs.len().is_multiple_of(AES_BLOCK_BYTES) {
        hc_error::bail!(
            "Input length must be a multiple of 16 bytes, got {} bytes",
            pairs.len()
        );
    }
    Ok(hex_str)
}

fn pieces(bytes: usize) -> impl DoubleEndedIterator<Item = (usize, usize)> {
    let doubling = (0..=CHUNK_BYTES.ilog2() - FIRST_BYTES.ilog2())
        .map(|step| {
            if step == 0 {
                0
            } else {
                FIRST_BYTES << (step - 1)
            }
        })
        .map(|offset| (offset, offset.max(FIRST_BYTES)));
    let chunks = (CHUNK_BYTES..bytes)
        .step_by(CHUNK_BYTES)
        .map(|offset| (offset, CHUNK_BYTES));
    doubling
        .chain(chunks)
        .filter(move |&(offset, _)| offset < bytes)
        .map(move |(offset, len)| (offset, len.min(bytes - offset)))
}

fn decode_text(input: String) -> Result<(Vec<u8>, usize)> {
    let hex_str = require_aes_block_hex(&input)?;
    let start = input.len() - input.trim_start().len();
    let end = start + hex_str.len();
    let mut text = input.into_bytes();
    text.truncate(end);
    text.drain(..start);
    let bytes = text.len() / 2;
    for (offset, raw) in pieces(bytes) {
        let mut first = [0; 2 * FIRST_BYTES];
        let (out, rest) = text.split_at_mut(offset * 2);
        let (hex, out): (&[u8], &mut [u8]) = if offset == 0 {
            first[..raw * 2].copy_from_slice(&rest[..raw * 2]);
            (&first[..raw * 2], &mut rest[..raw])
        } else {
            (&rest[..raw * 2], &mut out[offset..offset + raw])
        };
        if !hc_encoding::hex::decode_to_slice(hex, out) {
            return Err(hc_encoding::hex::invalid_digit(hex, offset * 2)
                .context("Failed to decode hex input"));
        }
    }
    Ok((text, bytes))
}

fn encode_text(mut text: Vec<u8>, bytes: usize) -> Result<Vec<u8>> {
    for (offset, raw) in pieces(bytes).rev() {
        let mut first = [0; FIRST_BYTES];
        let (block, out) = text.split_at_mut(offset * 2);
        let (block, out) = if offset == 0 {
            first[..raw].copy_from_slice(&out[..raw]);
            (&first[..raw], &mut out[..raw * 2])
        } else {
            (&block[offset..offset + raw], &mut out[..raw * 2])
        };
        if !hc_encoding::hex::encode_to_slice(block, out) {
            hc_error::bail!("Failed to encode hex output");
        }
    }
    Ok(text)
}

#[derive(Clone, Copy)]
enum Mode {
    EcbEncrypt,
    EcbDecrypt,
    CbcEncrypt([u8; AES_BLOCK_BYTES]),
    CbcDecrypt([u8; AES_BLOCK_BYTES]),
}

enum Engine {
    Table(TableAes),
    Hybrid(HybridAes),
}

impl Engine {
    fn new(key: &[u8; AES128_KEY_BYTES], blocks: usize, hybrid: usize) -> Result<Self> {
        let engine = if blocks < hybrid {
            TableAes::new(key).map(Self::Table)
        } else {
            HybridAes::new(key).map(Self::Hybrid)
        };
        engine.ok_or_else(|| key_length_error(key.len()))
    }

    fn encrypt(&self, blocks: &mut [[u8; AES_BLOCK_BYTES]]) {
        match self {
            Self::Table(cipher) => cipher.encrypt_blocks(blocks),
            Self::Hybrid(cipher) => cipher.encrypt_blocks(blocks),
        }
    }

    fn decrypt(&self, blocks: &mut [[u8; AES_BLOCK_BYTES]]) {
        match self {
            Self::Table(cipher) => cipher.decrypt_blocks(blocks),
            Self::Hybrid(cipher) => cipher.decrypt_blocks(blocks),
        }
    }
}

enum Transform {
    EcbEncrypt(Engine),
    EcbDecrypt(Engine),
    CbcEncrypt(TableAes, [u8; AES_BLOCK_BYTES]),
    CbcDecrypt(Engine, [u8; AES_BLOCK_BYTES]),
}

impl Transform {
    fn new(key: &[u8; AES128_KEY_BYTES], mode: Mode, blocks: usize) -> Result<Self> {
        Ok(match mode {
            Mode::EcbEncrypt => Self::EcbEncrypt(Engine::new(key, blocks, ENCRYPT_HYBRID_BLOCKS)?),
            Mode::EcbDecrypt => Self::EcbDecrypt(Engine::new(key, blocks, DECRYPT_HYBRID_BLOCKS)?),
            Mode::CbcEncrypt(iv) => Self::CbcEncrypt(
                TableAes::new(key).ok_or_else(|| key_length_error(key.len()))?,
                iv,
            ),
            Mode::CbcDecrypt(iv) => {
                Self::CbcDecrypt(Engine::new(key, blocks, DECRYPT_HYBRID_BLOCKS)?, iv)
            }
        })
    }

    fn apply(&mut self, blocks: &mut [[u8; AES_BLOCK_BYTES]]) {
        match self {
            Self::EcbEncrypt(engine) => engine.encrypt(blocks),
            Self::EcbDecrypt(engine) => engine.decrypt(blocks),
            Self::CbcEncrypt(cipher, iv) => cipher.cbc_encrypt_blocks(iv, blocks),
            Self::CbcDecrypt(engine, prev) => cbc_decrypt_blocks(engine, prev, blocks),
        }
    }
}

fn cbc_decrypt_blocks(
    engine: &Engine,
    prev: &mut [u8; AES_BLOCK_BYTES],
    blocks: &mut [[u8; AES_BLOCK_BYTES]],
) {
    let mut ciphertext = [[0; AES_BLOCK_BYTES]; CBC_DECRYPT_BLOCKS];
    for chunk in blocks.chunks_mut(CBC_DECRYPT_BLOCKS) {
        let ciphertext = &mut ciphertext[..chunk.len()];
        ciphertext.copy_from_slice(chunk);
        engine.decrypt(chunk);
        for (block, &next) in chunk.iter_mut().zip(&*ciphertext) {
            for (b, p) in block.iter_mut().zip(*prev) {
                *b ^= p;
            }
            *prev = next;
        }
    }
}

fn crypt_aes_blocks(hex_input: &str, key: &[u8; AES128_KEY_BYTES], mode: Mode) -> Result<String> {
    let (mut text, bytes) = decode_text(hex_input.to_owned())?;
    let blocks = text[..bytes].as_chunks_mut::<AES_BLOCK_BYTES>().0;
    Transform::new(key, mode, blocks.len())?.apply(blocks);
    Ok(String::from_utf8(encode_text(text, bytes)?)?)
}

fn print_aes_blocks(input: String, key: &[u8; AES128_KEY_BYTES], mode: Mode) -> Result<()> {
    let (mut text, bytes) = decode_text(input)?;
    let mut transform = Transform::new(key, mode, bytes / AES_BLOCK_BYTES)?;
    let mut out = std::io::stdout().lock();
    if bytes < 2 * STREAM_BYTES {
        transform.apply(text[..bytes].as_chunks_mut::<AES_BLOCK_BYTES>().0);
        write_line(&mut out, &encode_text(text, bytes)?)?;
    } else {
        let (blocks, spare) = text.split_at_mut(bytes);
        let first = if bytes < 3 * STREAM_BYTES {
            STREAM_BYTES
        } else {
            (2 * STREAM_BYTES).min(bytes / 2 / AES_BLOCK_BYTES * AES_BLOCK_BYTES)
        };
        let (first, rest) = blocks.split_at_mut(first);
        let last = rest.len().div_ceil(STREAM_BYTES);
        for (index, chunk) in std::iter::once(first)
            .chain(rest.chunks_mut(STREAM_BYTES))
            .enumerate()
        {
            transform.apply(chunk.as_chunks_mut::<AES_BLOCK_BYTES>().0);
            let hex = &mut spare[..chunk.len() * 2];
            if !hc_encoding::hex::encode_to_slice(chunk, hex) {
                hc_error::bail!("Failed to encode hex output");
            }
            if index == last {
                write_line(&mut out, hex)?;
            } else {
                out.write_all(hex)?;
            }
        }
    }
    Ok(())
}

fn write_line(out: &mut impl Write, text: &[u8]) -> std::io::Result<()> {
    let mut parts = [IoSlice::new(text), IoSlice::new(b"\n")];
    let mut parts = &mut parts[..];
    while !parts.is_empty() {
        match out.write_vectored(parts) {
            Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
            Ok(written) => IoSlice::advance_slices(&mut parts, written),
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

fn key_length_error(len: usize) -> hc_error::Error {
    hc_error::err!("AES-128 key must be exactly 16 bytes (32 hex chars), got {len} bytes")
}

fn parse_key(hex_key: &str) -> Result<[u8; AES128_KEY_BYTES]> {
    let mut key = [0; AES128_KEY_BYTES];
    if hc_encoding::hex::decode_to_slice(hex_key.trim().as_bytes(), &mut key) {
        return Ok(key);
    }
    let key_bytes = decode_aes_hex_with_limit(hex_key, AES128_KEY_BYTES)?;
    key_bytes
        .as_slice()
        .try_into()
        .map_err(|_| key_length_error(key_bytes.len()))
}

fn parse_iv(hex_iv: &str) -> Result<[u8; AES_BLOCK_BYTES]> {
    let mut iv = [0; AES_BLOCK_BYTES];
    if hc_encoding::hex::decode_to_slice(hex_iv.trim().as_bytes(), &mut iv) {
        return Ok(iv);
    }
    let iv_bytes = decode_aes_hex_with_limit(hex_iv, AES128_KEY_BYTES)?;
    if iv_bytes.len() != AES_BLOCK_BYTES {
        hc_error::bail!(
            "IV must be exactly 16 bytes (32 hex chars), got {} bytes",
            iv_bytes.len()
        );
    }
    iv.copy_from_slice(&iv_bytes);
    Ok(iv)
}

pub fn ecb_encrypt(hex_input: &str, hex_key: &str) -> Result<String> {
    crypt_aes_blocks(hex_input, &parse_key(hex_key)?, Mode::EcbEncrypt)
}

pub fn ecb_decrypt(hex_input: &str, hex_key: &str) -> Result<String> {
    crypt_aes_blocks(hex_input, &parse_key(hex_key)?, Mode::EcbDecrypt)
}

pub fn cbc_encrypt(hex_input: &str, hex_key: &str, hex_iv: &str) -> Result<String> {
    let key = parse_key(hex_key)?;
    crypt_aes_blocks(hex_input, &key, Mode::CbcEncrypt(parse_iv(hex_iv)?))
}

pub fn cbc_decrypt(hex_input: &str, hex_key: &str, hex_iv: &str) -> Result<String> {
    let key = parse_key(hex_key)?;
    crypt_aes_blocks(hex_input, &key, Mode::CbcDecrypt(parse_iv(hex_iv)?))
}

pub fn ecb_detect(hex_input: &str) -> Result<(bool, usize)> {
    let bytes = decode_aes_hex_with_limit(hex_input, MAX_AES_BYTES)?;
    if bytes.len() < 16 {
        return Ok((false, 0));
    }

    let blocks: Vec<&[u8]> = bytes.chunks(16).collect();
    let unique: HashSet<&[u8]> = blocks.iter().copied().collect();

    let duplicates = blocks.len() - unique.len();
    Ok((duplicates > 0, duplicates))
}
