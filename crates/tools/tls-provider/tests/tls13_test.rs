mod common;

use common::unhex;
use hc_tls_provider::tls13::{
    TLS13_AES_128_GCM_SHA256, TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256,
};
use rustls::crypto::cipher::{
    AeadKey, InboundOpaqueMessage, Iv, OutboundChunks, OutboundPlainMessage,
};
use rustls::{
    CipherSuite, ConnectionTrafficSecrets, ContentType, Error, ProtocolVersion,
    SupportedCipherSuite, Tls13CipherSuite,
};

const IV: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const SEQ: u64 = 7;
const MSG: &[u8] = b"flag{tls}";

fn suite(s: SupportedCipherSuite) -> &'static Tls13CipherSuite {
    match s {
        SupportedCipherSuite::Tls13(inner) => inner,
        SupportedCipherSuite::Tls12(_) => unreachable!(),
    }
}

fn key() -> AeadKey {
    AeadKey::from(std::array::from_fn::<u8, 32, _>(|i| i as u8))
}

fn seal(s: SupportedCipherSuite) -> Vec<u8> {
    let mut enc = suite(s).aead_alg.encrypter(key(), Iv::new(IV));
    let msg = OutboundPlainMessage {
        typ: ContentType::ApplicationData,
        version: ProtocolVersion::TLSv1_3,
        payload: OutboundChunks::Single(MSG),
    };
    enc.encrypt(msg, SEQ).unwrap().encode()
}

fn open(s: SupportedCipherSuite, record: &mut [u8]) -> Result<(ContentType, Vec<u8>), Error> {
    let mut dec = suite(s).aead_alg.decrypter(key(), Iv::new(IV));
    let msg = InboundOpaqueMessage::new(
        ContentType::ApplicationData,
        ProtocolVersion::TLSv1_2,
        &mut record[5..],
    );
    dec.decrypt(msg, SEQ)
        .map(|plain| (plain.typ, plain.payload.to_vec()))
}

#[test]
fn aes256_known_answer() {
    assert_eq!(
        seal(TLS13_AES_256_GCM_SHA384),
        unhex("170303001aef67f0de38534562f8a34701540b021278ed2b021234719878fa")
    );
}

#[test]
fn chacha_known_answer() {
    assert_eq!(
        seal(TLS13_CHACHA20_POLY1305_SHA256),
        unhex("170303001aaeb1c3f6bab2a98f65f503a26f76b8a4b69a17c744d26f021875")
    );
}

#[test]
fn roundtrip() {
    for s in [TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256] {
        let mut record = seal(s);
        let (typ, payload) = open(s, &mut record).unwrap();
        assert_eq!(typ, ContentType::ApplicationData);
        assert_eq!(payload, MSG);
    }
}

#[test]
fn tampered_record_is_rejected() {
    for s in [TLS13_AES_256_GCM_SHA384, TLS13_CHACHA20_POLY1305_SHA256] {
        let mut record = seal(s);
        record[6] ^= 1;
        assert!(matches!(open(s, &mut record), Err(Error::DecryptError)));
    }
}

#[test]
fn wrong_sequence_is_rejected() {
    let mut record = seal(TLS13_CHACHA20_POLY1305_SHA256);
    let mut dec = suite(TLS13_CHACHA20_POLY1305_SHA256)
        .aead_alg
        .decrypter(key(), Iv::new(IV));
    let msg = InboundOpaqueMessage::new(
        ContentType::ApplicationData,
        ProtocolVersion::TLSv1_2,
        &mut record[5..],
    );
    assert!(matches!(
        dec.decrypt(msg, SEQ + 1),
        Err(Error::DecryptError)
    ));
}

#[test]
fn short_record_is_rejected() {
    let mut record = vec![0x17, 0x03, 0x03, 0x00, 0x05, 1, 2, 3, 4, 5];
    assert!(matches!(
        open(TLS13_AES_256_GCM_SHA384, &mut record),
        Err(Error::DecryptError)
    ));
}

#[test]
fn encrypted_length() {
    let enc = suite(TLS13_CHACHA20_POLY1305_SHA256)
        .aead_alg
        .encrypter(key(), Iv::new(IV));
    assert_eq!(enc.encrypted_payload_len(100), 117);
}

#[test]
fn suite_parameters() {
    let cases = [
        (
            TLS13_AES_128_GCM_SHA256,
            CipherSuite::TLS13_AES_128_GCM_SHA256,
            16,
            32,
        ),
        (
            TLS13_AES_256_GCM_SHA384,
            CipherSuite::TLS13_AES_256_GCM_SHA384,
            32,
            48,
        ),
        (
            TLS13_CHACHA20_POLY1305_SHA256,
            CipherSuite::TLS13_CHACHA20_POLY1305_SHA256,
            32,
            32,
        ),
    ];
    for (s, id, key_len, hash_len) in cases {
        let inner = suite(s);
        assert_eq!(s.suite(), id);
        assert_eq!(inner.aead_alg.key_len(), key_len);
        assert_eq!(inner.common.hash_provider.output_len(), hash_len);
        assert!(inner.quic.is_none());
    }
}

#[test]
fn extract_keys_reports_algorithm() {
    let aes128 = suite(TLS13_AES_128_GCM_SHA256)
        .aead_alg
        .extract_keys(key(), Iv::new(IV));
    assert!(matches!(
        aes128,
        Ok(ConnectionTrafficSecrets::Aes128Gcm { .. })
    ));
    let aes256 = suite(TLS13_AES_256_GCM_SHA384)
        .aead_alg
        .extract_keys(key(), Iv::new(IV));
    assert!(matches!(
        aes256,
        Ok(ConnectionTrafficSecrets::Aes256Gcm { .. })
    ));
    let chacha = suite(TLS13_CHACHA20_POLY1305_SHA256)
        .aead_alg
        .extract_keys(key(), Iv::new(IV));
    assert!(matches!(
        chacha,
        Ok(ConnectionTrafficSecrets::Chacha20Poly1305 { .. })
    ));
}
