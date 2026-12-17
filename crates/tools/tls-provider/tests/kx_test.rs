use hc_tls_provider::kx::Group;

fn agree(group: Group) {
    let alice = group.start().unwrap();
    let bob = group.start().unwrap();
    assert_ne!(alice.public(), bob.public());
    let a = alice.complete(bob.public()).unwrap();
    let b = bob.complete(alice.public()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn groups_carry_their_tls_ids() {
    assert_eq!(Group::X25519.id(), 0x001d);
    assert_eq!(Group::Secp256r1.id(), 0x0017);
    assert_eq!(Group::Secp384r1.id(), 0x0018);
}

#[test]
fn from_id_finds_each_group_and_rejects_unknown_ids() {
    for group in Group::ALL {
        assert_eq!(Group::from_id(group.id()), Some(group));
    }
    assert_eq!(Group::from_id(0x001e), None);
}

#[test]
fn key_share_reports_its_group() {
    for group in Group::ALL {
        assert_eq!(group.start().unwrap().group(), group);
    }
}

#[test]
fn x25519_shares_agree_on_a_32_byte_secret() {
    agree(Group::X25519);
    let share = Group::X25519.start().unwrap();
    assert_eq!(share.public().len(), 32);
    assert_eq!(
        share
            .complete(Group::X25519.start().unwrap().public())
            .unwrap()
            .len(),
        32
    );
}

#[test]
fn p256_shares_agree_with_uncompressed_points() {
    agree(Group::Secp256r1);
    let share = Group::Secp256r1.start().unwrap();
    assert_eq!(share.public().len(), 65);
    assert_eq!(share.public()[0], 0x04);
}

#[test]
fn p384_shares_agree_with_uncompressed_points() {
    agree(Group::Secp384r1);
    assert_eq!(Group::Secp384r1.start().unwrap().public().len(), 97);
}

#[test]
fn x25519_rejects_a_share_of_the_wrong_length() {
    assert!(
        Group::X25519
            .start()
            .unwrap()
            .complete(&[9u8; 31])
            .is_none()
    );
}

#[test]
fn x25519_rejects_a_low_order_point() {
    assert!(
        Group::X25519
            .start()
            .unwrap()
            .complete(&[0u8; 32])
            .is_none()
    );
}

#[test]
fn nist_rejects_an_off_curve_point() {
    let mut share = Group::Secp256r1.start().unwrap().public().to_vec();
    share[64] ^= 1;
    assert!(Group::Secp256r1.start().unwrap().complete(&share).is_none());
}

#[test]
fn nist_rejects_a_compressed_or_short_encoding() {
    assert!(
        Group::Secp256r1
            .start()
            .unwrap()
            .complete(&[0x04; 64])
            .is_none()
    );
    let mut share = Group::Secp384r1.start().unwrap().public().to_vec();
    share[0] = 0x02;
    assert!(Group::Secp384r1.start().unwrap().complete(&share).is_none());
}

#[test]
fn nist_rejects_a_share_from_the_other_curve() {
    let share = Group::Secp384r1.start().unwrap().public().to_vec();
    assert!(Group::Secp256r1.start().unwrap().complete(&share).is_none());
}
