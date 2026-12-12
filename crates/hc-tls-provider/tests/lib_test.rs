use hc_tls_provider::{ALL_CIPHER_SUITES, ALL_KX_GROUPS, provider};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, NamedGroup};

#[test]
fn provider_lists_every_suite_and_group() {
    let p = provider();
    assert_eq!(p.cipher_suites.len(), 9);
    assert_eq!(p.cipher_suites, ALL_CIPHER_SUITES.to_vec());
    let names: Vec<NamedGroup> = p.kx_groups.iter().map(|g| g.name()).collect();
    assert_eq!(
        names,
        [
            NamedGroup::X25519,
            NamedGroup::secp256r1,
            NamedGroup::secp384r1
        ]
    );
    assert_eq!(ALL_KX_GROUPS.len(), 3);
}

#[test]
fn provider_does_not_claim_fips() {
    assert!(!provider().fips());
}

#[test]
fn secure_random_fills_buffer() {
    let p = provider();
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    p.secure_random.fill(&mut a).unwrap();
    p.secure_random.fill(&mut b).unwrap();
    assert_ne!(a, b);
}

#[test]
fn private_keys_are_refused() {
    let p = provider();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(vec![0x30, 0x00]));
    assert!(p.key_provider.load_private_key(key).is_err());
}

#[test]
fn builds_client_config() {
    let config = ClientConfig::builder_with_provider(provider().into())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth();
    assert_eq!(config.crypto_provider().cipher_suites.len(), 9);
}
