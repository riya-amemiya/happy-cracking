use std::fmt;

use rustls::SignatureScheme;
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{
    AlgorithmIdentifier, InvalidSignature, SignatureVerificationAlgorithm, alg_id,
};

use crate::digest::HashAlg;
use crate::rsa::Padding;
use crate::{ecdsa, ed25519, nist, rsa};

#[derive(Clone, Copy, Debug)]
enum Kind {
    EcdsaP256(HashAlg),
    EcdsaP384(HashAlg),
    Ed25519,
    Rsa(Padding, HashAlg),
}

pub struct Algorithm {
    public_key_alg_id: AlgorithmIdentifier,
    signature_alg_id: AlgorithmIdentifier,
    kind: Kind,
}

impl fmt::Debug for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Algorithm").field(&self.kind).finish()
    }
}

impl SignatureVerificationAlgorithm for Algorithm {
    fn verify_signature(
        &self,
        public_key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), InvalidSignature> {
        let valid = match self.kind {
            Kind::EcdsaP256(hash) => {
                ecdsa::verify(nist::p256(), hash, public_key, message, signature)
            }
            Kind::EcdsaP384(hash) => {
                ecdsa::verify(nist::p384(), hash, public_key, message, signature)
            }
            Kind::Ed25519 => ed25519::verify(public_key, message, signature),
            Kind::Rsa(padding, hash) => rsa::verify(padding, hash, public_key, message, signature),
        };
        if valid { Ok(()) } else { Err(InvalidSignature) }
    }

    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        self.public_key_alg_id
    }

    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        self.signature_alg_id
    }
}

const RSA_PKCS1_SHA256_ABSENT_PARAMS: AlgorithmIdentifier = AlgorithmIdentifier::from_slice(&[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b,
]);
const RSA_PKCS1_SHA384_ABSENT_PARAMS: AlgorithmIdentifier = AlgorithmIdentifier::from_slice(&[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c,
]);
const RSA_PKCS1_SHA512_ABSENT_PARAMS: AlgorithmIdentifier = AlgorithmIdentifier::from_slice(&[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d,
]);

macro_rules! algorithm {
    ($name:ident, $key:expr, $sig:expr, $kind:expr) => {
        pub static $name: &dyn SignatureVerificationAlgorithm = &Algorithm {
            public_key_alg_id: $key,
            signature_alg_id: $sig,
            kind: $kind,
        };
    };
}

algorithm!(
    ECDSA_P256_SHA256,
    alg_id::ECDSA_P256,
    alg_id::ECDSA_SHA256,
    Kind::EcdsaP256(HashAlg::Sha256)
);
algorithm!(
    ECDSA_P256_SHA384,
    alg_id::ECDSA_P256,
    alg_id::ECDSA_SHA384,
    Kind::EcdsaP256(HashAlg::Sha384)
);
algorithm!(
    ECDSA_P384_SHA256,
    alg_id::ECDSA_P384,
    alg_id::ECDSA_SHA256,
    Kind::EcdsaP384(HashAlg::Sha256)
);
algorithm!(
    ECDSA_P384_SHA384,
    alg_id::ECDSA_P384,
    alg_id::ECDSA_SHA384,
    Kind::EcdsaP384(HashAlg::Sha384)
);
algorithm!(ED25519, alg_id::ED25519, alg_id::ED25519, Kind::Ed25519);
algorithm!(
    RSA_PKCS1_2048_8192_SHA256,
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PKCS1_SHA256,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha256)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA384,
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PKCS1_SHA384,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha384)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA512,
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PKCS1_SHA512,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha512)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS,
    alg_id::RSA_ENCRYPTION,
    RSA_PKCS1_SHA256_ABSENT_PARAMS,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha256)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA384_ABSENT_PARAMS,
    alg_id::RSA_ENCRYPTION,
    RSA_PKCS1_SHA384_ABSENT_PARAMS,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha384)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA512_ABSENT_PARAMS,
    alg_id::RSA_ENCRYPTION,
    RSA_PKCS1_SHA512_ABSENT_PARAMS,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha512)
);
algorithm!(
    RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PSS_SHA256,
    Kind::Rsa(Padding::Pss, HashAlg::Sha256)
);
algorithm!(
    RSA_PSS_2048_8192_SHA384_LEGACY_KEY,
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PSS_SHA384,
    Kind::Rsa(Padding::Pss, HashAlg::Sha384)
);
algorithm!(
    RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
    alg_id::RSA_ENCRYPTION,
    alg_id::RSA_PSS_SHA512,
    Kind::Rsa(Padding::Pss, HashAlg::Sha512)
);

pub static SUPPORTED_SIG_ALGS: WebPkiSupportedAlgorithms = WebPkiSupportedAlgorithms {
    all: &[
        ECDSA_P256_SHA256,
        ECDSA_P256_SHA384,
        ECDSA_P384_SHA256,
        ECDSA_P384_SHA384,
        ED25519,
        RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
        RSA_PSS_2048_8192_SHA384_LEGACY_KEY,
        RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
        RSA_PKCS1_2048_8192_SHA256,
        RSA_PKCS1_2048_8192_SHA384,
        RSA_PKCS1_2048_8192_SHA512,
        RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS,
        RSA_PKCS1_2048_8192_SHA384_ABSENT_PARAMS,
        RSA_PKCS1_2048_8192_SHA512_ABSENT_PARAMS,
    ],
    mapping: &[
        (
            SignatureScheme::ECDSA_NISTP384_SHA384,
            &[ECDSA_P384_SHA384, ECDSA_P256_SHA384],
        ),
        (
            SignatureScheme::ECDSA_NISTP256_SHA256,
            &[ECDSA_P256_SHA256, ECDSA_P384_SHA256],
        ),
        (SignatureScheme::ED25519, &[ED25519]),
        (
            SignatureScheme::RSA_PSS_SHA512,
            &[RSA_PSS_2048_8192_SHA512_LEGACY_KEY],
        ),
        (
            SignatureScheme::RSA_PSS_SHA384,
            &[RSA_PSS_2048_8192_SHA384_LEGACY_KEY],
        ),
        (
            SignatureScheme::RSA_PSS_SHA256,
            &[RSA_PSS_2048_8192_SHA256_LEGACY_KEY],
        ),
        (
            SignatureScheme::RSA_PKCS1_SHA512,
            &[RSA_PKCS1_2048_8192_SHA512],
        ),
        (
            SignatureScheme::RSA_PKCS1_SHA384,
            &[RSA_PKCS1_2048_8192_SHA384],
        ),
        (
            SignatureScheme::RSA_PKCS1_SHA256,
            &[RSA_PKCS1_2048_8192_SHA256],
        ),
    ],
};
