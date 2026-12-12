mod common;

use common::unhex;
use hc_tls_provider::gcm::AesGcm;

const NONCE_HEX: &str = "0104070a0d101316191c1f22";
const KEY_128: &str = "09090909090909090909090909090909";
const KEY_256: &str = "0909090909090909090909090909090909090909090909090909090909090909";
const AAD: &str = "02070c11161b20252a2f34393e";
const PLAINTEXT: &str = "b5daff24496e93b8dd02274c7196bbe0";

fn nonce() -> [u8; 12] {
    unhex(NONCE_HEX).try_into().unwrap()
}

#[test]
fn rejects_bad_key_length() {
    assert!(AesGcm::new(&unhex("000000000000000000000000000000000000000000000000")).is_none());
    assert!(AesGcm::new(&[]).is_none());
}

#[test]
fn aes128_known_answer() {
    let gcm = AesGcm::new(&unhex("10171e252c333a41484f565d646b7279")).unwrap();
    let mut data = unhex(PLAINTEXT);
    let tag = gcm.seal(&nonce(), &unhex(AAD), &mut data);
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
    let tag = gcm.seal(&nonce(), &unhex(AAD), &mut data);
    assert_eq!(
        [data, tag.to_vec()].concat(),
        unhex("9cdffcd5292b521cc3f354171651500784d9b5e358bcc0acddc17d27e6c6d897")
    );
}

#[test]
fn open_roundtrip() {
    let gcm = AesGcm::new(&unhex(KEY_128)).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let tag = gcm.seal(&nonce(), b"aad", &mut data);
    gcm.open(&nonce(), b"aad", &mut data, &tag).unwrap();
    assert_eq!(data, b"flag{gcm}");
}

#[test]
fn open_rejects_bad_tag_and_keeps_ciphertext() {
    let gcm = AesGcm::new(&unhex(KEY_256)).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let mut tag = gcm.seal(&nonce(), b"", &mut data);
    tag[15] ^= 1;
    let ciphertext = data.clone();
    assert!(gcm.open(&nonce(), b"", &mut data, &tag).is_err());
    assert_eq!(data, ciphertext);
}

#[test]
fn open_rejects_wrong_aad() {
    let gcm = AesGcm::new(&unhex(KEY_128)).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let tag = gcm.seal(&nonce(), b"a", &mut data);
    assert!(gcm.open(&nonce(), b"b", &mut data, &tag).is_err());
}
