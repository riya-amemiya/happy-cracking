use std::hint::black_box;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use hc_noise::noise::{Handshake, Keypair, Role};
use hc_noise::{aead, blake2s, chacha20, poly1305, x25519};

const VOLUME: u32 = 64 << 20;

fn rate(name: &str, size: usize, mut step: impl FnMut()) {
    let width = u32::try_from(size).unwrap();
    let count = (VOLUME / width).max(1);
    let start = Instant::now();
    for _ in 0..count {
        step();
    }
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "{name} {size} B MB/s\t{:.1}\thigher",
        f64::from(count) * f64::from(width) / seconds / 1e6
    );
}

fn time(name: &str, count: u32, mut step: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..count {
        step();
    }
    let micros = start.elapsed().as_secs_f64() * 1e6 / f64::from(count);
    println!("{name} us\t{micros:.2}\tlower");
}

fn handshake(secrets: &[[u8; 32]; 4]) {
    let guest = Keypair::from_secret(secrets[0]);
    let host = Keypair::from_secret(secrets[1]);
    let mut initiator = Handshake::new(
        Role::Initiator,
        &guest,
        Keypair::from_secret(secrets[2]),
        b"",
    );
    let mut responder = Handshake::new(
        Role::Responder,
        &host,
        Keypair::from_secret(secrets[3]),
        b"",
    );
    let mut message = [0; 96];
    for step in 0..3 {
        let (writer, reader) = if step == 1 {
            (&mut responder, &mut initiator)
        } else {
            (&mut initiator, &mut responder)
        };
        let length = writer.write_message(&[], &mut message).unwrap();
        reader.read_message(&message[..length], &mut []).unwrap();
    }
    black_box((
        initiator.into_transport().unwrap(),
        responder.into_transport().unwrap(),
    ));
}

fn seed<const N: usize>(shift: usize) -> [u8; N] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_le_bytes();
    std::array::from_fn(|at| nanos[(at + shift) % nanos.len()])
}

fn main() {
    let key = seed(0);
    let nonce = seed(1);
    let secrets = std::array::from_fn(|index| seed(index + 2));
    for size in [64, 1000, 4096, 65519] {
        let plain = vec![0x5a; size];
        let mut sealed = vec![0; size + aead::TAG];
        rate("aead seal", size, || {
            black_box(aead::seal(
                &key,
                &nonce,
                &[],
                black_box(&plain),
                &mut sealed,
            ));
        });
        let mut opened = vec![0; size];
        rate("aead open", size, || {
            black_box(aead::open(
                &key,
                &nonce,
                &[],
                black_box(&sealed),
                &mut opened,
            ))
            .unwrap();
        });
    }
    let cipher = chacha20::ChaCha20::new(&key, &nonce);
    for size in [64, 1000, 65536] {
        let input = vec![0x5a; size];
        let mut output = vec![0; size];
        rate("chacha20 xor", size, || {
            cipher.xor(1, black_box(&input), &mut output);
            black_box(&output);
        });
    }
    for size in [64, 1000, 65536] {
        let input = vec![0x5a; size];
        rate("poly1305 mac", size, || {
            black_box(poly1305::mac(&key, black_box(&input)));
        });
    }
    let block = [0x5a; 64];
    time("blake2s hash 64 B", 1 << 20, || {
        black_box(blake2s::hash(&[black_box(&block)]));
    });
    time("x25519", 1 << 12, || {
        black_box(x25519::x25519(black_box(&key), &x25519::BASE_POINT));
    });
    time("noise handshake", 1 << 10, || handshake(&secrets));
}
