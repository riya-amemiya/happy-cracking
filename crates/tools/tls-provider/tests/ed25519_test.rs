mod common;

use common::unhex;
use hc_tls_provider::ed25519::verify;

const KEY: &str = "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c";
const SIG: &str = "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00";
const ORDER_LE: &str = "edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010";

#[test]
fn rfc8032_test1() {
    assert!(verify(
        &unhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"),
        b"",
        &unhex(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
        )
    ));
}

#[test]
fn rfc8032_test2() {
    assert!(verify(&unhex(KEY), b"r", &unhex(SIG)));
}

#[test]
fn ctf_message() {
    assert!(verify(
        &unhex("142af897b774ebf4c9f95943bb336dbde6431e1d0775b3b3761b364bdb221b2e"),
        b"flag{ed25519}",
        &unhex(
            "9bcd6296182b2308f4e1d452aae3c03004267eed1c10dfd0c85298cc211885daed52dcb04f2b73c7dc9cd3a1054fa82299dd9896c9c5cdb2b80243c13503970f"
        )
    ));
}

#[test]
fn wrong_message_fails() {
    assert!(!verify(&unhex(KEY), b"s", &unhex(SIG)));
}

#[test]
fn wrong_lengths_fail() {
    assert!(!verify(&unhex(KEY)[..31], b"r", &unhex(SIG)));
    assert!(!verify(&unhex(KEY), b"r", &unhex(SIG)[..63]));
}

#[test]
fn non_canonical_s_fails() {
    let mut sig = unhex(SIG);
    sig[32..].copy_from_slice(&unhex(ORDER_LE));
    assert!(!verify(&unhex(KEY), b"r", &sig));
    sig[63] = 0xff;
    assert!(!verify(&unhex(KEY), b"r", &sig));
}

#[test]
fn s_plus_order_fails() {
    let mut sig = unhex(SIG);
    let order = unhex(ORDER_LE);
    let carry = sig[32..]
        .iter_mut()
        .zip(order)
        .fold(0u16, |carry, (byte, o)| {
            let sum = u16::from(*byte) + u16::from(o) + carry;
            *byte = sum as u8;
            sum >> 8
        });
    assert_eq!(carry, 0);
    assert!(!verify(&unhex(KEY), b"r", &sig));
}

#[test]
fn undecodable_public_key_fails() {
    let mut key = [0xffu8; 32];
    key[31] = 0x7f;
    assert!(!verify(&key, b"r", &unhex(SIG)));
}

#[test]
fn modified_r_fails() {
    let mut sig = unhex(SIG);
    sig[0] ^= 1;
    assert!(!verify(&unhex(KEY), b"r", &sig));
}
