use hc_tls_provider::aead::Aead;
use hc_tls_provider::digest::HashAlg;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cipher {
    Aes128Gcm,
    Aes256Gcm,
    ChaCha20Poly1305,
}

impl Cipher {
    pub fn key_len(self) -> usize {
        match self {
            Self::Aes128Gcm => 16,
            Self::Aes256Gcm | Self::ChaCha20Poly1305 => 32,
        }
    }

    pub fn tls12_iv_len(self) -> usize {
        match self {
            Self::Aes128Gcm | Self::Aes256Gcm => 4,
            Self::ChaCha20Poly1305 => 12,
        }
    }

    pub fn tls12_explicit_len(self) -> usize {
        match self {
            Self::Aes128Gcm | Self::Aes256Gcm => 8,
            Self::ChaCha20Poly1305 => 0,
        }
    }

    pub fn aead(self, key: &[u8]) -> Option<Aead> {
        match self {
            Self::Aes128Gcm | Self::Aes256Gcm => Aead::aes_gcm(key),
            Self::ChaCha20Poly1305 => Aead::chacha20_poly1305(key),
        }
    }

    pub fn limit(self) -> u64 {
        match self {
            Self::Aes128Gcm | Self::Aes256Gcm => 1 << 24,
            Self::ChaCha20Poly1305 => u64::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    Tls13,
    Ecdsa,
    Rsa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suite {
    pub id: u16,
    pub cipher: Cipher,
    pub hash: HashAlg,
    pub auth: Auth,
}

impl Suite {
    pub fn is_tls13(self) -> bool {
        self.auth == Auth::Tls13
    }

    pub fn find(id: u16) -> Option<Self> {
        SUITES.into_iter().find(|suite| suite.id == id)
    }
}

const fn suite(id: u16, cipher: Cipher, hash: HashAlg, auth: Auth) -> Suite {
    Suite {
        id,
        cipher,
        hash,
        auth,
    }
}

pub const SUITES: [Suite; 9] = [
    suite(0x1302, Cipher::Aes256Gcm, HashAlg::Sha384, Auth::Tls13),
    suite(0x1301, Cipher::Aes128Gcm, HashAlg::Sha256, Auth::Tls13),
    suite(
        0x1303,
        Cipher::ChaCha20Poly1305,
        HashAlg::Sha256,
        Auth::Tls13,
    ),
    suite(0xc02c, Cipher::Aes256Gcm, HashAlg::Sha384, Auth::Ecdsa),
    suite(0xc02b, Cipher::Aes128Gcm, HashAlg::Sha256, Auth::Ecdsa),
    suite(
        0xcca9,
        Cipher::ChaCha20Poly1305,
        HashAlg::Sha256,
        Auth::Ecdsa,
    ),
    suite(0xc030, Cipher::Aes256Gcm, HashAlg::Sha384, Auth::Rsa),
    suite(0xc02f, Cipher::Aes128Gcm, HashAlg::Sha256, Auth::Rsa),
    suite(0xcca8, Cipher::ChaCha20Poly1305, HashAlg::Sha256, Auth::Rsa),
];
