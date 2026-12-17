use hc_encoding::hex::encode_bytes;
use hc_noise::noise::{Error, Handshake, Keypair, MESSAGE, NAME, Role, TAG, Transport};
use hc_noise::x25519;

const PROLOGUE: &[u8] = b"hc-noise prologue";
const FIRST: &str = "e0859617e50ec529c0f0f737ce6f11004e218b951ea6a89563cd7e7fd7f5851e";
const SECOND: &str = "05036aed444517b8701ff7ba8ce4e8998f82e2b974a90d4b070661eac007c76b22b7765e1b31840a447961ea07009a3a56a060fb71877b60e6090ccdc6e1d1d7a815ce70fe596d7ccdb36e2b44ddbe13f58aaea9687a34f4fdf1c284ff5fc2141f8159f0f7865e191926b5";
const THIRD: &str = "d7cf2de21cdd397d0d66cbe7dc22ea7e207d34d898e43530f6a8cdb58d22ff303bb7fb0eabed7d0f8cbd71bc2cf201cc08bb3f804d548811a1ebd103c689ea389cd835aca0";
const HASH: &str = "f8acb8887371ac5df0d18844616c314cc417190e39c1774771339fb020da12f2";

fn initiator_static() -> Keypair {
    Keypair::from_secret(std::array::from_fn(|i| i as u8 + 1))
}

fn responder_static() -> Keypair {
    Keypair::from_secret(std::array::from_fn(|i| 0xa0 ^ i as u8))
}

fn initiator() -> Handshake {
    let ephemeral = Keypair::from_secret(std::array::from_fn(|i| (i as u8).wrapping_mul(3) ^ 0x40));
    Handshake::new(Role::Initiator, &initiator_static(), ephemeral, PROLOGUE)
}

fn responder() -> Handshake {
    let ephemeral = Keypair::from_secret(std::array::from_fn(|i| {
        (i as u8).wrapping_mul(5).wrapping_add(7)
    }));
    Handshake::new(Role::Responder, &responder_static(), ephemeral, PROLOGUE)
}

fn send(from: &mut Handshake, to: &mut Handshake, payload: &[u8]) -> Vec<u8> {
    let mut message = vec![0; MESSAGE];
    let length = from.write_message(payload, &mut message).unwrap();
    message.truncate(length);
    let mut out = vec![0; MESSAGE];
    let read = to.read_message(&message, &mut out).unwrap();
    assert_eq!(&out[..read], payload);
    message
}

fn finished() -> (Transport, Transport) {
    let (mut i, mut r) = (initiator(), responder());
    send(&mut i, &mut r, b"");
    send(&mut r, &mut i, b"flag{noise}");
    send(&mut i, &mut r, b"hello");
    (i.into_transport().unwrap(), r.into_transport().unwrap())
}

#[test]
fn protocol_name() {
    assert_eq!(NAME, b"Noise_XX_25519_ChaChaPoly_BLAKE2s");
}

#[test]
fn messages_match_snow() {
    let (mut i, mut r) = (initiator(), responder());
    assert_eq!(encode_bytes(&send(&mut i, &mut r, b"")), FIRST);
    assert_eq!(encode_bytes(&send(&mut r, &mut i, b"flag{noise}")), SECOND);
    assert_eq!(encode_bytes(&send(&mut i, &mut r, b"hello")), THIRD);
    assert!(i.is_finished() && r.is_finished());
    assert_eq!(encode_bytes(i.hash()), HASH);
    assert_eq!(i.hash(), r.hash());
}

#[test]
fn transport_messages_match_snow() {
    let (i, r) = finished();
    let mut out = vec![0; MESSAGE];
    let length = i.write_message(0, b"flag{transport}", &mut out).unwrap();
    assert_eq!(
        encode_bytes(&out[..length]),
        "e8ecc5e0e33b9120eaed89b389d11d2902b13e3636b3e61a0100f21575fb73"
    );
    let length = r.write_message(7, b"pong", &mut out).unwrap();
    assert_eq!(
        encode_bytes(&out[..length]),
        "d6309fd1934a2b5ace91f7cb28a7e8e84267afc6"
    );
    assert_eq!(encode_bytes(i.hash()), HASH);
}

#[test]
fn transport_roundtrips_both_ways() {
    let (i, r) = finished();
    let mut message = vec![0; MESSAGE];
    let mut out = vec![0; MESSAGE];
    let length = i.write_message(3, b"ping", &mut message).unwrap();
    assert_eq!(r.read_message(3, &message[..length], &mut out), Ok(4));
    assert_eq!(&out[..4], b"ping");
    let length = r.write_message(3, b"pong", &mut message).unwrap();
    assert_eq!(i.read_message(3, &message[..length], &mut out), Ok(4));
    assert_eq!(&out[..4], b"pong");
}

#[test]
fn remote_static_is_the_peer_public_key() {
    let (i, r) = finished();
    assert_eq!(i.remote_static(), responder_static().public());
    assert_eq!(r.remote_static(), initiator_static().public());
    assert_eq!(
        encode_bytes(initiator_static().public()),
        "07a37cbc142093c8b755dc1b10e86cb426374ad16aa853ed0bdfc0b2b86d1c7c"
    );
}

#[test]
fn keypair_public_key_is_x25519_of_the_secret() {
    let pair = responder_static();
    assert_eq!(pair.public(), &x25519::public_key(pair.secret()));
}

#[test]
fn generated_keypairs_differ() {
    let a = Keypair::generate().unwrap();
    let b = Keypair::generate().unwrap();
    assert_ne!(a.secret(), b.secret());
    assert_eq!(a.public(), &x25519::public_key(a.secret()));
}

#[test]
fn wrong_counter_fails_to_decrypt() {
    let (i, r) = finished();
    let mut message = vec![0; MESSAGE];
    let mut out = vec![0; MESSAGE];
    let length = i.write_message(1, b"flag{order}", &mut message).unwrap();
    assert_eq!(
        r.read_message(2, &message[..length], &mut out),
        Err(Error::Decrypt)
    );
}

#[test]
fn tampered_transport_message_fails() {
    let (i, r) = finished();
    let mut message = vec![0; MESSAGE];
    let mut out = vec![0; MESSAGE];
    let length = i.write_message(0, b"flag{tamper}", &mut message).unwrap();
    message[2] ^= 0x10;
    assert_eq!(
        r.read_message(0, &message[..length], &mut out),
        Err(Error::Decrypt)
    );
}

#[test]
fn reserved_counter_is_refused() {
    let (i, r) = finished();
    let mut message = vec![0; MESSAGE];
    assert_eq!(
        i.write_message(u64::MAX, b"x", &mut message),
        Err(Error::Nonce)
    );
    assert_eq!(
        r.read_message(u64::MAX, &message[..TAG + 1], &mut [0; 1]),
        Err(Error::Nonce)
    );
}

#[test]
fn transport_lengths_are_checked() {
    let (i, r) = finished();
    let mut message = vec![0; MESSAGE + 1];
    let payload = vec![0; MESSAGE - TAG + 1];
    assert_eq!(
        i.write_message(0, &payload, &mut message),
        Err(Error::Length)
    );
    assert_eq!(
        i.write_message(0, b"flag", &mut [0; TAG + 3]),
        Err(Error::Length)
    );
    assert_eq!(
        r.read_message(0, &message, &mut vec![0; MESSAGE]),
        Err(Error::Length)
    );
    assert_eq!(
        r.read_message(0, &[0; TAG - 1], &mut []),
        Err(Error::Decrypt)
    );
    let length = i.write_message(0, b"flag", &mut message).unwrap();
    assert_eq!(
        r.read_message(0, &message[..length], &mut [0; 3]),
        Err(Error::Length)
    );
}

#[test]
fn tampered_second_message_breaks_the_handshake() {
    let (mut i, mut r) = (initiator(), responder());
    send(&mut i, &mut r, b"");
    let mut message = vec![0; MESSAGE];
    let length = r.write_message(b"", &mut message).unwrap();
    message[40] ^= 1;
    let mut out = vec![0; MESSAGE];
    assert_eq!(
        i.read_message(&message[..length], &mut out),
        Err(Error::Decrypt)
    );
    assert_eq!(i.write_message(b"", &mut message), Err(Error::Order));
    assert_eq!(
        i.read_message(&message[..length], &mut out),
        Err(Error::Order)
    );
}

#[test]
fn steps_out_of_order_are_refused() {
    let (mut i, mut r) = (initiator(), responder());
    let mut message = vec![0; MESSAGE];
    let mut out = vec![0; MESSAGE];
    assert_eq!(r.write_message(b"", &mut message), Err(Error::Order));
    assert_eq!(i.read_message(&message[..32], &mut out), Err(Error::Order));
    assert!(matches!(initiator().into_transport(), Err(Error::Order)));
    send(&mut i, &mut r, b"");
    assert_eq!(i.write_message(b"", &mut message), Err(Error::Order));
}

#[test]
fn short_first_message_is_refused() {
    let mut r = responder();
    assert_eq!(r.read_message(&[0; 31], &mut [0; 8]), Err(Error::Length));
}

#[test]
fn small_output_buffer_is_refused() {
    let mut i = initiator();
    assert_eq!(i.write_message(b"", &mut [0; 31]), Err(Error::Length));
}

#[test]
fn errors_have_messages() {
    for error in [Error::Order, Error::Length, Error::Decrypt, Error::Nonce] {
        assert!(!error.to_string().is_empty());
    }
}
