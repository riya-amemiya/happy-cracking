# hc-zip

Reader of ZIP archives from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It lists the entries of an archive held in memory, checks a password against an encrypted entry without decrypting its data, and decrypts and decompresses an entry with an output limit. It reads ZIP64 archives, archives behind a prefix such as a self-extracting stub, ZipCrypto, and WinZip AES-128, AES-192, and AES-256, and the Stored and Deflate methods. The crate has no `unsafe`.

## Installation

```bash
cargo add hc-zip
```

## Usage

```rust
use hc_zip::{Archive, Encryption};

fn main() -> Result<(), hc_zip::Error> {
    let bytes = std::fs::read("flag.zip").unwrap_or_default();
    let archive = Archive::parse(&bytes, 1000)?;
    for entry in archive.entries() {
        if entry.encryption() != Encryption::None && entry.check(b"password") {
            if let Some(data) = entry.decrypt(b"password", 1 << 30) {
                println!("{}: {} bytes", entry.name(), data.len());
            }
        }
    }
    Ok(())
}
```

## Contents

| Item         | Contents                                                                                                        |
| ------------ | --------------------------------------------------------------------------------------------------------------- |
| `Archive`    | The entries of an archive, read from its central directory with `Archive::parse` and a largest entry count      |
| `Entry`      | One entry, with its name, method, encryption, flags, CRC-32, sizes, and data, and `check`, `check_lanes`, and `decrypt` |
| `LANES`      | The number of passwords that `Entry::check_lanes` takes, 8                                                      |
| `Method`     | Stored, Deflated, the AES marker method, or another method that the reader does not decompress                  |
| `Encryption` | None, ZipCrypto, or WinZip AES with its `Strength` and its version, AE-1 or AE-2                                |
| `Error`      | The reason for which an archive or the data of an entry cannot be read                                          |

`Entry::name` decodes a name as UTF-8 and otherwise as code page 437, and takes the name of an Info-ZIP Unicode Path field when the CRC-32 in the field matches the stored name. `Entry::data` is the data of an entry as the archive stores it, with the ZipCrypto header or the WinZip salt, verifier, and authentication code, and holds an error when the local header cannot be read.

`Entry::check` decrypts the 12-byte ZipCrypto header and compares its last byte with the high byte of the CRC-32, or of the modification time when the entry has a data descriptor. For WinZip AES it derives one PBKDF2-HMAC-SHA1 block and compares the 2-byte password verifier. A wrong password passes the ZipCrypto check once in 256 tries and the WinZip check once in 65,536 tries. `Entry::check_lanes` gives the result of `check` for each of eight passwords, and derives the eight WinZip blocks together on a CPU without SHA instructions.

`Entry::decrypt` returns the data only when everything holds: the WinZip authentication code, the Deflate stream, the output limit, and the CRC-32, which AE-2 entries leave out. A ZipCrypto entry in Deflate is decrypted up to 256 bytes first, then up to 4 KiB and 64 KiB, and each of those starts is decoded with `hc_inflate::inflate_prefix`, so a wrong password that passes the header check is refused after a few hundred bytes instead of after the whole entry, and a stream that ends inside a start is not decrypted further.

A WinZip AES entry is decrypted with `HybridAes` of `hc-aes`. When `hc-par` allows more than one thread, the PBKDF2 blocks of the keys are derived on separate threads. A Stored entry then runs the HMAC-SHA1 of the data on its own thread while the AES-CTR runs over pieces of 16 KiB on the others. A Deflate entry runs the AES-CTR over the pieces and then the HMAC-SHA1 on one thread, and is decoded with `hc_inflate::inflate_pieces` from each piece as soon as it is decrypted. The output is returned only when the HMAC-SHA1 matches.

## Related crates

- [`hc-aes`](https://crates.io/crates/hc-aes): the AES of the WinZip AES entries of this crate

- [`hc-crack`](https://crates.io/crates/hc-crack): password cracking whose `zipcrack` module reads archives with this crate
- [`hc-crc32`](https://crates.io/crates/hc-crc32): the CRC-32 of the entries and of the ZipCrypto keys
- [`hc-inflate`](https://crates.io/crates/hc-inflate): the Deflate decoder of this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
