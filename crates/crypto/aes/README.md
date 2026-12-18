# hc-aes

AES-128, AES-192, and AES-256 block ciphers from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project, written in safe Rust with no dependencies. `hc-zip` decrypts WinZip AES entries with `HybridAes`, `hc-tls-provider` computes AES-GCM with `Aes` and its `Keystream`, and the `aes` command of `hc-symmetric` encrypts and decrypts with `HybridAes` and `TableAes`.

## Installation

```bash
cargo add hc-aes
```

## Usage

```rust
use hc_aes::{Aes, BLOCK, HybridAes, TableAes};

let key = [0x2b; 16];
let aes = Aes::new(&key).expect("a key of 16, 24, or 32 bytes");
let mut blocks = [*b"flag{aes-block!}"; 4];
aes.encrypt_blocks(&mut blocks);
aes.decrypt_blocks(&mut blocks);
assert_eq!(blocks[0], *b"flag{aes-block!}");

let nonce = [0x42; 12];
let mut stream = [[0u8; BLOCK]; 300];
aes.keystream(&nonce).fill(2, &mut stream);
let mut counter = [0u8; BLOCK];
counter[..12].copy_from_slice(&nonce);
counter[12..].copy_from_slice(&2u32.to_be_bytes());
aes.encrypt_block(&mut counter);
assert_eq!(stream[0], counter);

let hybrid = HybridAes::new(&key).expect("a key of 16, 24, or 32 bytes");
let mut many = [[7u8; BLOCK]; 100];
hybrid.encrypt_blocks(&mut many);
hybrid.decrypt_blocks(&mut many);
assert_eq!(many, [[7u8; BLOCK]; 100]);

let text = *b"flag{counter-mode}";
let mut sealed = [0u8; 18];
hybrid.apply_ctr_le(1, &text, &mut sealed);
let mut opened = [0u8; 18];
hybrid.apply_ctr_le(1, &sealed, &mut opened);
assert_eq!(opened, text);

let table = TableAes::new(&key).expect("a key of 16, 24, or 32 bytes");
let mut block = [0u8; BLOCK];
table.encrypt_block(&mut block);
table.decrypt_block(&mut block);
assert_eq!(block, [0u8; BLOCK]);
```

## Types

| Type        | Contents                                                                                                             |
| ----------- | -------------------------------------------------------------------------------------------------------------------- |
| `Aes`       | Encryption and decryption in constant time, encryption in bitsliced passes of 8, 16, 32, or 64 blocks and decryption in passes of 8 |
| `Keystream` | The encrypted counter blocks of a 12-byte nonce and a 32-bit big-endian counter, as AES-GCM uses them, in constant time and in passes of up to 128 blocks, from `Aes::keystream` |
| `TableAes`  | Encryption and decryption of one block or of many, four side by side, and CBC encryption, through lookup tables whose reads depend on the data and the key |
| `HybridAes` | Encryption and decryption of many blocks, two bitsliced passes of eight blocks with one table block beside them on x86_64 and two on aarch64 on the processors where that is faster than `TableAes` and `TableAes` on the others, and `apply_ctr_le`, counter mode over a 128-bit little-endian counter, for data that is not secret from the machine it runs on |

`new` of `Aes`, `TableAes`, and `HybridAes` takes a key of 16, 24, or 32 bytes and returns `None` for any other length.

## Related crates

- [`hc-zip`](https://crates.io/crates/hc-zip): ZIP reading whose WinZip AES entries are decrypted with `HybridAes`
- [`hc-symmetric`](https://crates.io/crates/hc-symmetric): block and stream ciphers whose `aes_cipher` runs AES-128 ECB and CBC with `HybridAes` and `TableAes`
- [`hc-tls-provider`](https://crates.io/crates/hc-tls-provider): the TLS provider whose AES-GCM runs on `Aes` and its `Keystream`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
