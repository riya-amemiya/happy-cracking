mod common;

use common::unhex;
use hc_tls_provider::gcm::AesGcm;

const NONCE: [u8; 12] = [1, 4, 7, 10, 13, 16, 19, 22, 25, 28, 31, 34];
const AAD: &str = "02070c11161b20252a2f34393e";
const PLAINTEXT: &str = "b5daff24496e93b8dd02274c7196bbe0";

#[test]
fn rejects_bad_key_length() {
    assert!(AesGcm::new(&[0u8; 24]).is_none());
    assert!(AesGcm::new(&[]).is_none());
}

#[test]
fn aes128_known_answer() {
    let gcm = AesGcm::new(&unhex("10171e252c333a41484f565d646b7279")).unwrap();
    let mut data = unhex(PLAINTEXT);
    let tag = gcm.seal(&NONCE, &unhex(AAD), &mut data);
    assert_eq!(
        [data, tag.to_vec()].concat(),
        unhex("25e0c3061f083f0ae3001746ce509ddc3f18a5a7e12f26c5328c0abb52498e86")
    );
}

#[test]
fn aes256_known_answer() {
    let gcm = AesGcm::new(&unhex(
        "20272e353c434a51585f666d747b828990979ea5acb3bac1c8cfd6dde4ebf2f9",
    ))
    .unwrap();
    let mut data = unhex(PLAINTEXT);
    let tag = gcm.seal(&NONCE, &unhex(AAD), &mut data);
    assert_eq!(
        [data, tag.to_vec()].concat(),
        unhex("9cdffcd5292b521cc3f354171651500784d9b5e358bcc0acddc17d27e6c6d897")
    );
}

#[test]
fn open_roundtrip() {
    let gcm = AesGcm::new(&[9u8; 16]).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let tag = gcm.seal(&NONCE, b"aad", &mut data);
    gcm.open(&NONCE, b"aad", &mut data, &tag).unwrap();
    assert_eq!(data, b"flag{gcm}");
}

#[test]
fn open_rejects_bad_tag_and_keeps_ciphertext() {
    let gcm = AesGcm::new(&[9u8; 32]).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let mut tag = gcm.seal(&NONCE, b"", &mut data);
    tag[15] ^= 1;
    let ciphertext = data.clone();
    assert!(gcm.open(&NONCE, b"", &mut data, &tag).is_err());
    assert_eq!(data, ciphertext);
}

#[test]
fn open_rejects_wrong_aad() {
    let gcm = AesGcm::new(&[9u8; 16]).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let tag = gcm.seal(&NONCE, b"a", &mut data);
    assert!(gcm.open(&NONCE, b"b", &mut data, &tag).is_err());
}
