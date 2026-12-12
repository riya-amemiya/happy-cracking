use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes256};

enum BlockCipher {
    Aes128(Box<Aes128>),
    Aes256(Box<Aes256>),
}

impl BlockCipher {
    fn encrypt(&self, block: [u8; 16]) -> [u8; 16] {
        let mut array = Array::from(block);
        match self {
            Self::Aes128(cipher) => cipher.encrypt_block(&mut array),
            Self::Aes256(cipher) => cipher.encrypt_block(&mut array),
        }
        array.into()
    }
}

fn bmul64(x: u64, y: u64) -> u64 {
    const M0: u64 = 0x1111_1111_1111_1111;
    const M1: u64 = 0x2222_2222_2222_2222;
    const M2: u64 = 0x4444_4444_4444_4444;
    const M3: u64 = 0x8888_8888_8888_8888;
    let (x0, x1, x2, x3) = (x & M0, x & M1, x & M2, x & M3);
    let (y0, y1, y2, y3) = (y & M0, y & M1, y & M2, y & M3);
    let z0 = x0.wrapping_mul(y0) ^ x1.wrapping_mul(y3) ^ x2.wrapping_mul(y2) ^ x3.wrapping_mul(y1);
    let z1 = x0.wrapping_mul(y1) ^ x1.wrapping_mul(y0) ^ x2.wrapping_mul(y3) ^ x3.wrapping_mul(y2);
    let z2 = x0.wrapping_mul(y2) ^ x1.wrapping_mul(y1) ^ x2.wrapping_mul(y0) ^ x3.wrapping_mul(y3);
    let z3 = x0.wrapping_mul(y3) ^ x1.wrapping_mul(y2) ^ x2.wrapping_mul(y1) ^ x3.wrapping_mul(y0);
    (z0 & M0) | (z1 & M1) | (z2 & M2) | (z3 & M3)
}

struct Ghash {
    h0: u64,
    h1: u64,
    y0: u64,
    y1: u64,
}

impl Ghash {
    fn new(h: [u8; 16]) -> Self {
        let (hi, lo) = h.split_at(8);
        Self {
            h1: u64::from_be_bytes(hi.try_into().unwrap_or([0; 8])),
            h0: u64::from_be_bytes(lo.try_into().unwrap_or([0; 8])),
            y0: 0,
            y1: 0,
        }
    }

    fn block(&mut self, block: &[u8; 16]) {
        let (hi, lo) = block.split_at(8);
        let y1 = self.y1 ^ u64::from_be_bytes(hi.try_into().unwrap_or([0; 8]));
        let y0 = self.y0 ^ u64::from_be_bytes(lo.try_into().unwrap_or([0; 8]));
        let (h0, h1) = (self.h0, self.h1);
        let (h0r, h1r) = (h0.reverse_bits(), h1.reverse_bits());
        let (y0r, y1r) = (y0.reverse_bits(), y1.reverse_bits());
        let z0 = bmul64(y0, h0);
        let z1 = bmul64(y1, h1);
        let mut z2 = bmul64(y0 ^ y1, h0 ^ h1);
        let mut z0h = bmul64(y0r, h0r);
        let mut z1h = bmul64(y1r, h1r);
        let mut z2h = bmul64(y0r ^ y1r, h0r ^ h1r);
        z2 ^= z0 ^ z1;
        z2h ^= z0h ^ z1h;
        z0h = z0h.reverse_bits() >> 1;
        z1h = z1h.reverse_bits() >> 1;
        z2h = z2h.reverse_bits() >> 1;
        let mut v0 = z0;
        let mut v1 = z0h ^ z2;
        let mut v2 = z1 ^ z2h;
        let mut v3 = z1h;
        v3 = (v3 << 1) | (v2 >> 63);
        v2 = (v2 << 1) | (v1 >> 63);
        v1 = (v1 << 1) | (v0 >> 63);
        v0 <<= 1;
        v2 ^= v0 ^ (v0 >> 1) ^ (v0 >> 2) ^ (v0 >> 7);
        v1 ^= (v0 << 63) ^ (v0 << 62) ^ (v0 << 57);
        v3 ^= v1 ^ (v1 >> 1) ^ (v1 >> 2) ^ (v1 >> 7);
        v2 ^= (v1 << 63) ^ (v1 << 62) ^ (v1 << 57);
        self.y0 = v2;
        self.y1 = v3;
    }

    fn update_padded(&mut self, data: &[u8]) {
        for chunk in data.chunks(16) {
            let mut block = [0u8; 16];
            block[..chunk.len()].copy_from_slice(chunk);
            self.block(&block);
        }
    }

    fn finalize(mut self, aad_len: usize, text_len: usize) -> [u8; 16] {
        let mut lengths = [0u8; 16];
        lengths[..8].copy_from_slice(&((aad_len as u64) * 8).to_be_bytes());
        lengths[8..].copy_from_slice(&((text_len as u64) * 8).to_be_bytes());
        self.block(&lengths);
        let mut out = [0u8; 16];
        out[..8].copy_from_slice(&self.y1.to_be_bytes());
        out[8..].copy_from_slice(&self.y0.to_be_bytes());
        out
    }
}

pub struct AesGcm {
    cipher: BlockCipher,
    h: [u8; 16],
}

impl AesGcm {
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        let cipher = match key.len() {
            16 => BlockCipher::Aes128(Box::new(Aes128::new_from_slice(key).ok()?)),
            32 => BlockCipher::Aes256(Box::new(Aes256::new_from_slice(key).ok()?)),
            _ => return None,
        };
        let h = cipher.encrypt([0u8; 16]);
        Some(Self { cipher, h })
    }

    fn counter_block(nonce: &[u8; 12], counter: u32) -> [u8; 16] {
        let mut block = [0u8; 16];
        block[..12].copy_from_slice(nonce);
        block[12..].copy_from_slice(&counter.to_be_bytes());
        block
    }

    fn ctr(&self, nonce: &[u8; 12], data: &mut [u8]) {
        for (i, chunk) in data.chunks_mut(16).enumerate() {
            let stream = self
                .cipher
                .encrypt(Self::counter_block(nonce, 2u32.wrapping_add(i as u32)));
            for (byte, k) in chunk.iter_mut().zip(stream) {
                *byte ^= k;
            }
        }
    }

    fn tag(&self, nonce: &[u8; 12], aad: &[u8], ciphertext: &[u8]) -> [u8; 16] {
        let mut ghash = Ghash::new(self.h);
        ghash.update_padded(aad);
        ghash.update_padded(ciphertext);
        let s = ghash.finalize(aad.len(), ciphertext.len());
        let mask = self.cipher.encrypt(Self::counter_block(nonce, 1));
        let mut tag = [0u8; 16];
        for ((t, a), b) in tag.iter_mut().zip(s).zip(mask) {
            *t = a ^ b;
        }
        tag
    }

    #[must_use]
    pub fn seal(&self, nonce: &[u8; 12], aad: &[u8], in_out: &mut [u8]) -> [u8; 16] {
        self.ctr(nonce, in_out);
        self.tag(nonce, aad, in_out)
    }

    pub fn open(
        &self,
        nonce: &[u8; 12],
        aad: &[u8],
        in_out: &mut [u8],
        tag: &[u8],
    ) -> Result<(), crate::aead::AeadError> {
        let expected = self.tag(nonce, aad, in_out);
        if !crate::ct::eq(&expected, tag) {
            return Err(crate::aead::AeadError);
        }
        self.ctr(nonce, in_out);
        Ok(())
    }
}
