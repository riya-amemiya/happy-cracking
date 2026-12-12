mod common;

use common::unhex;
use hc_tls_provider::aead::{Aead, AeadError, TAG_LEN};

const GCM_128_KEY: &str = "10171e252c333a41484f565d646b7279";
const GCM_256_KEY: &str = "20272e353c434a51585f666d747b828990979ea5acb3bac1c8cfd6dde4ebf2f9";
const GCM_NONCE: &str = "0104070a0d101316191c1f22";
const CHACHA_KEY: &str = "030c151e273039424b545d666f78818a939ca5aeb7c0c9d2dbe4edf6ff08111a";
const CHACHA_NONCE: &str = "070a0d101316191c1f222528";

const GCM_128_VECTORS: &[(&str, &str, &str)] = &[
    ("", "", "f2149683a93b956bded405ea2082d71e"),
    (
        "",
        "aacff4193e6388add2f71c41668bb0",
        "3af5c83b6805241fecf52c4bd94d96f569a042978e7b1684b643feb4202f9c",
    ),
    (
        "02070c11161b20252a2f34393e",
        "b5daff24496e93b8dd02274c7196bbe0",
        "25e0c3061f083f0ae3001746ce509ddc3f18a5a7e12f26c5328c0abb52498e86",
    ),
    (
        "02070c11161b20252a2f34393e43484d52575c61",
        "c0e50a2f54799ec3e80d32577ca1c6eb10",
        "50df360d021f3271d60f025dc367e0d74636de55a564ffaddbeb605ab445d27081",
    ),
    (
        "02070c1116",
        "51769bc0e50a2f54799ec3e80d32577ca1c6eb10355a7fa4c9ee13385d82a7ccf1163b6085aacff4193e6388add2f71c41668bb0d5fa1f44698eb3d8fd22476c91b6db00254a6f94b9de03284d7297bce1062b50759abfe4092e53789dc2e70c31567ba0",
        "c14ca7e2b36c83e6479cf3e2b2f47140f712bfabd85385beb3acd86b32676caecdaaf347b7a30fa4819f60c0ed2b01c580e089d83c3d1213b8302fcabdbd81c0bee772c38d8bbc266945a22b8d08ef8392d7637860c3b6f1b0feb7c0affabb781773de761bf4f655f930993e5eb308bd6c2a7495",
    ),
];

const GCM_256_VECTORS: &[(&str, &str, &str)] = &[
    ("", "", "ca4681a8c58cc33070e7484b2b252420"),
    (
        "",
        "aacff4193e6388add2f71c41668bb0",
        "83caf7e85e264909cc066f1a014c5b807925aa2c2d142cc64efc5f7d6f0546",
    ),
    (
        "02070c11161b20252a2f34393e",
        "b5daff24496e93b8dd02274c7196bbe0",
        "9cdffcd5292b521cc3f354171651500784d9b5e358bcc0acddc17d27e6c6d897",
    ),
    (
        "02070c11161b20252a2f34393e43484d52575c61",
        "c0e50a2f54799ec3e80d32577ca1c6eb10",
        "e9e009de343c5f67f6fc410c1b662d0cb784d999efd8f32200401ac8727cd3c5bf",
    ),
    (
        "02070c1116",
        "51769bc0e50a2f54799ec3e80d32577ca1c6eb10355a7fa4c9ee13385d82a7ccf1163b6085aacff4193e6388add2f71c41668bb0d5fa1f44698eb3d8fd22476c91b6db00254a6f94b9de03284d7297bce1062b50759abfe4092e53789dc2e70c31567ba0",
        "78739831854feef0676fb0b36af5bc9b062e6d46c4f483710b59c95e98ccc5a77a564f8a29d8f2e015b0bcfd9c3b73a292d77e8aa5def2ce79e5947985e524d737a187645ab13730b3deb3633e29cae1bcb06d6b458f6dc7e02288d3915bbe6d4c19e4910e00893e149499e0629cc7dcffed2bd7",
    ),
];

const CHACHA_VECTORS: &[(&str, &str, &str)] = &[
    ("", "", "c20e9749b95cbf9200f3bcd4c8f666b1"),
    (
        "",
        "aacff4193e6388add2f71c41668bb0",
        "2753930a82c08f89f2bd9e1e24e6dd53362bdc815e976d887ff67d66133cd7",
    ),
    (
        "02070c11161b20252a2f3439",
        "c5ea0f34597ea3c8ed12375c81a6cbf0153a5f84a9cef3183d6287acd1f61b40658aafd4f91e43688db2d7fc21466b90b5daff24496e93b8dd02274c7196bbe0",
        "48766827e5dda4eccd58b503c3cba64c98643fc4191364f7a62b0cf6c510def10cd956afda60cdba1894690877456f1faa28966253e1ec5f9a08cc979466f1241f5d7443d8adb3cc2f0dd6598f6567ae",
    ),
    (
        "02070c11161b20252a2f34393e43484d52575c61",
        "d0f51a3f6489aed3f81d42678cb1d6fb20456a8fb4d9fe23486d92b7dc01264b7095badf04294e7398bde2072c51769bc0e50a2f54799ec3e80d32577ca1c6eb10",
        "5d697d2cd82aa9f7d857c038cedcbb47ad1b0acf040469ccd32419edc8e7e3fa19c643a42757c0a10d9b5cf37a527214df1763694ef6e124af07d98c99518c2f33539099fd2b9c7fdd3e1492651a14fbee",
    ),
    (
        "02070c11161b20252a2f3439",
        "eb10355a7fa4c9ee13385d82a7ccf1163b6085aacff4193e6388add2f71c41668bb0d5fa1f44698eb3d8fd22476c91b6db00254a6f94b9de03284d7297bce1062b50759abfe4092e53789dc2e70c31567ba0c5ea0f34597ea3c8ed12375c81a6cbf0153a5f84a9cef3183d6287acd1f61b40",
        "668c5249c307ceca3372dfdde5a19caab63ee5ea7f298ed1f8c12688e3fa84d7e2e32c813c3ae75c26fe43d6116f9539c4f24c0c751bc6394422a6a9724cabc2081260be0c188156dd3158cb52fcfd74b48bf85affd2ee2306d52d477a4aa887ae885d899e0d96497f32f423b3408ba5204d43a93a2d32cd1981fb709dbef1fef3ee",
    ),
];

fn nonce(s: &str) -> [u8; 12] {
    unhex(s).try_into().expect("12 byte nonce")
}

fn check_vectors(aead: &Aead, nonce_hex: &str, vectors: &[(&str, &str, &str)]) {
    let nonce = nonce(nonce_hex);
    for (aad_hex, plain, sealed) in vectors {
        let header = unhex(aad_hex);
        let mut buf = unhex(plain);
        let tag = aead.seal(&nonce, &header, &mut buf);
        buf.extend_from_slice(&tag);
        assert_eq!(buf, unhex(sealed));
        let opened = aead
            .open_appended(&nonce, &header, &mut buf)
            .expect("valid tag");
        assert_eq!(opened.to_vec(), unhex(plain));
    }
}

#[test]
fn aes_128_gcm_matches_reference() {
    check_vectors(
        &Aead::aes_gcm(&unhex(GCM_128_KEY)).expect("16 byte key"),
        GCM_NONCE,
        GCM_128_VECTORS,
    );
}

#[test]
fn aes_256_gcm_matches_reference() {
    check_vectors(
        &Aead::aes_gcm(&unhex(GCM_256_KEY)).expect("32 byte key"),
        GCM_NONCE,
        GCM_256_VECTORS,
    );
}

#[test]
fn chacha20_poly1305_matches_reference() {
    check_vectors(
        &Aead::chacha20_poly1305(&unhex(CHACHA_KEY)).expect("32 byte key"),
        CHACHA_NONCE,
        CHACHA_VECTORS,
    );
}

#[test]
fn aes_gcm_rejects_bad_key_length() {
    assert!(Aead::aes_gcm(&unhex("000000000000000000000000000000000000000000000000")).is_none());
    assert!(Aead::aes_gcm(&[]).is_none());
}

#[test]
fn chacha20_poly1305_rejects_bad_key_length() {
    assert!(Aead::chacha20_poly1305(&[0u8; 16]).is_none());
}

fn all_aeads() -> Vec<Aead> {
    vec![
        Aead::aes_gcm(&unhex(GCM_128_KEY)).expect("16 byte key"),
        Aead::aes_gcm(&unhex(GCM_256_KEY)).expect("32 byte key"),
        Aead::chacha20_poly1305(&unhex(CHACHA_KEY)).expect("32 byte key"),
    ]
}

#[test]
fn tampered_ciphertext_is_rejected_and_left_encrypted() {
    let nonce = nonce(GCM_NONCE);
    for aead in all_aeads() {
        let mut buf = b"flag{tamper}".to_vec();
        let tag = aead.seal(&nonce, b"aad", &mut buf);
        buf.extend_from_slice(&tag);
        buf[0] ^= 1;
        let before = buf.clone();
        assert_eq!(aead.open_appended(&nonce, b"aad", &mut buf), Err(AeadError));
        assert_eq!(buf, before);
    }
}

#[test]
fn tampered_tag_or_aad_is_rejected() {
    let nonce = nonce(GCM_NONCE);
    for aead in all_aeads() {
        let mut buf = b"flag{tag}".to_vec();
        let tag = aead.seal(&nonce, b"aad", &mut buf);
        buf.extend_from_slice(&tag);
        let mut bad_tag = buf.clone();
        let last = bad_tag.len() - 1;
        bad_tag[last] ^= 0x80;
        assert!(aead.open_appended(&nonce, b"aad", &mut bad_tag).is_err());
        assert!(aead.open_appended(&nonce, b"other", &mut buf).is_err());
    }
}

#[test]
fn wrong_nonce_is_rejected() {
    let other = nonce("000000000000000000000000");
    let nonce = nonce(GCM_NONCE);
    for aead in all_aeads() {
        let mut buf = b"flag{nonce}".to_vec();
        let tag = aead.seal(&nonce, b"", &mut buf);
        buf.extend_from_slice(&tag);
        assert!(aead.open_appended(&other, b"", &mut buf).is_err());
    }
}

#[test]
fn input_shorter_than_tag_is_rejected() {
    let nonce = nonce(GCM_NONCE);
    for aead in all_aeads() {
        let mut buf = vec![0u8; TAG_LEN - 1];
        assert_eq!(aead.open_appended(&nonce, b"", &mut buf), Err(AeadError));
    }
}

#[test]
fn open_with_detached_tag_roundtrips() {
    let nonce = nonce(GCM_NONCE);
    for aead in all_aeads() {
        let mut buf = b"flag{detached}".to_vec();
        let tag = aead.seal(&nonce, b"hdr", &mut buf);
        aead.open(&nonce, b"hdr", &mut buf, &tag)
            .expect("valid tag");
        assert_eq!(buf, b"flag{detached}");
        assert!(aead.open(&nonce, b"hdr", &mut buf, &tag[..8]).is_err());
    }
}
