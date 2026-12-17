use std::fmt;

use crate::digest::HashAlg;
use crate::rsa::Padding;
use crate::{ecdsa, ed25519, nist, rsa};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    EcdsaP256(HashAlg),
    EcdsaP384(HashAlg),
    Ed25519,
    Rsa(Padding, HashAlg),
}

pub struct Algorithm {
    pub public_key_alg_id: &'static [u8],
    pub signature_alg_id: &'static [u8],
    kind: Kind,
}

impl fmt::Debug for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Algorithm").field(&self.kind).finish()
    }
}

impl Algorithm {
    #[must_use]
    pub fn verify(&self, public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
        match self.kind {
            Kind::EcdsaP256(hash) => {
                ecdsa::verify(nist::p256(), hash, public_key, message, signature)
            }
            Kind::EcdsaP384(hash) => {
                ecdsa::verify(nist::p384(), hash, public_key, message, signature)
            }
            Kind::Ed25519 => ed25519::verify(public_key, message, signature),
            Kind::Rsa(padding, hash) => rsa::verify(padding, hash, public_key, message, signature),
        }
    }
}

const ECDSA_P256: &[u8] = &[
    0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d,
    0x03, 0x01, 0x07,
];
const ECDSA_P384: &[u8] = &[
    0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x05, 0x2b, 0x81, 0x04, 0x00, 0x22,
];
const ECDSA_SHA256: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const ECDSA_SHA384: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03];
const ED25519_ID: &[u8] = &[0x06, 0x03, 0x2b, 0x65, 0x70];
const RSA_ENCRYPTION: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00,
];
const RSA_PKCS1_SHA256: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b, 0x05, 0x00,
];
const RSA_PKCS1_SHA384: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c, 0x05, 0x00,
];
const RSA_PKCS1_SHA512: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d, 0x05, 0x00,
];
const RSA_PKCS1_SHA256_ABSENT_PARAMS: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b,
];
const RSA_PKCS1_SHA384_ABSENT_PARAMS: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c,
];
const RSA_PKCS1_SHA512_ABSENT_PARAMS: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d,
];
const RSA_PSS_SHA256: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a, 0x30, 0x34, 0xa0, 0x0f, 0x30,
    0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0xa1, 0x1c,
    0x30, 0x1a, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x08, 0x30, 0x0d, 0x06,
    0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00, 0xa2, 0x03, 0x02, 0x01,
    0x20,
];
const RSA_PSS_SHA384: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a, 0x30, 0x34, 0xa0, 0x0f, 0x30,
    0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02, 0x05, 0x00, 0xa1, 0x1c,
    0x30, 0x1a, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x08, 0x30, 0x0d, 0x06,
    0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02, 0x05, 0x00, 0xa2, 0x03, 0x02, 0x01,
    0x30,
];
const RSA_PSS_SHA512: &[u8] = &[
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a, 0x30, 0x34, 0xa0, 0x0f, 0x30,
    0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03, 0x05, 0x00, 0xa1, 0x1c,
    0x30, 0x1a, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x08, 0x30, 0x0d, 0x06,
    0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03, 0x05, 0x00, 0xa2, 0x03, 0x02, 0x01,
    0x40,
];

macro_rules! algorithm {
    ($name:ident, $key:expr, $sig:expr, $kind:expr) => {
        pub static $name: Algorithm = Algorithm {
            public_key_alg_id: $key,
            signature_alg_id: $sig,
            kind: $kind,
        };
    };
}

algorithm!(
    ECDSA_P256_SHA256,
    ECDSA_P256,
    ECDSA_SHA256,
    Kind::EcdsaP256(HashAlg::Sha256)
);
algorithm!(
    ECDSA_P256_SHA384,
    ECDSA_P256,
    ECDSA_SHA384,
    Kind::EcdsaP256(HashAlg::Sha384)
);
algorithm!(
    ECDSA_P384_SHA256,
    ECDSA_P384,
    ECDSA_SHA256,
    Kind::EcdsaP384(HashAlg::Sha256)
);
algorithm!(
    ECDSA_P384_SHA384,
    ECDSA_P384,
    ECDSA_SHA384,
    Kind::EcdsaP384(HashAlg::Sha384)
);
algorithm!(ED25519, ED25519_ID, ED25519_ID, Kind::Ed25519);
algorithm!(
    RSA_PKCS1_2048_8192_SHA256,
    RSA_ENCRYPTION,
    RSA_PKCS1_SHA256,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha256)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA384,
    RSA_ENCRYPTION,
    RSA_PKCS1_SHA384,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha384)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA512,
    RSA_ENCRYPTION,
    RSA_PKCS1_SHA512,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha512)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS,
    RSA_ENCRYPTION,
    RSA_PKCS1_SHA256_ABSENT_PARAMS,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha256)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA384_ABSENT_PARAMS,
    RSA_ENCRYPTION,
    RSA_PKCS1_SHA384_ABSENT_PARAMS,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha384)
);
algorithm!(
    RSA_PKCS1_2048_8192_SHA512_ABSENT_PARAMS,
    RSA_ENCRYPTION,
    RSA_PKCS1_SHA512_ABSENT_PARAMS,
    Kind::Rsa(Padding::Pkcs1, HashAlg::Sha512)
);
algorithm!(
    RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
    RSA_ENCRYPTION,
    RSA_PSS_SHA256,
    Kind::Rsa(Padding::Pss, HashAlg::Sha256)
);
algorithm!(
    RSA_PSS_2048_8192_SHA384_LEGACY_KEY,
    RSA_ENCRYPTION,
    RSA_PSS_SHA384,
    Kind::Rsa(Padding::Pss, HashAlg::Sha384)
);
algorithm!(
    RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
    RSA_ENCRYPTION,
    RSA_PSS_SHA512,
    Kind::Rsa(Padding::Pss, HashAlg::Sha512)
);

pub static ALL: [&Algorithm; 14] = [
    &ECDSA_P256_SHA256,
    &ECDSA_P256_SHA384,
    &ECDSA_P384_SHA256,
    &ECDSA_P384_SHA384,
    &ED25519,
    &RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
    &RSA_PSS_2048_8192_SHA384_LEGACY_KEY,
    &RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
    &RSA_PKCS1_2048_8192_SHA256,
    &RSA_PKCS1_2048_8192_SHA384,
    &RSA_PKCS1_2048_8192_SHA512,
    &RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS,
    &RSA_PKCS1_2048_8192_SHA384_ABSENT_PARAMS,
    &RSA_PKCS1_2048_8192_SHA512_ABSENT_PARAMS,
];

static FOR_ECDSA_P384_SHA384: [&Algorithm; 2] = [&ECDSA_P384_SHA384, &ECDSA_P256_SHA384];
static FOR_ECDSA_P256_SHA256: [&Algorithm; 2] = [&ECDSA_P256_SHA256, &ECDSA_P384_SHA256];
static FOR_ED25519: [&Algorithm; 1] = [&ED25519];
static FOR_RSA_PSS_SHA512: [&Algorithm; 1] = [&RSA_PSS_2048_8192_SHA512_LEGACY_KEY];
static FOR_RSA_PSS_SHA384: [&Algorithm; 1] = [&RSA_PSS_2048_8192_SHA384_LEGACY_KEY];
static FOR_RSA_PSS_SHA256: [&Algorithm; 1] = [&RSA_PSS_2048_8192_SHA256_LEGACY_KEY];
static FOR_RSA_PKCS1_SHA512: [&Algorithm; 1] = [&RSA_PKCS1_2048_8192_SHA512];
static FOR_RSA_PKCS1_SHA384: [&Algorithm; 1] = [&RSA_PKCS1_2048_8192_SHA384];
static FOR_RSA_PKCS1_SHA256: [&Algorithm; 1] = [&RSA_PKCS1_2048_8192_SHA256];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    EcdsaP384Sha384,
    EcdsaP256Sha256,
    Ed25519,
    RsaPssSha512,
    RsaPssSha384,
    RsaPssSha256,
    RsaPkcs1Sha512,
    RsaPkcs1Sha384,
    RsaPkcs1Sha256,
}

impl Scheme {
    pub const ALL: [Self; 9] = [
        Self::EcdsaP384Sha384,
        Self::EcdsaP256Sha256,
        Self::Ed25519,
        Self::RsaPssSha512,
        Self::RsaPssSha384,
        Self::RsaPssSha256,
        Self::RsaPkcs1Sha512,
        Self::RsaPkcs1Sha384,
        Self::RsaPkcs1Sha256,
    ];

    #[must_use]
    pub const fn id(self) -> u16 {
        match self {
            Self::EcdsaP384Sha384 => 0x0503,
            Self::EcdsaP256Sha256 => 0x0403,
            Self::Ed25519 => 0x0807,
            Self::RsaPssSha512 => 0x0806,
            Self::RsaPssSha384 => 0x0805,
            Self::RsaPssSha256 => 0x0804,
            Self::RsaPkcs1Sha512 => 0x0601,
            Self::RsaPkcs1Sha384 => 0x0501,
            Self::RsaPkcs1Sha256 => 0x0401,
        }
    }

    #[must_use]
    pub fn from_id(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|scheme| scheme.id() == id)
    }

    #[must_use]
    pub const fn is_rsa(self) -> bool {
        matches!(
            self,
            Self::RsaPssSha512
                | Self::RsaPssSha384
                | Self::RsaPssSha256
                | Self::RsaPkcs1Sha512
                | Self::RsaPkcs1Sha384
                | Self::RsaPkcs1Sha256
        )
    }

    #[must_use]
    pub const fn in_tls13(self) -> bool {
        !matches!(
            self,
            Self::RsaPkcs1Sha512 | Self::RsaPkcs1Sha384 | Self::RsaPkcs1Sha256
        )
    }

    #[must_use]
    pub fn algorithms(self) -> &'static [&'static Algorithm] {
        match self {
            Self::EcdsaP384Sha384 => &FOR_ECDSA_P384_SHA384,
            Self::EcdsaP256Sha256 => &FOR_ECDSA_P256_SHA256,
            Self::Ed25519 => &FOR_ED25519,
            Self::RsaPssSha512 => &FOR_RSA_PSS_SHA512,
            Self::RsaPssSha384 => &FOR_RSA_PSS_SHA384,
            Self::RsaPssSha256 => &FOR_RSA_PSS_SHA256,
            Self::RsaPkcs1Sha512 => &FOR_RSA_PKCS1_SHA512,
            Self::RsaPkcs1Sha384 => &FOR_RSA_PKCS1_SHA384,
            Self::RsaPkcs1Sha256 => &FOR_RSA_PKCS1_SHA256,
        }
    }
}
