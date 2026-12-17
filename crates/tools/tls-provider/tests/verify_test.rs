mod common;

use common::unhex;
use hc_tls_provider::verify::{self, Algorithm, Scheme};

const P256_KEY: &str = "04a42e3352f27701a2d06dd22963c6989352edb8fb295a62d14f4761a6682830541255a53ac474570cd2cad15d33adc8676dcb6b7cd5583561330252bc1ab72557";
const P384_KEY: &str = "04cfb488cf5b727172b7d841b757dd5ab543ac4e36573c05a2c1abb497338aab28edcb33cecaeb6c54654fb39ed152fe746d45c8dead1ae66cb323760babcad6155f6fc06f6f92764bf36a2c889c10a4a6aaaf1c243ebbc6ef84f296a31bd61e62";
const RSA_KEY: &str = "3082010a0282010100a689624965fadcb818530799774cc528fa6fd831a820646c9318cf00d98dffc67493d1aaa9543e51f518202f3bc979ac1aebd3c2204e28f703666da0656356538ffa5a72897a9c0576d8699c7e4cd5394e2ba4d3fe177a892a35ae9f46b66b3ed7533437edd25cb20e29dad4159cc4611fd687af52abac606efcb734434dc344c0b2e03d5953a1e5893b0e3336c29fabf0540dfcdcbc00adf1e43abb99967946f33a806849d4a3ae28b36b3db099b1e19b5ae468d0527f6950186d478ed50b7eab25a497f93769b60e9bdf8e4039536c7dc3144f6035c60050cc476fcf5a732ff505181232954e9465c4c6c87694ea065b7e9ac6116ea3be9f479fc0729dd6c10203010001";
const RSA_1024_KEY: &str = "30818902818100c5a0f355af5c097427df3cf4cceb33117bdc8d62e587affb77651c4650fa3dcd8abdb406df75f4b69d179dc6c1470ab4e0191be04d1fb3e8db4164afb0d26ec14574a6d550894ae94261f417a45c8a136f7777e9719b5bfd7d6ac138e034e75d4d1e07efe25fa6cd1e32459537c0f32050e669bfcfbc367ab934e37e8ff9435f0203010001";

type Case = (
    &'static Algorithm,
    &'static str,
    &'static [u8],
    &'static str,
);

const CASES: &[Case] = &[
    (
        &verify::ECDSA_P256_SHA256,
        P256_KEY,
        b"flag{ecdsa_p256_sha256}",
        "3045022100e24f677ffe858cdc185d7607315e994dd5899b9be39ab96fbbbac18e0b8d9291022011c0ab6308eee088104efb84bc17995dc6929b4ef574c43bdb91513ae8970842",
    ),
    (
        &verify::ECDSA_P256_SHA384,
        P256_KEY,
        b"flag{ecdsa_p256_sha384}",
        "3045022026494eda267d58d9e3fd4b2cc1a01b702bfdbcd0b93aaf1edf2e3ebfb5df6b3d022100cee0c6434da4fde0ea4750ffc9da2595c67495a5986084b49f084bd84ad3198d",
    ),
    (
        &verify::ECDSA_P384_SHA256,
        P384_KEY,
        b"flag{ecdsa_p384_sha256}",
        "3065023100ea475c44c8fe0ceb771074ca135d78d91bf93e25be5e2df42a64956129dae72f48fea67e6e88968a82cbe28247a7173702303a7d2a346910311c524a8013b06a042e1e03c2e6e8216cbc67fd1ae7689757bddbe51173db316d57aca0d170f848eb2f",
    ),
    (
        &verify::ECDSA_P384_SHA384,
        P384_KEY,
        b"flag{ecdsa_p384_sha384}",
        "30640230293a59a4d958afe0cf0c60b3491524f15bdcfdf19aec5394e6b278220578271be7fa4914cb4fb432f4addfe416b976f802306a13c0a6351fd6ba4eed120569ae94b5315b11f80c35b7907d7c546f73874cc144d718ff4a79538b20fb8cd18dcf56f3",
    ),
    (
        &verify::ED25519,
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        b"",
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
    ),
    (
        &verify::ED25519,
        "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
        b"r",
        "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
    ),
    (
        &verify::ED25519,
        "142af897b774ebf4c9f95943bb336dbde6431e1d0775b3b3761b364bdb221b2e",
        b"flag{ed25519}",
        "9bcd6296182b2308f4e1d452aae3c03004267eed1c10dfd0c85298cc211885daed52dcb04f2b73c7dc9cd3a1054fa82299dd9896c9c5cdb2b80243c13503970f",
    ),
    (
        &verify::RSA_PKCS1_2048_8192_SHA256,
        RSA_KEY,
        b"flag{rsa_sha256}",
        "a49c87f3d8bd942b7f6f99e9ef16b8bc559fdb7a4e5a5a4e0fd387638608328f87ecdb75f4d94d3e5f44da3269150900814b4c4d73e93444df1c87777305d3c9d9d93a93e8cfaa09ce09617f48136f5dcca731ace0c8510b19e02a2f0b5d80f8d1ec92ad324eca0b625da90a2bd540b9567fe00d6bbc1296b9ddc9d81131877ed0a0bcbd34befb6930d31c7f5a9621941d74ec5a2d5b327b3d5f8f25becd64dd3f33192f09334fd92852203d2ce57f1f637d12e64a44fd8112629b9689e92148aed85d20cb66ae5565f51c1010bb8fb83a888fdaaba08983d67581ce0907c625dd9249f8bbe178b2a8702775202ec8a6c860358efb1a1d3f0627d1b15be8baa1",
    ),
    (
        &verify::RSA_PSS_2048_8192_SHA256_LEGACY_KEY,
        RSA_KEY,
        b"flag{rsa_sha256}",
        "8681c7e65a1a96bdc015e0087f0b884acb9397547c3b68e80449dcf0e4fbf2f09183bb5dac655d4fd1af92d17a912f2aec8dbc0311acb484d553a42829bb50e632160b5badd0cdc84271aae6953e75d9e1b65e84cc194c48eea97f42eb1bdfe2ff1ce87e261fb97a6d9d40c1fce531622ca6845ac2e334fed563c19e808f9aa70fc275d0de4f9f60934e90f9fd302daac94b749248cc90b3d1cc1985caf8b6c4b92c84b04b6cdec9f3ecde43fcc0da0e3cff6b296847859661b96bf6e630f5679d61a57de28667ec8acdb387743bf671aab4e6bd7e96a2674a72c23a2541a58cf891d9ee60b0084d8bf47281b9f1bc4227dfd0ca58305b1ba01a80225dfadfdb",
    ),
    (
        &verify::RSA_PKCS1_2048_8192_SHA384,
        RSA_KEY,
        b"flag{rsa_sha384}",
        "a2ad962130c0b35d4218aa45e89b6bb0455512344ce5a949aaf21bfc6e9f18d7258b330e4a34adc992e9ff89107c872e3a421a4f999f1c7cb17508e294772167941f13e8c7eb4ca18358c31c1c92a1aee94a27ab344179c5c6537527e197e4a5d6a36d0e833383fb378fc90a38af098f01d41d77c884ad983b784c152c05be68911b448a1d4c9811acded38e7e68725cbf68099ecc511ee58501a56a9ea170e4e7a1e83b59dbfc9918475a31bbb93faf87f4ec3e1c7fcb6dc523900485ad2a6152b2025cfe27090769968285ba5a7c1d42e08fd40f0a2f7b65b0b73a2949dcd83bec95ed2879e88d7cf22489807dd769d0b99b0df27e3fdb0b47fe147779725c",
    ),
    (
        &verify::RSA_PSS_2048_8192_SHA384_LEGACY_KEY,
        RSA_KEY,
        b"flag{rsa_sha384}",
        "69423d3fab23f48d5342f69ad59f2ea3bf82d54ef86db9c7a2e4feb73af9ceefaf7429f96201bfa77f3bcbbc9c8f8fdd7a699f93f96ac1d43d57962873820e7e78525615ead089c3aed0180e8e59e32be6ee0b0d375c8aae8086e431b962d24b81d6480854aada011b97d70f931eaeffcf534f171d43fbe6b58fc5407caf3e19db1dc478c4d338e15cf529c6a245a0d01555420707db4406b8dce047b78a9fff19da7314bcfbd019124dc822556fbd7390d957faea04cb61e0b8285ea6dc8a2ce7b5b17ad37248a3d85c1c6ffe1dfc9d2953de07a5c16375167b9c39fe0e827c37a9ccb550e477769ac69c8f63a90c99943bdb230caaf6975caf8377b93098b7",
    ),
    (
        &verify::RSA_PKCS1_2048_8192_SHA512,
        RSA_KEY,
        b"flag{rsa_sha512}",
        "555f3418d2286e22227eb224f38d16d93e4d15ffbdc1102ca10870d8823caf1496b57eae6ee0dcd90de57ba0f1141b6f1646ab56c57dbcdc101f447151292f09d2b7a8ae9ce7f80ac95d119281da3988c5e6b8dfc6a672437484a38f0cc3b0752a8f199b4be94a3590add649255cfb3c9d65acdd7b12f0bb8e069434844f22a4940d4769cbae4104efad6b1e6d5552fe4da6913cbbed7cb70638f2068eed598e367638acbb1c75bd6b35923734fc22f595c11193099aa592359f0c27e841cf33057d2b9d03ac9bdbf02bb4716cb119ad61ef82f46a24585f8a370c86321d1d7dc0b8bb90ed41442a18205ff1c7a59fcbef320d51f82d5662205b985b0c9b67ec",
    ),
    (
        &verify::RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
        RSA_KEY,
        b"flag{rsa_sha512}",
        "7cc8d6d3c800ece52753ccc246a32ee3850bcfa0cf19f8126a3efff1a9b1e192e8dee91808d04b8711236b38cbc6d05bf628788cb06a861bf15ba49146326309ac7599b922fae28607d2865d2154eb5271352c30d84f651f92980bf76004ea186732daeacb8f43413867e169784d05427e0d59924ac2665218f5eade9e2662f746f817595a511135b34bc8e6ab93f70154e9d771225b869fd40cb5545890f5c1f3055786723206887faf7804078e19c047065b7511b60b045aadbd8a2ef086c2fec2c473523f4f7b2904c70f93a4a5f7652e84734073ddad4af0070617e6143a3ee3dedae89cf0af2fbc03fa71c37c41ded7fc1fcd32636276169b735817c181",
    ),
];

#[test]
fn reference_signatures_verify() {
    for (alg, key, message, signature) in CASES {
        assert!(
            alg.verify(&unhex(key), message, &unhex(signature)),
            "{alg:?}"
        );
    }
}

#[test]
fn a_changed_message_does_not_verify() {
    for (alg, key, message, signature) in CASES {
        let mut changed = message.to_vec();
        changed.push(b'!');
        assert!(
            !alg.verify(&unhex(key), &changed, &unhex(signature)),
            "{alg:?}"
        );
    }
}

#[test]
fn a_changed_or_empty_signature_does_not_verify() {
    for (alg, key, message, signature) in CASES {
        let mut sig = unhex(signature);
        let last = sig.len() - 1;
        sig[last] ^= 1;
        assert!(!alg.verify(&unhex(key), message, &sig), "{alg:?}");
        assert!(!alg.verify(&unhex(key), message, &[]), "{alg:?}");
    }
}

#[test]
fn a_truncated_public_key_does_not_verify() {
    for (alg, key, message, signature) in CASES {
        let key = unhex(key);
        assert!(
            !alg.verify(&key[..key.len() - 1], message, &unhex(signature)),
            "{alg:?}"
        );
    }
}

#[test]
fn an_rsa_pkcs1_signature_does_not_verify_as_pss() {
    let (_, key, message, signature) = CASES[7];
    assert!(!verify::RSA_PSS_2048_8192_SHA256_LEGACY_KEY.verify(
        &unhex(key),
        message,
        &unhex(signature)
    ));
}

#[test]
fn absent_params_variants_verify_pkcs1_signatures_under_their_own_ids() {
    let pairs = [
        (
            &verify::RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS,
            &verify::RSA_PKCS1_2048_8192_SHA256,
            CASES[7],
        ),
        (
            &verify::RSA_PKCS1_2048_8192_SHA384_ABSENT_PARAMS,
            &verify::RSA_PKCS1_2048_8192_SHA384,
            CASES[9],
        ),
        (
            &verify::RSA_PKCS1_2048_8192_SHA512_ABSENT_PARAMS,
            &verify::RSA_PKCS1_2048_8192_SHA512,
            CASES[11],
        ),
    ];
    for (alg, with_params, (_, key, message, signature)) in pairs {
        assert!(alg.verify(&unhex(key), message, &unhex(signature)));
        assert_eq!(alg.public_key_alg_id, with_params.public_key_alg_id);
        assert_eq!(
            alg.signature_alg_id,
            &with_params.signature_alg_id[..with_params.signature_alg_id.len() - 2]
        );
    }
}

#[test]
fn rsa_keys_below_2048_bits_are_refused() {
    let signature = "5c8b74d9354615252c17ee6f201b4e6daf845d124e6f4b0dfdfcafcc603d646c8c75663f8ff0e4bb119b7a8c47c19850d133f77366004efe608ca1373557b6d21e15edea0d699069052f5fd9bf423f80fdd7e7d42d9b05d55f6a952e4029bd2fbae3bb9eaa98787dbd2eec5d29a218478d67fdf09b9fdffb6fba3ab1b110ff86";
    assert!(!verify::RSA_PKCS1_2048_8192_SHA256.verify(
        &unhex(RSA_1024_KEY),
        b"flag{short}",
        &unhex(signature)
    ));
}

#[test]
fn ecdsa_rejects_zero_and_out_of_range_scalars() {
    let key = unhex(P256_KEY);
    assert!(!verify::ECDSA_P256_SHA256.verify(&key, b"m", &unhex("3006020100020101")));
    let mut big_r = vec![0x30, 0x26, 0x02, 0x21, 0x00];
    big_r.extend([0xffu8; 32]);
    big_r.extend([0x02, 0x01, 0x01]);
    assert!(!verify::ECDSA_P256_SHA256.verify(&key, b"m", &big_r));
}

#[test]
fn ed25519_rejects_a_non_canonical_s() {
    let (_, key, message, signature) = CASES[4];
    let mut sig = unhex(signature);
    sig[63] |= 0xf0;
    assert!(!verify::ED25519.verify(&unhex(key), message, &sig));
}

#[test]
fn algorithm_ids_are_the_der_contents_of_their_algorithm_identifiers() {
    assert_eq!(
        verify::ECDSA_P256_SHA256.public_key_alg_id,
        unhex("06072a8648ce3d020106082a8648ce3d030107")
    );
    assert_eq!(
        verify::ECDSA_P384_SHA384.public_key_alg_id,
        unhex("06072a8648ce3d020106052b81040022")
    );
    assert_eq!(
        verify::ECDSA_P384_SHA384.signature_alg_id,
        unhex("06082a8648ce3d040303")
    );
    assert_eq!(verify::ED25519.public_key_alg_id, unhex("06032b6570"));
    assert_eq!(
        verify::RSA_PKCS1_2048_8192_SHA256.public_key_alg_id,
        unhex("06092a864886f70d0101010500")
    );
    assert_eq!(
        verify::RSA_PKCS1_2048_8192_SHA256.signature_alg_id,
        unhex("06092a864886f70d01010b0500")
    );
    assert_eq!(
        &verify::RSA_PSS_2048_8192_SHA256_LEGACY_KEY.signature_alg_id[..11],
        unhex("06092a864886f70d01010a")
    );
}

#[test]
fn all_lists_every_algorithm_once() {
    assert_eq!(verify::ALL.len(), 14);
    for (index, alg) in verify::ALL.iter().enumerate() {
        assert!(
            verify::ALL[index + 1..]
                .iter()
                .all(|other| !std::ptr::eq(*alg, *other))
        );
    }
}

#[test]
fn schemes_carry_their_tls_ids() {
    let ids: Vec<u16> = Scheme::ALL.iter().map(|scheme| scheme.id()).collect();
    assert_eq!(
        ids,
        [
            0x0503, 0x0403, 0x0807, 0x0806, 0x0805, 0x0804, 0x0601, 0x0501, 0x0401
        ]
    );
}

#[test]
fn from_id_finds_each_scheme_and_rejects_unknown_ids() {
    for scheme in Scheme::ALL {
        assert_eq!(Scheme::from_id(scheme.id()), Some(scheme));
    }
    assert_eq!(Scheme::from_id(0x0603), None);
    assert_eq!(Scheme::from_id(0x0201), None);
}

#[test]
fn pkcs1_schemes_are_left_out_of_tls13() {
    for scheme in Scheme::ALL {
        let pkcs1 = matches!(
            scheme,
            Scheme::RsaPkcs1Sha256 | Scheme::RsaPkcs1Sha384 | Scheme::RsaPkcs1Sha512
        );
        assert_eq!(scheme.in_tls13(), !pkcs1, "{scheme:?}");
    }
}

#[test]
fn rsa_schemes_are_the_pss_and_pkcs1_ones() {
    for scheme in Scheme::ALL {
        let rsa = !matches!(
            scheme,
            Scheme::EcdsaP256Sha256 | Scheme::EcdsaP384Sha384 | Scheme::Ed25519
        );
        assert_eq!(scheme.is_rsa(), rsa, "{scheme:?}");
    }
}

#[test]
fn ecdsa_schemes_try_their_own_curve_first_and_then_the_other() {
    let p384: Vec<*const Algorithm> = Scheme::EcdsaP384Sha384
        .algorithms()
        .iter()
        .map(|alg| std::ptr::from_ref(*alg))
        .collect();
    assert_eq!(
        p384,
        [
            std::ptr::from_ref(&verify::ECDSA_P384_SHA384),
            std::ptr::from_ref(&verify::ECDSA_P256_SHA384)
        ]
    );
    let p256: Vec<*const Algorithm> = Scheme::EcdsaP256Sha256
        .algorithms()
        .iter()
        .map(|alg| std::ptr::from_ref(*alg))
        .collect();
    assert_eq!(
        p256,
        [
            std::ptr::from_ref(&verify::ECDSA_P256_SHA256),
            std::ptr::from_ref(&verify::ECDSA_P384_SHA256)
        ]
    );
}

#[test]
fn every_scheme_verifies_a_reference_signature_through_its_algorithms() {
    let pairs = [
        (Scheme::EcdsaP256Sha256, CASES[0]),
        (Scheme::EcdsaP384Sha384, CASES[3]),
        (Scheme::Ed25519, CASES[6]),
        (Scheme::RsaPkcs1Sha256, CASES[7]),
        (Scheme::RsaPssSha256, CASES[8]),
        (Scheme::RsaPkcs1Sha384, CASES[9]),
        (Scheme::RsaPssSha384, CASES[10]),
        (Scheme::RsaPkcs1Sha512, CASES[11]),
        (Scheme::RsaPssSha512, CASES[12]),
    ];
    for (scheme, (_, key, message, signature)) in pairs {
        assert!(
            scheme.algorithms().iter().any(|alg| alg.verify(
                &unhex(key),
                message,
                &unhex(signature)
            )),
            "{scheme:?}"
        );
    }
}
