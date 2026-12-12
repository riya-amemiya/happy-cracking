use std::marker::PhantomData;

use rustls::crypto::hmac::{Hmac, Key, Tag};
use sha2::{Digest, Sha256, Sha384, Sha512};

pub struct HmacSha<D, const BLOCK: usize>(PhantomData<fn() -> D>);

pub static HMAC_SHA256: HmacSha<Sha256, 64> = HmacSha(PhantomData);
pub static HMAC_SHA384: HmacSha<Sha384, 128> = HmacSha(PhantomData);
pub static HMAC_SHA512: HmacSha<Sha512, 128> = HmacSha(PhantomData);

impl<D, const BLOCK: usize> Hmac for HmacSha<D, BLOCK>
where
    D: Digest + Clone + Send + Sync + 'static,
{
    fn with_key(&self, key: &[u8]) -> Box<dyn Key> {
        Box::new(HmacKey::<D>::new::<BLOCK>(key))
    }

    fn hash_output_len(&self) -> usize {
        <D as Digest>::output_size()
    }
}

struct HmacKey<D> {
    inner: D,
    outer: D,
}

impl<D: Digest> HmacKey<D> {
    fn new<const BLOCK: usize>(key: &[u8]) -> Self {
        let mut block = [0u8; BLOCK];
        if key.len() > BLOCK {
            let digest = D::digest(key);
            block[..digest.len()].copy_from_slice(&digest);
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let mut inner = D::new();
        inner.update(block.map(|b| b ^ 0x36));
        let mut outer = D::new();
        outer.update(block.map(|b| b ^ 0x5c));
        block.fill(0);
        Self { inner, outer }
    }
}

impl<D> Key for HmacKey<D>
where
    D: Digest + Clone + Send + Sync + 'static,
{
    fn sign_concat(&self, first: &[u8], middle: &[&[u8]], last: &[u8]) -> Tag {
        let mut inner = self.inner.clone();
        inner.update(first);
        for part in middle {
            inner.update(part);
        }
        inner.update(last);
        let mut outer = self.outer.clone();
        outer.update(inner.finalize());
        Tag::new(&outer.finalize())
    }

    fn tag_len(&self) -> usize {
        <D as Digest>::output_size()
    }
}
