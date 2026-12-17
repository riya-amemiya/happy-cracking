mod common;

use common::unhex;
use hc_aes::TableAes;
use hc_tls_provider::gcm::AesGcm;

const NONCE_HEX: &str = "0104070a0d101316191c1f22";
const KEY_128: &str = "09090909090909090909090909090909";
const KEY_256: &str = "0909090909090909090909090909090909090909090909090909090909090909";
const AAD: &str = "02070c11161b20252a2f34393e";
const PLAINTEXT: &str = "b5daff24496e93b8dd02274c7196bbe0";

fn nonce() -> [u8; 12] {
    unhex(NONCE_HEX).try_into().unwrap()
}

fn multiply(x: u128, h: u128) -> u128 {
    let mut product = 0;
    let mut v = h;
    for bit in (0..128).rev() {
        if x >> bit & 1 == 1 {
            product ^= v;
        }
        v = if v & 1 == 1 {
            v >> 1 ^ 0xe1_u128 << 120
        } else {
            v >> 1
        };
    }
    product
}

fn reference_seal(key: &[u8], nonce: &[u8; 12], aad: &[u8], data: &mut [u8]) -> [u8; 16] {
    let table = TableAes::new(key).unwrap();
    let counter_block = |counter: u32| {
        let mut block = [0; 16];
        block[..12].copy_from_slice(nonce);
        block[12..].copy_from_slice(&counter.to_be_bytes());
        table.encrypt_block(&mut block);
        block
    };
    for (counter, chunk) in (2..).zip(data.chunks_mut(16)) {
        for (byte, key) in chunk.iter_mut().zip(counter_block(counter)) {
            *byte ^= key;
        }
    }
    let mut h = [0; 16];
    table.encrypt_block(&mut h);
    let h = u128::from_be_bytes(h);
    let mut y = 0;
    for part in [aad, &*data] {
        for chunk in part.chunks(16) {
            let mut block = [0; 16];
            block[..chunk.len()].copy_from_slice(chunk);
            y = multiply(y ^ u128::from_be_bytes(block), h);
        }
    }
    let lengths = ((aad.len() as u128 * 8) << 64) | (data.len() as u128 * 8);
    (multiply(y ^ lengths, h) ^ u128::from_be_bytes(counter_block(1))).to_be_bytes()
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
fn seal_and_open_match_a_bitwise_reference_at_every_length() {
    for key in [KEY_128, KEY_256] {
        let key = unhex(key);
        let gcm = AesGcm::new(&key).unwrap();
        for (aad_len, len) in [
            (0, 0),
            (0, 1),
            (13, 16),
            (16, 96),
            (17, 96),
            (0, 97),
            (20, 255),
            (0, 256),
            (5, 2015),
            (0, 2016),
            (0, 2017),
            (64, 4096),
            (3, 40_000),
            (0, 33),
            (13, 300),
            (0, 70_001),
            (16, 17),
        ] {
            let aad: Vec<u8> = (0..aad_len).map(|index| index as u8).collect();
            let plaintext: Vec<u8> = (0..len).map(|index| (index * 31 + 7) as u8).collect();
            let mut expected = plaintext.clone();
            let expected_tag = reference_seal(&key, &nonce(), &aad, &mut expected);
            let mut data = plaintext.clone();
            let tag = gcm.seal(&nonce(), &aad, &mut data);
            assert!(
                data == expected,
                "{aad_len} bytes of aad, {len} bytes of text"
            );
            assert_eq!(
                tag, expected_tag,
                "{aad_len} bytes of aad, {len} bytes of text"
            );
            gcm.open(&nonce(), &aad, &mut data, &tag).unwrap();
            assert!(
                data == plaintext,
                "{aad_len} bytes of aad, {len} bytes of text"
            );
        }
    }
}

#[test]
fn open_rejects_bad_tag_on_long_text_and_keeps_ciphertext() {
    let gcm = AesGcm::new(&unhex(KEY_128)).unwrap();
    let mut data: Vec<u8> = (0..5000).map(|index| (index * 7) as u8).collect();
    let mut tag = gcm.seal(&nonce(), b"flag{aad}", &mut data);
    tag[0] ^= 0x80;
    let ciphertext = data.clone();
    assert!(gcm.open(&nonce(), b"flag{aad}", &mut data, &tag).is_err());
    assert!(data == ciphertext);
}

#[test]
fn open_rejects_wrong_aad() {
    let gcm = AesGcm::new(&unhex(KEY_128)).unwrap();
    let mut data = b"flag{gcm}".to_vec();
    let tag = gcm.seal(&nonce(), b"a", &mut data);
    assert!(gcm.open(&nonce(), b"b", &mut data, &tag).is_err());
}
