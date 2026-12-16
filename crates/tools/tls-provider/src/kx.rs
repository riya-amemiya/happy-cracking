use std::fmt;

use hc_noise::x25519;
use rustls::crypto::{ActiveKeyExchange, GetRandomFailed, SharedSecret, SupportedKxGroup};
use rustls::{Error, NamedGroup, PeerMisbehaved};

use crate::nist::{self, Curve};
use crate::random;

pub struct X25519Group;

pub struct NistGroup<const N: usize> {
    name: NamedGroup,
    curve: fn() -> &'static Curve<N>,
}

pub static X25519: &dyn SupportedKxGroup = &X25519Group;
pub static SECP256R1: &dyn SupportedKxGroup = &NistGroup {
    name: NamedGroup::secp256r1,
    curve: nist::p256,
};
pub static SECP384R1: &dyn SupportedKxGroup = &NistGroup {
    name: NamedGroup::secp384r1,
    curve: nist::p384,
};

impl fmt::Debug for X25519Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        NamedGroup::X25519.fmt(f)
    }
}

impl<const N: usize> fmt::Debug for NistGroup<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(f)
    }
}

impl SupportedKxGroup for X25519Group {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let mut secret = [0u8; 32];
        random::fill(&mut secret).map_err(|GetRandomFailed| Error::FailedToGetRandomBytes)?;
        Ok(Box::new(X25519Exchange {
            public: x25519::public_key(&secret),
            secret,
        }))
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

struct X25519Exchange {
    secret: [u8; 32],
    public: [u8; 32],
}

impl Drop for X25519Exchange {
    fn drop(&mut self) {
        self.secret.fill(0);
    }
}

impl ActiveKeyExchange for X25519Exchange {
    fn complete(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, Error> {
        let peer: [u8; 32] = peer
            .try_into()
            .map_err(|_| PeerMisbehaved::InvalidKeyShare)?;
        x25519::shared_secret(&self.secret, &peer)
            .map(|secret| SharedSecret::from(&secret[..]))
            .ok_or_else(|| PeerMisbehaved::InvalidKeyShare.into())
    }

    fn pub_key(&self) -> &[u8] {
        &self.public
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519
    }
}

impl<const N: usize> SupportedKxGroup for NistGroup<N> {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let curve = (self.curve)();
        let mut secret = vec![0u8; curve.scalar_len()];
        loop {
            random::fill(&mut secret).map_err(|GetRandomFailed| Error::FailedToGetRandomBytes)?;
            if curve.is_valid_scalar(&secret) {
                break;
            }
        }
        let public = curve
            .encode_uncompressed(&curve.mul(&curve.generator(), &secret))
            .ok_or_else(|| Error::General("generated an invalid key share".into()))?;
        Ok(Box::new(NistExchange {
            name: self.name,
            curve,
            secret,
            public,
        }))
    }

    fn name(&self) -> NamedGroup {
        self.name
    }
}

struct NistExchange<const N: usize> {
    name: NamedGroup,
    curve: &'static Curve<N>,
    secret: Vec<u8>,
    public: Vec<u8>,
}

impl<const N: usize> Drop for NistExchange<N> {
    fn drop(&mut self) {
        self.secret.fill(0);
    }
}

impl<const N: usize> ActiveKeyExchange for NistExchange<N> {
    fn complete(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, Error> {
        let point = self
            .curve
            .decode_uncompressed(peer)
            .ok_or(PeerMisbehaved::InvalidKeyShare)?;
        self.curve
            .affine_x(&self.curve.mul(&point, &self.secret))
            .map(SharedSecret::from)
            .ok_or_else(|| PeerMisbehaved::InvalidKeyShare.into())
    }

    fn pub_key(&self) -> &[u8] {
        &self.public
    }

    fn group(&self) -> NamedGroup {
        self.name
    }
}
