# hc-aes

AES-128, AES-192, and AES-256 block ciphers from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project, written in safe Rust with no dependencies. `hc-zip` decrypts WinZip AES entries with `HybridAes`.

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
| `Aes`       | Encryption and decryption in constant time, eight blocks per bitsliced pass                                          |
| `TableAes`  | Encryption and decryption of one block, and CBC encryption, through lookup tables whose reads depend on the data and the key |
| `HybridAes` | Encryption and decryption of many blocks, a bitsliced pass of eight blocks with four table blocks beside it, and `apply_ctr_le`, counter mode over a 128-bit little-endian counter, for data that is not secret from the machine it runs on |

`new` of all three types takes a key of 16, 24, or 32 bytes and returns `None` for any other length.

## Related crates

- [`hc-zip`](https://crates.io/crates/hc-zip): ZIP reading whose WinZip AES entries are decrypted with `HybridAes`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
