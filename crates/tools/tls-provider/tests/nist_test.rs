mod common;

use common::unhex;
use hc_tls_provider::nist::{self, Curve};

const P256_VECTORS: &[(&str, &str, &str, &str)] = &[
    (
        "2ad43fd73e493b9638170ae5003a0ab3105ebda7f4f60075884319179835959a",
        "044e01b1f78b894b04364c1f506c2d9bf68838fabf06ddc1f5c9024375b5a1c4832b6793905383dbf5575e905ccec483d7d2f68967a3213446584f9fb30c50d2bd",
        "046963ce2b9b9726b9566cf6fbb8dbeace4193f6119df1a46373d7caf71d177ef01ea691323841a0f04e1fe65a738862e9309de3e41b6385c0850da85225943dc0",
        "f3f2f33139938768b67b8096ef5e4fe9353a8ac55508fa28bcdf0944d2104ef8",
    ),
    (
        "4637876dd8d147e181b395198a8305fcac283ab90147caaf144a722b77743a4f",
        "048e411ec844e21e47f9a38d7d8fa12e93a903a2c7007b9e421baabffbb28118b82732727b3413458703050579565dd95b25a345646c9aacdf0be7e15e373184df",
        "046089e8930a0456a0192254a5560efb34ca2a613d73945eba4700c5127b79b06e73f7a69738cd393c87ac94a893fdf5db70f03c1dbc6fbd06b72695f03d13c5df",
        "6cbab9fb18886fb2d203ff11857ea464a31d02f1dd092ae49be21913c5b7d4eb",
    ),
    (
        "411d8c135aa6af21bd740d4b4a15b60d624f30504c78124e0cad6358fbf2e32f",
        "041ac6180230aee61ff79ca9c521a103ea641976e6dac99699f52b5c2767b40af25502222f5795d4064f9965f512ed67d8120d40b6e0a3431f9dab5a1a5474af57",
        "0490b402235bf8000601fa454d20eef692e31019f4db0da7f6a496fa3947076c609940aff9c793dd20eebfede0e68a13d9a1881191e07283d7066d81c9b65f6a63",
        "b658a9ef020559050f992b04250467e2eaeb182379a776044f226509885ce0a4",
    ),
];

const P384_VECTORS: &[(&str, &str, &str, &str)] = &[
    (
        "218f57edeba56ad42d94615d86c5efed887eeb007eda5fd6863159ce388d21938577c139d06bc05b66164fc41469247b",
        "043580d6193c266b4625ec95bf215cb35d5484306b03280f33d3c48532cec9ecf80546cecb90e4aa22ba70b0bb8b678cf0035444e1a75bd465875a91d0611d34f0bddfc552f273316054dcecd11ab49f4e62885fd0668b7b4b1ed51f0576a1ac82",
        "047fafa07b3e1aacef194e78f1244282031f8d5133e358e389879831e06d085a97a9f1f210161e8928ff58b029baa6e0d89d8a28c6c6053240a3cf3625ec2cabad856e7d9798791f4e3f192c01606f08fd8cdc91ebff5a3ad1224bc23b35827c85",
        "35f52153eb7badecb239624513951e7c8e173e36ccd14f6118bd5a37d6ea6c61fb706e970eb0b302f548a4d763d1cdc8",
    ),
    (
        "3fa0e365e59e0efd2ea05a5d7681c46c82cf118b0ebed10bf217d7f084b809d550850ca51af55ad4bd8ea0ff45aad3fb",
        "0484e7821af440ac38adc8debd2ee8d1c679f5d373a48cd095a68e28f6dbc21680c6a8f94ba25e6ee4dd4222d48479e88d36258506367330e133cde313c3dfe2cf22c38aeddd9f63978aaebff2607e03432442d0b36a1a93a74c2cf9818e3b3eb3",
        "0437d0ee109f5c52f51e430ec7a58d85493afbb592289973b8f3a5f3dd58785fee7c51f16bbae012d64d6443f3df2d59147b098a0df6972dc06eb7299df8c224ce75e3a7d2af635bd46ec12d674ffe25283cc6bd09f7eddfac7c3b3b2da03ea04b",
        "0cfcc8148810f5b1d11e4b297ddca05765347f7e74c7f165422ff91cae579ae2f04483871f1641797b060520517d945b",
    ),
    (
        "ac1c0137fe6a2405cbff7650b9f89a44b582d6c004deaf9fa3039a480901e845ebbb51feae4cefaa0279156d39ddffa9",
        "044e8686e9392419aaeec8bf5bf3784cf685a3ce7078f3007b03121ebda335f4b5850bf04efc58e9e608a923c5a2add2c97b49bb725490291c25ed5c85bd531dd9d6f1b17da6ca83c60eeae46d7c1ab6de551f87f4536208b1fd2cbe1112f2fa8d",
        "04b4a3afcbeca145ede17ec757a53e1d28529730cd729b428ac7cfb4dfc71528dd4f5d823f4f9c2099948de2f85c9c688203b1eb11159cca5a7ce57f4aa4f3647ae3a8ff3c8d5e9b46976f5d9d667c6a1bae49897cbccd1f4b36b058d56172fa93",
        "eb2c598fd30f12de0cf97e9beece7eb12a6b197d178f95e749a6d4b21e042054e51c3fbe524b8352a196fe7b3635392a",
    ),
];

fn check_curve<const N: usize>(curve: &Curve<N>, vectors: &[(&str, &str, &str, &str)]) {
    for (secret, public, peer, shared) in vectors {
        let secret = unhex(secret);
        assert!(curve.is_valid_scalar(&secret));
        let own = curve
            .encode_uncompressed(&curve.mul(&curve.generator(), &secret))
            .expect("not identity");
        assert_eq!(own, unhex(public));
        let peer = curve.decode_uncompressed(&unhex(peer)).expect("on curve");
        let x = curve
            .affine_x(&curve.mul(&peer, &secret))
            .expect("not identity");
        assert_eq!(x, unhex(shared));
    }
}

#[test]
fn p256_ecdh_matches_reference() {
    check_curve(nist::p256(), P256_VECTORS);
}

#[test]
fn p384_ecdh_matches_reference() {
    check_curve(nist::p384(), P384_VECTORS);
}

fn check_order<const N: usize>(curve: &Curve<N>) {
    let order = curve.order_be();
    assert!(
        curve
            .affine_x(&curve.mul(&curve.generator(), &order))
            .is_none()
    );
    assert!(!curve.is_valid_scalar(&order));
    let mut below = order.clone();
    let last = below.len() - 1;
    below[last] -= 1;
    assert!(curve.is_valid_scalar(&below));
}

#[test]
fn generator_times_order_is_identity() {
    check_order(nist::p256());
    check_order(nist::p384());
}

#[test]
fn zero_and_wrong_length_scalars_are_invalid() {
    let curve = nist::p256();
    assert!(!curve.is_valid_scalar(&[0u8; 32]));
    assert!(!curve.is_valid_scalar(&[1u8; 31]));
    assert_eq!(curve.scalar_len(), 32);
    assert_eq!(nist::p384().scalar_len(), 48);
}

#[test]
fn identity_has_no_encoding() {
    let curve = nist::p256();
    let order = curve.order_be();
    let identity = curve.mul(&curve.generator(), &order);
    assert!(curve.encode_uncompressed(&identity).is_none());
    assert!(curve.to_affine(&identity).is_none());
}

#[test]
fn addition_matches_doubling() {
    let curve = nist::p256();
    let g = curve.generator();
    let mut two = [0u8; 32];
    two[31] = 2;
    assert_eq!(
        curve.to_affine(&curve.add(&g, &g)),
        curve.to_affine(&curve.mul(&g, &two))
    );
}

#[test]
fn invalid_points_are_rejected() {
    let curve = nist::p256();
    let valid = unhex(P256_VECTORS[0].2);
    let mut off_curve = valid.clone();
    off_curve[64] ^= 1;
    assert!(curve.decode_uncompressed(&off_curve).is_none());
    let mut compressed = valid.clone();
    compressed[0] = 0x02;
    assert!(curve.decode_uncompressed(&compressed).is_none());
    assert!(curve.decode_uncompressed(&valid[..64]).is_none());
    let mut too_large = vec![0x04];
    too_large.extend([0xffu8; 64]);
    assert!(curve.decode_uncompressed(&too_large).is_none());
    assert!(curve.decode_uncompressed(&[]).is_none());
}
