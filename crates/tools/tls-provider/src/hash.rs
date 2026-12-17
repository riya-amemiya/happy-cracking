use sha2::{Digest, Sha256, Sha384};

use crate::digest::HashAlg;

#[derive(Clone)]
pub enum Hash {
    Sha256(Sha256),
    Sha384(Sha384),
}

impl Hash {
    #[must_use]
    pub fn new(alg: HashAlg) -> Option<Self> {
        match alg {
            HashAlg::Sha256 => Some(Self::Sha256(Sha256::new())),
            HashAlg::Sha384 => Some(Self::Sha384(Sha384::new())),
            HashAlg::Sha512 => None,
        }
    }

    #[must_use]
    pub fn alg(&self) -> HashAlg {
        match self {
            Self::Sha256(_) => HashAlg::Sha256,
            Self::Sha384(_) => HashAlg::Sha384,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        match self {
            Self::Sha256(hasher) => hasher.update(data),
            Self::Sha384(hasher) => hasher.update(data),
        }
    }

    #[must_use]
    pub fn current(&self) -> Vec<u8> {
        match self {
            Self::Sha256(hasher) => hasher.clone().finalize().to_vec(),
            Self::Sha384(hasher) => hasher.clone().finalize().to_vec(),
        }
    }
}
