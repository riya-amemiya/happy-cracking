mod common;

use common::unhex;
use hc_tls_provider::tls12::{
    TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256, TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384,
    TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256, TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256,
    TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384, TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256,
};
use rustls::crypto::KeyExchangeAlgorithm;
use rustls::crypto::cipher::{AeadKey, InboundOpaqueMessage, OutboundChunks, OutboundPlainMessage};
use rustls::{
    ConnectionTrafficSecrets, ContentType, Error, ProtocolVersion, SignatureScheme,
    SupportedCipherSuite, Tls12CipherSuite,
};

const IV: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const SEQ: u64 = 7;
const MSG: &[u8] = b"flag{tls}";

fn suite(s: SupportedCipherSuite) -> &'static Tls12CipherSuite {
    match s {
        SupportedCipherSuite::Tls12(inner) => inner,
        SupportedCipherSuite::Tls13(_) => unreachable!(),
    }
}

fn key() -> AeadKey {
    AeadKey::from(std::array::from_fn::<u8, 32, _>(|i| i as u8))
}

fn split_iv(s: SupportedCipherSuite) -> (&'static [u8], &'static [u8]) {
    IV.split_at(suite(s).aead_alg.key_block_shape().fixed_iv_len)
}

fn seal(s: SupportedCipherSuite, payload: &[u8]) -> Vec<u8> {
    let (fixed, explicit) = split_iv(s);
    let mut enc = suite(s).aead_alg.encrypter(key(), fixed, explicit);
    let msg = OutboundPlainMessage {
        typ: ContentType::ApplicationData,
        version: ProtocolVersion::TLSv1_2,
        payload: OutboundChunks::Single(payload),
    };
    enc.encrypt(msg, SEQ).unwrap().encode()
}

fn open(s: SupportedCipherSuite, record: &mut [u8], seq: u64) -> Result<Vec<u8>, Error> {
    let (fixed, _) = split_iv(s);
    let mut dec = suite(s).aead_alg.decrypter(key(), fixed);
    let msg = InboundOpaqueMessage::new(
        ContentType::ApplicationData,
        ProtocolVersion::TLSv1_2,
        &mut record[5..],
    );
    dec.decrypt(msg, seq).map(|plain| plain.payload.to_vec())
}

const RECORD_SUITES: [SupportedCipherSuite; 4] = [
    TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384,
    TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384,
    TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256,
    TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256,
];

#[test]
fn aes256_gcm_known_answer() {
    assert_eq!(
        seal(TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384, MSG),
        unhex("17030300210405060708090a0cef67f0de38534562f89c991f634c82eca1188b840efba42d56")
    );
}

#[test]
fn chacha_known_answer() {
    assert_eq!(
        seal(TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256, MSG),
        unhex("1703030019aeb1c3f6bab2a98f65cfa68fdcce4cad7eaebf903d6ff93faf")
    );
}

#[test]
fn roundtrip() {
    for s in RECORD_SUITES {
        let mut record = seal(s, MSG);
        assert_eq!(open(s, &mut record, SEQ).unwrap(), MSG);
    }
}

#[test]
fn empty_payload_roundtrip() {
    for s in RECORD_SUITES {
        let mut record = seal(s, b"");
        assert_eq!(open(s, &mut record, SEQ).unwrap(), b"");
    }
}

#[test]
fn tampered_record_is_rejected() {
    for s in RECORD_SUITES {
        let mut record = seal(s, MSG);
        let last = record.len() - 1;
        record[last] ^= 1;
        assert!(matches!(
            open(s, &mut record, SEQ),
            Err(Error::DecryptError)
        ));
    }
}

#[test]
fn wrong_sequence_is_rejected() {
    for s in RECORD_SUITES {
        let mut record = seal(s, MSG);
        assert!(matches!(
            open(s, &mut record, SEQ + 1),
            Err(Error::DecryptError)
        ));
    }
}

#[test]
fn short_record_is_rejected() {
    for s in RECORD_SUITES {
        let mut record = vec![0x17, 0x03, 0x03, 0x00, 0x0f];
        record.extend([0u8; 15]);
        assert!(matches!(
            open(s, &mut record, SEQ),
            Err(Error::DecryptError)
        ));
    }
}

#[test]
fn oversized_plaintext_is_rejected() {
    for s in RECORD_SUITES {
        let mut record = seal(s, &vec![0x41; 16385]);
        assert!(matches!(
            open(s, &mut record, SEQ),
            Err(Error::PeerSentOversizedRecord)
        ));
    }
}

#[test]
fn encrypted_lengths() {
    let (fixed, explicit) = split_iv(TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384);
    let gcm = suite(TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384)
        .aead_alg
        .encrypter(key(), fixed, explicit);
    assert_eq!(gcm.encrypted_payload_len(100), 124);
    let (fixed, explicit) = split_iv(TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256);
    let chacha = suite(TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256)
        .aead_alg
        .encrypter(key(), fixed, explicit);
    assert_eq!(chacha.encrypted_payload_len(100), 116);
}

#[test]
fn key_block_shapes() {
    let cases = [
        (TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256, 16, 4, 8),
        (TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384, 32, 4, 8),
        (TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256, 32, 12, 0),
    ];
    for (s, key_len, fixed, explicit) in cases {
        let shape = suite(s).aead_alg.key_block_shape();
        assert_eq!(shape.enc_key_len, key_len);
        assert_eq!(shape.fixed_iv_len, fixed);
        assert_eq!(shape.explicit_nonce_len, explicit);
    }
}

#[test]
fn signature_schemes_follow_key_type() {
    for s in [
        TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256,
        TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384,
        TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256,
    ] {
        let inner = suite(s);
        assert!(inner.sign.contains(&SignatureScheme::ECDSA_NISTP256_SHA256));
        assert!(inner.sign.contains(&SignatureScheme::ED25519));
        assert!(!inner.sign.contains(&SignatureScheme::RSA_PSS_SHA256));
        assert_eq!(inner.kx, KeyExchangeAlgorithm::ECDHE);
    }
    for s in [
        TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256,
        TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384,
        TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256,
    ] {
        let inner = suite(s);
        assert!(inner.sign.contains(&SignatureScheme::RSA_PSS_SHA256));
        assert!(inner.sign.contains(&SignatureScheme::RSA_PKCS1_SHA256));
        assert!(!inner.sign.contains(&SignatureScheme::ECDSA_NISTP256_SHA256));
        assert_eq!(inner.kx, KeyExchangeAlgorithm::ECDHE);
    }
}

#[test]
fn extract_keys_reports_algorithm() {
    let (fixed, explicit) = split_iv(TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256);
    let aes128 = suite(TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256)
        .aead_alg
        .extract_keys(key(), fixed, explicit);
    assert!(matches!(
        aes128,
        Ok(ConnectionTrafficSecrets::Aes128Gcm { .. })
    ));
    let aes256 = suite(TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384)
        .aead_alg
        .extract_keys(key(), fixed, explicit);
    assert!(matches!(
        aes256,
        Ok(ConnectionTrafficSecrets::Aes256Gcm { .. })
    ));
    let (fixed, explicit) = split_iv(TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256);
    let chacha = suite(TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256)
        .aead_alg
        .extract_keys(key(), fixed, explicit);
    assert!(matches!(
        chacha,
        Ok(ConnectionTrafficSecrets::Chacha20Poly1305 { .. })
    ));
}
