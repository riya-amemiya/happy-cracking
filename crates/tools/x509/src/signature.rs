use hc_tls_provider::verify::{ALL, Algorithm};

use crate::Error;
use crate::cert::SignedData;
use crate::der::{self, SEQUENCE};
use crate::path::Budget;

#[derive(Clone, Copy)]
struct PublicKey<'a> {
    algorithm: &'a [u8],
    key: &'a [u8],
}

pub(crate) fn verify_signed_data(
    spki: &[u8],
    signed: &SignedData<'_>,
    budget: &mut Budget,
) -> Result<(), Error> {
    budget.check_signature()?;
    let mut public_key = None;
    let mut wrong_key = false;
    for algorithm in ALL
        .iter()
        .filter(|algorithm| algorithm.signature_alg_id == signed.algorithm)
    {
        let key = match public_key {
            Some(key) => key,
            None => *public_key.insert(parse(spki)?),
        };
        match check(algorithm, &key, signed.data, signed.signature) {
            Err(Error::UnsupportedSignatureAlgorithmForPublicKey) => wrong_key = true,
            result => return result,
        }
    }
    Err(if wrong_key {
        Error::UnsupportedSignatureAlgorithmForPublicKey
    } else {
        Error::UnsupportedSignatureAlgorithm
    })
}

pub(crate) fn verify(
    algorithm: &Algorithm,
    spki: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), Error> {
    check(algorithm, &parse(spki)?, message, signature)
}

fn check(
    algorithm: &Algorithm,
    key: &PublicKey<'_>,
    message: &[u8],
    signature: &[u8],
) -> Result<(), Error> {
    if algorithm.public_key_alg_id != key.algorithm {
        return Err(Error::UnsupportedSignatureAlgorithmForPublicKey);
    }
    if algorithm.verify(key.key, message, signature) {
        Ok(())
    } else {
        Err(Error::InvalidSignatureForPublicKey)
    }
}

fn parse(spki: &[u8]) -> Result<PublicKey<'_>, Error> {
    der::read_all(spki, Error::TrailingData, |reader| {
        Ok(PublicKey {
            algorithm: reader.expect(SEQUENCE)?,
            key: reader.bit_string_without_unused_bits()?,
        })
    })
}
