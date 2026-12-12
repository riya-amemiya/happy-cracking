use crate::gcm::AesGcm;
use crate::{chacha20, poly1305};

pub const TAG_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AeadError;

pub enum Aead {
    AesGcm(AesGcm),
    ChaCha20Poly1305([u8; 32]),
}

fn chacha_tag(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], ciphertext: &[u8]) -> [u8; 16] {
    let block = chacha20::block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&block[..32]);
    let mut poly = poly1305::Poly1305::new(&poly_key);
    poly.update_padded(aad);
    poly.update_padded(ciphertext);
    let mut lengths = [0u8; 16];
    lengths[..8].copy_from_slice(&(aad.len() as u64).to_le_bytes());
    lengths[8..].copy_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    poly.update_padded(&lengths);
    poly.finalize()
}

impl Aead {
    #[must_use]
    pub fn aes_gcm(key: &[u8]) -> Option<Self> {
        AesGcm::new(key).map(Self::AesGcm)
    }

    #[must_use]
    pub fn chacha20_poly1305(key: &[u8]) -> Option<Self> {
        key.try_into().ok().map(Self::ChaCha20Poly1305)
    }

    #[must_use]
    pub fn seal(&self, nonce: &[u8; 12], aad: &[u8], in_out: &mut [u8]) -> [u8; TAG_LEN] {
        match self {
            Self::AesGcm(gcm) => gcm.seal(nonce, aad, in_out),
            Self::ChaCha20Poly1305(key) => {
                chacha20::xor_stream(key, 1, nonce, in_out);
                chacha_tag(key, nonce, aad, in_out)
            }
        }
    }

    pub fn open(
        &self,
        nonce: &[u8; 12],
        aad: &[u8],
        in_out: &mut [u8],
        tag: &[u8],
    ) -> Result<(), AeadError> {
        match self {
            Self::AesGcm(gcm) => gcm.open(nonce, aad, in_out, tag),
            Self::ChaCha20Poly1305(key) => {
                if !crate::ct::eq(&chacha_tag(key, nonce, aad, in_out), tag) {
                    return Err(AeadError);
                }
                chacha20::xor_stream(key, 1, nonce, in_out);
                Ok(())
            }
        }
    }

    pub fn open_appended<'a>(
        &self,
        nonce: &[u8; 12],
        aad: &[u8],
        in_out: &'a mut [u8],
    ) -> Result<&'a mut [u8], AeadError> {
        let text_len = in_out.len().checked_sub(TAG_LEN).ok_or(AeadError)?;
        let (text, tag) = in_out.split_at_mut(text_len);
        self.open(nonce, aad, text, tag)?;
        Ok(text)
    }
}
