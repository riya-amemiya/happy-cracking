use hc_noise::aead;

use crate::gcm::AesGcm;

pub const TAG_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AeadError;

pub enum Aead {
    AesGcm(Box<AesGcm>),
    ChaCha20Poly1305([u8; 32]),
}

impl Aead {
    #[must_use]
    pub fn aes_gcm(key: &[u8]) -> Option<Self> {
        AesGcm::new(key).map(|gcm| Self::AesGcm(Box::new(gcm)))
    }

    #[must_use]
    pub fn chacha20_poly1305(key: &[u8]) -> Option<Self> {
        key.try_into().ok().map(Self::ChaCha20Poly1305)
    }

    #[must_use]
    pub fn seal(&self, nonce: &[u8; 12], aad: &[u8], in_out: &mut [u8]) -> [u8; TAG_LEN] {
        match self {
            Self::AesGcm(gcm) => gcm.seal(nonce, aad, in_out),
            Self::ChaCha20Poly1305(key) => aead::seal_in_place(key, nonce, aad, in_out),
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
                let tag = <&[u8; TAG_LEN]>::try_from(tag).map_err(|_| AeadError)?;
                if aead::open_in_place(key, nonce, aad, in_out, tag) {
                    Ok(())
                } else {
                    Err(AeadError)
                }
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
