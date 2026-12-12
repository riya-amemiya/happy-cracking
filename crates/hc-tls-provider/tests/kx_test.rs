use hc_tls_provider::kx::{SECP256R1, SECP384R1, X25519};
use rustls::NamedGroup;
use rustls::crypto::SupportedKxGroup;

fn agree(group: &dyn SupportedKxGroup) {
    let alice = group.start().unwrap();
    let bob = group.start().unwrap();
    let alice_pub = alice.pub_key().to_vec();
    let bob_pub = bob.pub_key().to_vec();
    assert_ne!(alice_pub, bob_pub);
    let a = alice.complete(&bob_pub).unwrap();
    let b = bob.complete(&alice_pub).unwrap();
    assert_eq!(a.secret_bytes(), b.secret_bytes());
}

#[test]
fn names() {
    assert_eq!(X25519.name(), NamedGroup::X25519);
    assert_eq!(SECP256R1.name(), NamedGroup::secp256r1);
    assert_eq!(SECP384R1.name(), NamedGroup::secp384r1);
    assert_eq!(format!("{X25519:?}"), "X25519");
    assert_eq!(format!("{SECP256R1:?}"), "secp256r1");
}

#[test]
fn active_exchange_reports_group() {
    assert_eq!(X25519.start().unwrap().group(), NamedGroup::X25519);
    assert_eq!(SECP256R1.start().unwrap().group(), NamedGroup::secp256r1);
    assert_eq!(SECP384R1.start().unwrap().group(), NamedGroup::secp384r1);
}

#[test]
fn x25519_agreement() {
    agree(X25519);
    assert_eq!(X25519.start().unwrap().pub_key().len(), 32);
}

#[test]
fn p256_agreement() {
    agree(SECP256R1);
    let exchange = SECP256R1.start().unwrap();
    assert_eq!(exchange.pub_key().len(), 65);
    assert_eq!(exchange.pub_key()[0], 0x04);
}

#[test]
fn p384_agreement() {
    agree(SECP384R1);
    assert_eq!(SECP384R1.start().unwrap().pub_key().len(), 97);
}

#[test]
fn x25519_rejects_wrong_length() {
    assert!(X25519.start().unwrap().complete(&[9u8; 31]).is_err());
}

#[test]
fn x25519_rejects_low_order_point() {
    assert!(X25519.start().unwrap().complete(&[0u8; 32]).is_err());
}

#[test]
fn nist_rejects_off_curve_point() {
    let mut share = SECP256R1.start().unwrap().pub_key().to_vec();
    share[64] ^= 1;
    assert!(SECP256R1.start().unwrap().complete(&share).is_err());
}

#[test]
fn nist_rejects_wrong_encoding() {
    assert!(SECP256R1.start().unwrap().complete(&[0x04; 64]).is_err());
    let mut share = SECP384R1.start().unwrap().pub_key().to_vec();
    share[0] = 0x02;
    assert!(SECP384R1.start().unwrap().complete(&share).is_err());
}

#[test]
fn nist_rejects_share_from_other_curve() {
    let share = SECP384R1.start().unwrap().pub_key().to_vec();
    assert!(SECP256R1.start().unwrap().complete(&share).is_err());
}
