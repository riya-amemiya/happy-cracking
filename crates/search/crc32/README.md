# hc-crc32

CRC-32 from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It computes the checksum of IEEE 802.3, with the reflected polynomial `0xEDB88320`, that ZIP, gzip, and PNG files store. The crate has no dependencies and no `unsafe`.

## Installation

```bash
cargo add hc-crc32
```

## Usage

```rust
fn main() {
    assert_eq!(hc_crc32::checksum(b"123456789"), 0xCBF4_3926);

    let register = b"123456789"
        .iter()
        .fold(u32::MAX, |register, &byte| hc_crc32::fold_byte(register, byte));
    assert_eq!(!register, 0xCBF4_3926);
}
```

## Contents

| Item          | Contents                                                                             |
| ------------- | ------------------------------------------------------------------------------------ |
| `checksum`    | The CRC-32 of a slice                                                                |
| `fold_byte`   | The register after one more byte, without the inversion at the start and at the end  |
| `fold_chunk8` | The register after eight more bytes, without the inversion at the start and at the end |

`checksum` folds eight bytes per step with eight tables that are built at compile time. It folds each 16 KiB of the slice as four lanes of 4 KiB side by side and joins the four results with multiplications modulo the polynomial.

## Related crates

- [`hc-hash`](https://crates.io/crates/hc-hash): the `crc32` and `crc32-forge` commands of `happy-cracking`
- [`hc-zip`](https://crates.io/crates/hc-zip): the ZIP reader that checks its entries and folds the ZipCrypto keys with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::crc32`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
