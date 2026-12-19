use std::hint::black_box;

use hc_noise::x25519;

use crate::nist::{self, Curve};
use crate::random::{self, RandomError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    X25519,
    Secp256r1,
    Secp384r1,
}

impl Group {
    pub const ALL: [Self; 3] = [Self::X25519, Self::Secp256r1, Self::Secp384r1];

    #[must_use]
    pub const fn id(self) -> u16 {
        match self {
            Self::X25519 => 0x001d,
            Self::Secp256r1 => 0x0017,
            Self::Secp384r1 => 0x0018,
        }
    }

    #[must_use]
    pub fn from_id(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|group| group.id() == id)
    }

    pub fn start(self) -> Result<KeyShare, RandomError> {
        match self {
            Self::X25519 => {
                let mut secret = [0u8; 32];
                random::fill(&mut secret)?;
                Ok(KeyShare {
                    group: self,
                    public: x25519::public_key(&secret).to_vec(),
                    secret: Secret::X25519(secret),
                })
            }
            Self::Secp256r1 => nist_share(self, nist::p256()),
            Self::Secp384r1 => nist_share(self, nist::p384()),
        }
    }
}

fn nist_share<const N: usize>(
    group: Group,
    curve: &'static Curve<N>,
) -> Result<KeyShare, RandomError> {
    let mut secret = vec![0u8; curve.scalar_len()];
    loop {
        random::fill(&mut secret)?;
        if curve.is_valid_scalar(&secret) {
            break;
        }
    }
    let public = curve
        .encode_uncompressed(&curve.mul(&curve.generator(), &secret))
        .ok_or(RandomError)?;
    Ok(KeyShare {
        group,
        public,
        secret: Secret::Nist(secret),
    })
}

enum Secret {
    X25519([u8; 32]),
    Nist(Vec<u8>),
}

pub struct KeyShare {
    group: Group,
    public: Vec<u8>,
    secret: Secret,
}

fn wipe_secret(bytes: &mut [u8]) {
    bytes.fill(0);
    black_box(bytes);
}

impl Drop for KeyShare {
    fn drop(&mut self) {
        match &mut self.secret {
            Secret::X25519(secret) => wipe_secret(secret),
            Secret::Nist(secret) => wipe_secret(secret),
        }
    }
}

impl KeyShare {
    #[must_use]
    pub fn group(&self) -> Group {
        self.group
    }

    #[must_use]
    pub fn public(&self) -> &[u8] {
        &self.public
    }

    #[must_use]
    pub fn complete(&self, peer: &[u8]) -> Option<Vec<u8>> {
        match (&self.secret, self.group) {
            (Secret::X25519(secret), _) => {
                let peer: [u8; 32] = peer.try_into().ok()?;
                x25519::shared_secret(secret, &peer).map(|shared| shared.to_vec())
            }
            (Secret::Nist(secret), Group::Secp256r1) => nist_complete(nist::p256(), secret, peer),
            (Secret::Nist(secret), _) => nist_complete(nist::p384(), secret, peer),
        }
    }
}

fn nist_complete<const N: usize>(curve: &Curve<N>, secret: &[u8], peer: &[u8]) -> Option<Vec<u8>> {
    let point = curve.decode_uncompressed(peer)?;
    curve.affine_x(&curve.mul(&point, secret))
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
    fn wipe_secret_overwrites_a_nist_length_buffer() {
        let mut bytes = vec![0x5Au8; 48];
        wipe_secret(&mut bytes);
        assert!(bytes.iter().all(|&b| b == 0));
    }
}
