use crate::chacha20::{BATCH, ChaCha20};
use std::cell::RefCell;
use std::fs::File;
use std::hint::black_box;
use std::io::{self, Read};
use std::sync::OnceLock;

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

static SOURCE: OnceLock<File> = OnceLock::new();

pub fn fill(bytes: &mut [u8]) -> io::Result<()> {
    let file = if let Some(file) = SOURCE.get() {
        file
    } else {
        let file = File::open("/dev/urandom")?;
        SOURCE.get_or_init(|| file)
    };
    (&*file).read_exact(bytes)
}

#[cfg(unix)]
fn seed(key: &mut [u8; 32]) -> io::Result<()> {
    fill(key)
}

#[cfg(not(unix))]
fn seed(key: &mut [u8; 32]) -> io::Result<()> {
    use std::hash::{BuildHasher, RandomState};
    for (index, chunk) in key.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        *chunk = RandomState::new().hash_one(index).to_le_bytes();
    }
    Ok(())
}

const WORDS: usize = BATCH / 8;
const BLOCKS: u32 = (BATCH / 64) as u32;

fn nonce(epoch: u64) -> [u8; 12] {
    let mut nonce = [0; 12];
    nonce[..8].copy_from_slice(&epoch.to_le_bytes());
    nonce
}

pub struct Rng {
    key: [u8; 32],
    epoch: u64,
    cipher: ChaCha20,
    counter: u32,
    words: [u64; WORDS],
    at: usize,
}

impl Rng {
    pub fn new() -> io::Result<Rng> {
        let mut key = [0; 32];
        seed(&mut key)?;
        Ok(Rng::from_key(&key))
    }

    #[must_use]
    pub fn from_key(key: &[u8; 32]) -> Rng {
        Rng {
            key: *key,
            epoch: 0,
            cipher: ChaCha20::new(key, &nonce(0)),
            counter: 0,
            words: [0; WORDS],
            at: WORDS,
        }
    }

    fn refill(&mut self) {
        let mut bytes = [0; BATCH];
        self.cipher.apply(self.counter, &mut bytes);
        for (word, chunk) in self.words.iter_mut().zip(bytes.as_chunks::<8>().0) {
            *word = u64::from_le_bytes(*chunk);
        }
        self.at = 0;
        let (counter, wrapped) = self.counter.overflowing_add(BLOCKS);
        self.counter = counter;
        if wrapped {
            self.epoch = self.epoch.wrapping_add(1);
            self.cipher = ChaCha20::new(&self.key, &nonce(self.epoch));
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        if self.at == WORDS {
            self.refill();
        }
        let word = self.words[self.at];
        self.at += 1;
        word
    }

    pub fn fill(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(8) {
            chunk.copy_from_slice(&self.next_u64().to_le_bytes()[..chunk.len()]);
        }
    }

    #[must_use]
    pub fn fork(&mut self) -> Rng {
        let mut key = [0; 32];
        self.fill(&mut key);
        Rng::from_key(&key)
    }
}

impl Drop for Rng {
    fn drop(&mut self) {
        wipe_secret(&mut self.key);
        self.cipher = ChaCha20::new(&[0; 32], &[0; 12]);
        black_box(&self.cipher);
        self.words.fill(0);
        black_box(&self.words);
    }
}

const SPAN: u64 = 1 << 57;

pub struct Below {
    bound: u64,
    span: u64,
    floor: u64,
    count: usize,
}

impl Below {
    #[must_use]
    pub fn new(bound: usize) -> Below {
        let bound = (bound as u64).max(1);
        let mut span = bound;
        let mut count = 1;
        while count < 64 {
            match span.checked_mul(bound) {
                Some(next) if next <= SPAN => span = next,
                _ => break,
            }
            count += 1;
        }
        Below {
            bound,
            span,
            floor: span.wrapping_neg() % span,
            count,
        }
    }

    pub fn fill(&self, rng: &mut Rng, out: &mut [usize]) {
        for chunk in out.chunks_mut(self.count) {
            let mut fraction = loop {
                let word = rng.next_u64();
                if word.wrapping_mul(self.span) >= self.floor {
                    break word;
                }
            };
            for slot in chunk {
                let wide = u128::from(fraction) * u128::from(self.bound);
                fraction = wide as u64;
                *slot = (wide >> 64) as usize;
            }
        }
    }
}

const RESEED: u32 = 1024;
const STRETCH: usize = 1 << 20;

pub struct Secret {
    key: [u8; 32],
}

impl Secret {
    pub fn new() -> io::Result<Secret> {
        let mut key = [0; 32];
        fill(&mut key)?;
        Ok(Secret { key })
    }

    #[must_use]
    pub fn from_key(key: &[u8; 32]) -> Secret {
        Secret { key: *key }
    }

    pub fn reseed(&mut self) -> io::Result<()> {
        let mut fresh = [0; 32];
        fill(&mut fresh)?;
        for (byte, fresh) in self.key.iter_mut().zip(fresh) {
            *byte ^= fresh;
        }
        Ok(())
    }

    pub fn fill(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(STRETCH) {
            let cipher = ChaCha20::new(&self.key, &[0; 12]);
            let first = cipher.block(0);
            self.key.copy_from_slice(&first[..32]);
            let (head, tail) = chunk.split_at_mut(chunk.len().min(32));
            head.copy_from_slice(&first[32..32 + head.len()]);
            tail.fill(0);
            cipher.apply(1, tail);
        }
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe_secret(&mut self.key);
    }
}

thread_local! {
    static SECRET: RefCell<Option<(Secret, u32)>> = const { RefCell::new(None) };
}

pub fn secret(bytes: &mut [u8]) -> io::Result<()> {
    SECRET.with_borrow_mut(|slot| {
        let (secret, left) = match slot.take() {
            Some(held) => slot.insert(held),
            None => slot.insert((Secret::new()?, RESEED)),
        };
        if *left == 0 {
            secret.reseed()?;
            *left = RESEED;
        }
        *left -= 1;
        secret.fill(bytes);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::wipe_secret;

    #[test]
    fn wipe_secret_overwrites_bytes() {
        let mut bytes = [0xA5u8; 32];
        wipe_secret(&mut bytes);
        assert_eq!(bytes, [0; 32]);
    }

    #[test]
    fn wipe_secret_overwrites_a_filled_key() {
        let mut bytes = [0x5Au8; 32];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&byte| byte == 0));
    }
}
