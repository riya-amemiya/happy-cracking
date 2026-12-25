# Hashes and JWT

`hc-hash` in `crates/crypto/hash` holds seven modules. Each one defines a
`hc_args::Subcommand` enum and a `run` function, and `HashCryptoCommands` in
`crates/app/happy-cracking/src/main.rs` turns them into the commands below.
The same enum also holds `hashcrack` and `zipcrack`, which belong to
`hc-crack`. The crate depends on `hc-crc32`, `hc-digest`, and `hc-encoding`
of the workspace. It takes its digests from `hc-digest`, CRC-32 from
`hc-crc32`, base64url from `hc_encoding::base64::encode_url_safe` and
`decode_url_safe`, JSON from `ninjson`, and the parallel search from
`hc-par`. The options and the output of each command are in [Hash and crypto](../readme/hash-and-crypto.md).

| Module        | Command       | Work                                              |
| ------------- | ------------- | ------------------------------------------------- |
| `hash`        | `hash`        | MD5, SHA-1, SHA-256, and SHA-512 digests in hex   |
| `hashid`      | `hashid`      | Candidate hash types from length, digits, prefix  |
| `hmac`        | `hmac`        | HMAC tags and their constant-time check           |
| `crc32`       | `crc32`       | CRC-32 checksum and its check                     |
| `crc32_forge` | `crc32-forge` | Four bytes that give data a chosen CRC-32         |
| `hash_ext`    | `hash-ext`    | SHA-256 length extension                          |
| `jwt`         | `jwt`         | JWT decoding, analysis, cracking, and forging     |

```mermaid
flowchart LR
    cli["HashCryptoCommands in main.rs"] --> hash["hash::run"]
    cli --> hashid["hashid::run"]
    cli --> hmac["hmac::run"]
    cli --> crc["crc32::run"]
    cli --> forge["crc32_forge::run"]
    cli --> ext["hash_ext::run"]
    cli --> jwt["jwt::run"]
    crc -- "checksum" --> crate["hc-crc32"]
    forge -- "fold_chunk8, fold_byte, checksum" --> crate
    hash --> digests["hc-digest"]
    hmac --> digests
    ext -- "compress256" --> block["hc_digest::sha256"]
    jwt --> digests
    jwt --> b64["hc_encoding::base64 encode_url_safe, decode_url_safe"]
    jwt --> json["ninjson"]
    jwt --> par["hc_par::find_map_any over chunks"]
```

## Input limits

Every module bounds its input before the expensive step, so a hostile
argument or file costs a length check and nothing more. The
`check_*_input_len` helpers take a `max_bytes` argument and clamp it to the
constant of their module with `min`, so a caller can lower a limit and never
raise it. The tests call them with a limit of 2 bytes and require the
rejection to take less than 100 ms, as
`check_hash_input_len_rejects_oversized` in
`crates/crypto/hash/tests/hash_test.rs` does.

| Constant                     | Value     | What it bounds                            |
| ---------------------------- | --------- | ----------------------------------------- |
| `MAX_HASH_BYTES`             | 16 MiB    | The text that `hash` digests              |
| `MAX_HASHID_LEN`             | 4096      | The trimmed text that `hashid` classifies |
| `MAX_HMAC_BYTES`             | 16 MiB    | The key and the message of `hmac`, each   |
| `MAX_HMAC_TAG_HEX_LEN`       | 128       | The hex tag that a `verify-*` decodes     |
| `MAX_CRC32_BYTES`            | 16 MiB    | The text of `crc32`                       |
| `MAX_CRC32_CHECKSUM_HEX_LEN` | 8         | The checksum of `crc32 verify`            |
| `MAX_CRC32_FORGE_BYTES`      | 16 MiB    | The decoded data and suffix of the forge  |
| `MAX_CRC32_TARGET_HEX_LEN`   | 8         | The target of `crc32-forge`               |
| `MAX_APPEND_LEN`             | 64 KiB    | The data that `hash-ext` appends          |
| `MAX_ORIGINAL_HASH_HEX_LEN`  | 64        | The trimmed hash that `hash-ext` extends  |
| `MAX_JWT_LEN`                | 64 KiB    | A trimmed token and a forged payload      |
| `MAX_JWT_WORDLIST_BYTES`     | 256 MiB   | The wordlist of `jwt crack`               |
| `MAX_JWT_KEY_BYTES`          | 1 MiB     | The key file of `jwt confuse`             |

## Hash generation and identification

`hash::run` takes the input of any variant, checks it against
`MAX_HASH_BYTES`, and then calls `md5_hash`, `sha1_hash`, `sha256_hash`, or
`sha512_hash`. Each one feeds the UTF-8 bytes of the text to the hasher of its
crate and returns the digest as lowercase hex. `hash all` prints the four
digests on labeled lines.

`hashid::identify` trims the text before it measures it, so white space
around a hash never counts toward `MAX_HASHID_LEN`.
`identify_trims_before_length_check` pins that an MD5 hash with 4096 spaces
in front of it is still identified. A longer text gives an empty list, and
`hashid::run` refuses it with an error. The rules below run in this order,
and each rule that holds appends its names to the list.

| Rule                                            | Names                                       |
| ----------------------------------------------- | ------------------------------------------- |
| 32 hex digits                                   | MD5, MD4, MD2, NTLM                         |
| 40 hex digits                                   | SHA-1, RIPEMD-160                           |
| 56 hex digits                                   | SHA-224                                     |
| 64 hex digits                                   | SHA-256, RIPEMD-256, Snefru-256, GOST R 34.11-94 |
| 96 hex digits                                   | SHA-384                                     |
| 128 hex digits                                  | SHA-512, Whirlpool, SHA-512/256             |
| Starts with `$2a$`, `$2b$`, `$2y$`, or `$2x$`   | bcrypt                                      |
| Starts with `$argon2`                           | Argon2                                      |
| Starts with `$1$`, `$5$`, or `$6$`              | MD5, SHA-256, or SHA-512 Crypt (Unix)       |
| Base64 characters, not all hex, 24, 28, 44, 88  | MD5, SHA-1, SHA-256, or SHA-512 (Base64)    |
| 16 hex digits                                   | MySQL (old)                                 |
| 41 characters that start with `*`               | MySQL 5.x                                   |

## HMAC

`hmac::hmac` is one public generic function over `hc_digest::Digest`, which
`hc-zip` also calls for the authentication code of WinZip AES. A key longer than
the block is replaced by its digest, the key is padded with zeros to the
block, and the tag is `H((key ^ 0x5c) || H((key ^ 0x36) || message))`. The
block is 64 bytes for MD5, SHA-1, and SHA-256, and 128 bytes for SHA-512.
`crates/crypto/hash/tests/hmac_test.rs` pins the vectors of RFC 2104, RFC
2202, and RFC 4231, and a 131-byte key that must be hashed first.

A `verify-*` subcommand computes the tag again and compares it with the tag
the user gave. `verify_with` answers `false` for a tag longer than
`MAX_HMAC_TAG_HEX_LEN`, 128 hex digits, which is the length of a SHA-512 tag,
before it decodes anything, and for a tag that is not hex. Neither case is an
error, so the command prints `mismatch`. `ct_eq` is public. It returns `false`
when the lengths differ and otherwise ORs the XOR of every byte pair into one
byte, then passes that byte through `std::hint::black_box`, the same shape as
the tag compare of `hc-noise` and `hc-tls-provider`. `hc-zip` uses it for the
WinZip AES authentication code, and `jwt` uses it for HS* verification. `==`
on slices or on hex strings stops at the first difference.

## CRC-32

`checksum` of `hc-crc32`, in `crates/search/crc32`, is a slice-by-8 CRC-32 of
the reflected polynomial `0xEDB8_8320`. The crate has no dependencies, and
`hc-internal` re-exports it as `hc_internal::crc32`. `TABLES` holds eight
tables of 256 entries that a `const fn` builds at compile time. Table 0 is the byte table, and table k
extends table k - 1 by one more byte shift, so `fold8` folds eight bytes with
eight lookups. The register starts at `0xFFFF_FFFF`. Each 16 KiB block goes
through `fold_lanes`, which splits it into four lanes of 4 KiB and folds
them with `fold8` side by side from registers of zero, the first one from
the running CRC, so the four chains of lookups overlap in the processor.
`multiply` multiplies two values modulo the polynomial, and `SHIFTS`, built
at compile time by squaring, holds x to the power of 8 times the bytes that
follow each lane, so the CRC of the block is the XOR of each lane times its
shift. The rest goes through `fold8` in eight-byte chunks, a remaining
four-byte word goes through tables 0 to 3, the last bytes go through
`fold1`, and the result is inverted. On 15 MB, the lanes take the time
from 10.6 ms to 2.9 ms. `fold_byte` is public, so the ZipCrypto keys of
`hc-zip` fold their bytes with the same table. `src/tests.rs` of the crate
compares `checksum` with `fold_byte` over every length up to 64 bytes and over
lengths around one, two, and three blocks.

`hc_hash::crc32` re-exports `checksum` as `compute_bytes`. Its `compute` formats
the checksum as 8 lowercase hex digits, and `test_known_vector` pins `cbf43926`
for `123456789`.

`crc32 verify` lowercases the checksum and compares it as text with those 8
digits, so a checksum written without its leading zeros never matches.

## CRC-32 forgery

`crc32_forge` finds the four bytes that, appended to some data, give the
whole a chosen CRC-32. It solves for them directly instead of searching.

```mermaid
flowchart TD
    hex["Data as hex"] --> bound["bounded_crc32_hex: trim, at most 2 x MAX_CRC32_FORGE_BYTES characters"]
    bound --> fold["crc32_internal_from_hex: HEX_NIBBLE, 16 characters per fold_chunk8"]
    fold --> state["Register after the data, not inverted"]
    target["Target, at most 8 hex digits"] --> tstate["Target ^ 0xFFFF_FFFF"]
    tstate --> rev["Four reverse steps through INV_TABLE"]
    rev --> base0["base0"]
    state --> delta["delta = register ^ base0"]
    base0 --> delta
    delta --> bytes["Byte i = byte i of delta ^ index i"]
```

One step of the CRC is `state' = (state >> 8) ^ table[(state ^ byte) & 0xFF]`.
`CRC32_TABLE` holds `fold_byte` of each byte from a register of zero, and
`INV_TABLE` maps the top byte of every entry of `CRC32_TABLE` back to the
index of the entry, so the top byte of a state names the table index that
produced it. `forge_from_internal_state` walks four steps back from the
target state. At each step the index is `INV_TABLE[state >> 24]` and the
earlier state is `(state ^ table[index]) << 8` with an unknown low byte. That
low byte only touches bits 0 to 7, so it never changes the index of the next
step back, as the comments of the function explain. After four steps, the
register after the data must equal `base0` with the four unknown bytes XORed
in, so `delta` holds them, and each appended byte is a byte of `delta` XORed
with the table index of its step.

The data arrives as hex and is never decoded into a buffer.
`crc32_internal_from_hex` turns 16 hex characters into 8 bytes with the
`HEX_NIBBLE` table and folds them with `fold_chunk8` of `hc-crc32`, which uses
its slice-by-8 tables, and folds the rest with `fold_byte`. An
odd length or a character outside `0-9a-fA-F` is refused as
`Invalid hex input`, and `crc32_hex_error` decodes the text with the `hex`
crate once more only to attach its error as the cause.
`forge_crc32_hex_matches_byte_forge_across_remainders` checks for every
length from 0 to 24 bytes that the hex path gives the same bytes as
`forge_crc32` on raw bytes and that the forged data has the target CRC, and
`forge_crc32_hex_accepts_uppercase` pins `7fd9a5c6` for `deadbeef` and the
target `cafebabe`.

`crc32-forge verify` decodes the suffix into a vector with
`decode_crc32_hex_with_limit`, folds it into the register of the data one
byte at a time with `fold_byte`, and compares the result with the
target. It appends every byte of the suffix, whatever its length.

## SHA-256 length extension

`hash_ext::sha256_extend` takes `SHA-256(secret || message)`, the length of
`secret || message`, and the data to append, and returns the hash of
`secret || message || padding || append` without the secret.

```mermaid
flowchart LR
    h["Hash, 64 hex digits"] --> words["Eight big-endian u32 words"]
    len["Original length"] --> glue["sha256_padding"]
    glue --> total["Original length + glue + append, checked"]
    app["Append"] --> buf["Append + sha256_finish_padding"]
    total --> buf
    words --> comp["compress256 over the blocks of the buffer"]
    buf --> comp
    comp --> newh["New hash"]
    glue --> suffix["Forged suffix = glue + append"]
    app --> suffix
```

A SHA-256 hash is the chaining state after the last block, so loading its 32
bytes as eight big-endian words lets the compression go on from where the
original message ended. `sha256_padding` rebuilds the padding that SHA-256
put after `secret || message`: `0x80`, zeros, and the bit length as a 64-bit
big-endian number, up to a multiple of 64 bytes. The appended data then gets
the padding of the whole extended message from `sha256_finish_padding`, and
`hc_digest::sha256::compress256` runs over those blocks. The forged suffix
is the glue padding followed by the appended data, which is what the user
sends after the original message.

Every length sum goes through `checked_add` and every bit length through
`checked_mul`, so a length that would not fit the 64-bit length field of
SHA-256 is an error. `extend_rejects_bit_length_overflow` and
`extend_rejects_padded_length_overflow` in
`crates/crypto/hash/tests/hash_ext_test.rs` pin both cases. The helper
`verify_extension` of that file hashes `secret || message || suffix`
directly and requires the same hash, a suffix that starts with `0x80`, and a
suffix that ends with the appended data.

## JWT

```mermaid
flowchart TD
    token["Token"] --> split["split_jwt: trim, MAX_JWT_LEN, splitn(4, '.')"]
    split --> decode["decode: base64url without padding, UTF-8 header and payload"]
    decode --> show["decode and analyze print through display_jwt_text"]
    decode --> alg["extract_algorithm reads alg with ninjson"]
    alg --> vul["find_vulnerabilities"]
    alg --> crack["crack: HS256, HS384, or HS512 only"]
    crack --> words["Wordlist through read_jwt_bytes_with_limit, chunks of 64 KiB cut at newlines"]
    words --> mac["HmacCheck and hmac::ct_eq for each line, or crack_lanes for eight lines"]
    decode --> none["forge_none: payload kept, alg none, empty signature"]
    decode --> confuse["forge_alg_confusion: alg replaced, HMAC with the key file"]
```

`split_jwt` trims the token, refuses one longer than `MAX_JWT_LEN`, and
splits it with `splitn(4, '.')`, so a token packed with dots yields at most
four slices. It accepts exactly three parts.
`decode_rejects_dot_bomb_without_scanning_all_segments` pins that 65536 dots
are refused within 100 ms. `decode` reads each part as base64url without
padding, requires the header and the payload to be UTF-8, and turns the
signature into hex. It keeps control characters as they are, and
`decode_keeps_raw_control_characters_in_payload` pins that.

`decode` and `analyze` print the header and the payload through
`display_jwt_text`. It writes newline, tab, and carriage return as `\n`,
`\t`, and `\r`, and every other control character as `U+` and four hex
digits, so a hostile payload cannot move the cursor or recolor the terminal.
`jwt_decode_cli_escapes_control_characters_in_payload` in
`crates/app/happy-cracking/tests/jwt_test.rs` runs the binary and requires
no raw carriage return or escape byte in its output.

`extract_algorithm` parses the header as JSON and reads `alg`, and gives
`unknown` when the header is not JSON or has no string `alg`. Reading the key
from parsed JSON keeps a value such as
`"comment": "fake \"alg\": \"HS256\""` from being taken for the algorithm,
which `extract_algorithm_security_cases` pins. `find_vulnerabilities`
returns one warning for each finding below, or the single warning
`Invalid JSON header - parsing failed`.

| Header finding                   | What the warning says                          |
| -------------------------------- | ---------------------------------------------- |
| `alg` is `none` in any case      | Signature verification is disabled             |
| `alg` is HS256, HS384, or HS512  | Check for algorithm confusion, RS256 to HS256  |
| `jku` present                    | Possible SSRF or key injection                 |
| `x5u` present                    | Possible SSRF or key injection                 |
| `kid` present                    | Check for SQL injection or path traversal      |
| `jwk` present                    | Possible key self-signing attack               |

`crack_hmac_secret` uppercases the algorithm and accepts only HS256, HS384,
and HS512. It signs the first two parts of the token exactly as they appear
in it, so no re-encoding changes the signing input. The wordlist comes from
`read_jwt_bytes_with_limit`, which reads through `take(max + 1)`, so even a
file without an end stops one byte past `MAX_JWT_WORDLIST_BYTES`.
`read_jwt_bytes_with_limit_bounds_device_without_eof` pins that with
`/dev/zero`. `crack_hmac_secret` cuts the bytes into chunks of
`WORDLIST_CHUNK`, 64 KiB, and `line_start` moves each cut to the start of
the next line, so every line belongs to exactly one chunk. `find_map_any` of
`hc-par` runs over the chunks, as [parallel.md](parallel.md) describes. A chunk splits its bytes at newlines, strips a
trailing carriage return, skips an empty line, and checks each secret with
one `HmacCheck` of the digest of the algorithm. `HmacCheck` keeps the inner
padded key followed by the signing input, and the outer padded key followed
by room for the inner digest, in two buffers that it reuses for every
secret. `HmacCheck::matches` writes the two padded keys, with a key longer
than the block replaced by its digest, hashes each buffer once with
`Digest::digest`, and compares the MAC with `hmac::ct_eq`. When
`Digest::batched` of the digest is `true`, which it is on a CPU where the
SHA compression has no fast path, as [digests.md](digests.md) describes,
`crack_lanes` takes the secrets eight at a time instead. It keeps one
`HmacCheck` for each lane, writes the padded keys of the eight secrets with
`HmacCheck::key`, hashes the eight inner buffers with one call of
`Digest::digest_lanes` and the eight outer buffers with another, and
returns the first secret of the group whose MAC matches. A last group of
fewer secrets fills its other lanes with its first secret and never reports
them. The unit tests of `jwt.rs` call `crack_lanes` for HS256, HS384, and
HS512, with a secret longer than a block and with a secret in the last
group.
`find_map_any` returns the secret of any matching line. `HmacCheck` and
`hs_mac` use a block of 64 bytes for HS256 and 128 bytes for HS384 and
HS512. `jwt.rs` carries its own `hmac_digest`, which follows the same
construction as `hmac::hmac`.

`forge_none` refuses a payload longer than `MAX_JWT_LEN` before it parses it,
requires it to be JSON, and joins the base64url of the fixed header
`{"alg":"none","typ":"JWT"}`, the base64url of the payload, and an empty
signature, so the token ends with a dot. `forge_none_rejects_oversized_payload`
pins the 100 ms bound of the length check.

`forge_alg_confusion` is what the help of `jwt confuse` calls an
algorithm-confusion forge, which re-signs an RS* token as HS256 with a
public key file as the HMAC secret. It decodes the token,
uppercases the requested algorithm and accepts only HS256, HS384, and HS512,
parses the header with `ninjson::parse`, replaces `alg` with `Value::set`,
writes the header again with `ninjson::to_string`, which orders its fields
by key, and signs the base64url of the new header and of the decoded payload
with the bytes of the key file. It does not check the algorithm of the
original token. `Value::set` turns a `null` header into an object that holds
only `alg`, and returns `false` for a header that is JSON but neither an
object nor `null`, which `forge_alg_confusion` refuses with
`JWT header is not a JSON object`.

`verify_hs` and `crack_hmac_secret_list` are library functions that no
command calls. `crack_hmac_secret_list` splits its list into chunks of
`SECRET_CHUNK`, 1,024 secrets, and checks them the same way. `crates/crypto/hash/tests/jwt_attack_test.rs` uses them to
check the cracker and the confusion forge against a token signed with the
secret `secret`.
