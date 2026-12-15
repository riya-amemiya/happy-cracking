use std::marker::PhantomData;

use rustls::crypto::hash::{Context, Hash, HashAlgorithm, Output};
use sha2::{Digest, Sha256, Sha384};

pub struct ShaHash<D> {
    algorithm: HashAlgorithm,
    digest: PhantomData<fn() -> D>,
}

pub static SHA256: ShaHash<Sha256> = ShaHash {
    algorithm: HashAlgorithm::SHA256,
    digest: PhantomData,
};

pub static SHA384: ShaHash<Sha384> = ShaHash {
    algorithm: HashAlgorithm::SHA384,
    digest: PhantomData,
};

impl<D> Hash for ShaHash<D>
where
    D: Digest + Clone + Send + Sync + 'static,
{
    fn start(&self) -> Box<dyn Context> {
        Box::new(ShaContext(D::new()))
    }

    fn hash(&self, data: &[u8]) -> Output {
        Output::new(&D::digest(data))
    }

    fn output_len(&self) -> usize {
        <D as Digest>::output_size()
    }

    fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }
}

struct ShaContext<D>(D);

impl<D> Context for ShaContext<D>
where
    D: Digest + Clone + Send + Sync + 'static,
{
    fn fork_finish(&self) -> Output {
        Output::new(&self.0.clone().finalize())
    }

    fn fork(&self) -> Box<dyn Context> {
        Box::new(Self(self.0.clone()))
    }

    fn finish(self: Box<Self>) -> Output {
        Output::new(&self.0.finalize())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
}
