# Symmetric ciphers

`hc-symmetric` in `crates/crypto/symmetric` holds seven modules:
`aes_cipher`, `des_cipher`, `rc4`, `otp`, `xor`, `bitrot`, and `padding`.
`ClassicCipherCommands` in `crates/app/happy-cracking/src/main.rs` runs the
`aes`, `des`, `rc4`, `otp`, and `xor` commands on them, and
`UtilitiesCommands` runs `bitrot` and `padding`. The user guide of `aes`,
`des`, `rc4`, `otp`, and `xor` is the
[classic ciphers guide](../readme/classic-ciphers.md), next to the other
commands of `ClassicCipherCommands`, whose design
[Classic ciphers](classic-ciphers.md) explains.

The block function of AES-128 comes from `hc-aes`. DES and Triple-DES,
the ECB and CBC modes, RC4, the one-time pad, XOR and its
attacks, bit rotation, and padding are written in the crate. It depends on
`hc-encoding` for hex, and has no `unsafe` code.

## Hex arguments

Every command of the crate takes its data as hex on the command line, except
the input and the key of `rc4 cipher-ascii`, the plaintext of
`otp encrypt`, the length of `otp generate`, the key of `xor cipher --ascii`,
and the crib of `xor crib`.
Each module bounds the hex text before it decodes it. Its `bounded_*_hex`
function, or the start of its `decode_*_hex_with_limit`, trims the text,
lowers the limit it is given to the constant of the module, and refuses a
text longer than twice that many bytes with
`Input exceeds maximum size of N bytes to prevent Denial of Service`, so an
oversized argument is refused before any buffer of its decoded size exists.

```mermaid
flowchart LR
    arg["Hex argument"] --> trim["trim"]
    trim --> len{"Longer than twice the limit"}
    len -- yes --> dos["Input exceeds maximum size of N bytes to prevent Denial of Service"]
    len -- no --> dec["hc_encoding::hex::decode_hex_with_limit"]
    dec -- ok --> bytes["Bytes"]
    dec -- error --> again["hex::decode of the same text, in aes_cipher, otp, xor, and padding"]
    again --> fail["Failed to decode hex input, with the error of the hex crate as cause"]
```

`hc_encoding::hex::decode_hex_with_limit` reports a bad text only as
`Failed to decode hex`, so `aes_cipher`, `otp`, `xor`, and `padding` decode a
text it refuses again with `hex::decode` and attach the error of that crate
as the cause of their own message. `bitrot` adds its message as context to
the error of `decode_hex_with_limit`, and `des_cipher` decodes with
`hex::decode` alone.

| Module | Limit | Decoder | Message for bad hex |
| --- | --- | --- | --- |
| `aes_cipher` | `MAX_AES_BYTES`, 16777216 bytes; 16 bytes for the key and the IV | `hc_encoding::hex` | `Failed to decode hex input` |
| `des_cipher` | `MAX_DES_BYTES`, 16777216 bytes; 8 or 24 bytes for the key | `hex::decode` | `Failed to decode hex input` |
| `rc4` | `MAX_RC4_BYTES`, 16777216 bytes | Nibbles read in the keystream loop of `rc4_hex_with_limit`, and `hex::decode` for the key | `Failed to decode hex input` |
| `otp` | `MAX_OTP_BYTES`, 16777216 bytes | `hc_encoding::hex` | `Failed to decode hex input` |
| `xor` | `MAX_XOR_BYTES`, 16777216 bytes; `MAX_BRUTEFORCE_BYTES`, 32768 bytes, for `bruteforce` | `hc_encoding::hex` | `Failed to decode input hex` |
| `bitrot` | `MAX_BITROT_BYTES`, 16777216 bytes | `hc_encoding::hex` | `Failed to decode hex input` |
| `padding` | `MAX_PADDING_BYTES`, 16777216 bytes | `hc_encoding::hex` | `Failed to decode input hex` |

The hex output of `otp`, `xor cipher`, `bitrot`, and `padding` comes from
`hc_encoding::hex::encode_bytes`, that of `aes_cipher` from
`hc_encoding::hex::encode_to_slice`, that of `des_cipher`,
`rc4 cipher-ascii`, the key and plaintext lines of `xor crack`, and the key
fragments of `xor crib` from `hex::encode`, and that of `rc4 cipher` from the
table `HEX_OUT` of `rc4`. All three write lowercase digits.

## AES-128

`aes_cipher` runs the modes itself on `TableAes` and `HybridAes` of
`hc-aes`. `require_aes_block_hex` refuses an empty input with
`Input must not be empty`, a text of odd length as bad hex, and a byte count
that is not a multiple of 16 with
`Input length must be a multiple of 16 bytes, got N bytes`, all from the
length of the text before it is decoded. `decode_text` then decodes the text
with `decode_to_slice` into the front of the buffer that holds it, so no
second buffer holds the data, and reports a bad digit through `invalid_digit`
with its position in the whole text. `pieces` cuts the data into 16 bytes,
which are decoded from a copy of their hex on the stack, then pieces that
double up to 4096 bytes, then pieces of 4096 bytes, so each piece is written
over hex that earlier pieces have already read.

- ECB encryption runs on `TableAes`, four blocks side by side, when there are
  fewer than `ENCRYPT_HYBRID_BLOCKS`, 1024 blocks on x86_64 and 2048
  elsewhere, and on `HybridAes` from there. ECB decryption switches at
  `DECRYPT_HYBRID_BLOCKS`, 2048 blocks. Below these counts, building the
  bitsliced round keys and running the bitsliced code for the first time in a
  process take longer than the pairs of `HybridAes` save. At 1024 blocks, the
  pairs encrypted faster than `TableAes` on the AMD EPYC 7763 and 9V74 runners
  of CI and slower on Apple M1, and decrypted slower on the 9V74. The count is
  that of the whole input, so every piece of a long input runs on the same
  type.
- CBC encryption XORs each plaintext block with the previous ciphertext
  block, the IV for the first, before it encrypts it, so each block waits for
  the one before and `TableAes::cbc_encrypt_blocks` runs them one at a time.
  CBC decryption copies up to `CBC_DECRYPT_BLOCKS`, 160 ciphertext blocks,
  aside on the stack, decrypts them together with the type that ECB
  decryption would use, and XORs each with the ciphertext block before it.
- `ecb_detect` cuts the decoded bytes into blocks of 16, the last one possibly
  shorter, subtracts the number of distinct blocks, which a `HashSet`
  collects, from the number of blocks, and reports ECB when the difference is
  above 0. Input shorter than 16 bytes is never reported.

`run` writes through the lock of standard output. Fewer than 32 KiB of data
are encrypted whole, encoded in place from the back, and written with the
newline in one `write_vectored`. More data are encrypted in pieces, a first
piece of 16 KiB below 48 KiB of data and otherwise of half the data, at most
32 KiB and in whole blocks, and then pieces of 16 KiB. Each piece is encoded
into the back half of the buffer, which the hex text no longer needs, and
written before the next piece is encrypted, the last one together with the
newline. Pieces of 16 KiB finished sooner on the runners of
CI than pieces of 4, 8, or 32 KiB and than one write of the whole text. The
public functions
`ecb_encrypt`, `ecb_decrypt`, `cbc_encrypt`, and `cbc_decrypt` go through
`crypt_aes_blocks`, which encodes the whole result in place and returns it as
a `String`.

`parse_key` and `parse_iv` decode with a limit of 16 bytes, so a key or an IV
longer than 32 hex characters is refused as Denial of Service, as
`ecb_encrypt_rejects_oversized_key_hex` and
`cbc_encrypt_rejects_oversized_iv_hex` require, and a shorter one with
`AES-128 key must be exactly 16 bytes (32 hex chars), got N bytes` or
`IV must be exactly 16 bytes (32 hex chars), got N bytes`. No mode adds or
removes padding. `test_ecb_known_vector` pins the NIST vector
`6bc1bee22e409f96e93d7e117393172a` under the key
`2b7e151628aed2a6abf7158809cf4f3c` to `3ad77bb40d7a3660a89ecaf32466ef97`.

## DES and Triple-DES

`des_cipher` runs `Des` and `TripleDes` of the private `des` module in ECB, 8
bytes at a time, and decodes and encodes hex with `hc_encoding::hex`.
`decode_des_hex_with_limit` decodes the key with a limit of 8 or 24 bytes, so
a longer key text is refused as Denial of Service, and a shorter key with
`DES key must be exactly 8 bytes (16 hex chars), got N bytes` or
`Triple-DES key must be exactly 24 bytes (48 hex chars), got N bytes`.
`parse_des_blocks` refuses an empty input and a byte count that is not a
multiple of 8.

`des` builds its tables at compile time from the tables of FIPS 46-3. `SP`
joins each S-box with the permutation P: for an S-box and a 6-bit input it
holds the 4 output bits moved to their places by P, rotated left by 1 bit.
`Des::new` runs PC-1 through 8 tables of 256 entries, one for each key byte,
rotates the two 28-bit halves by the shifts of the 16 rounds, and runs PC-2
through 7 such tables. Each subkey is stored as two 32-bit words: the
6-bit groups of S-boxes 1, 3, 5, and 7 in the high word and those of 2, 4, 6,
and 8 in the low word, one group in the low 6 bits of each byte.

```mermaid
flowchart TD
    block["8 bytes, big-endian u64"] --> first["first: IP with 5 bit exchanges, both halves rotated left by 1"]
    first --> rounds["forward or backward: 16 rounds, 2 per step"]
    rounds --> feistel["feistel: right rotated right by 4 XOR high key word, right XOR low key word, 8 SP lookups"]
    feistel --> rounds
    rounds --> swap["halves swapped"]
    swap --> last["last: rotations undone, FP with the exchanges in reverse"]
    last --> out["8 bytes"]
```

The halves stay rotated left by 1 bit through the rounds, so the expansion E
needs no work: the bytes of the right half rotated right by 4 hold the 6-bit
inputs of S-boxes 1, 3, 5, and 7, and the bytes of the right half hold those
of S-boxes 2, 4, 6, and 8. `decrypt` runs the subkeys in reverse. `TripleDes`
holds three `Des` and runs encrypt, decrypt, and encrypt for EDE3 encryption,
and the reverse for decryption, without FP and IP between the three, which
cancel each other.

## RC4

`ksa` builds the state of 256 bytes from the key, and `rc4` and
`rc4_hex_with_limit` run the generator over it. `rc4_hex_with_limit` reads
each pair of hex digits, XORs it with the next keystream byte, and writes the
byte and its two output digits in the same loop, so the input is never
decoded into a separate buffer first. Every entry point refuses an empty key
with `RC4 key must not be empty`. `cipher_ascii_with_limit` refuses an input
or a key longer than `MAX_RC4_BYTES`. `rc4_sbox` returns the state after
`ksa`, which `print_sbox` prints as 16 rows of 16 bytes.
`test_rc4_known_vector` and `rc4_hex_plaintext_key` pin `Plaintext` under
the key `Key` to `bbf316e8d940af0ad3`.

## One-time pad

`otp::encrypt` XORs the bytes of the text with the first bytes of the hex key
and writes the result as hex. `decrypt` XORs the hex ciphertext with the hex
key and refuses a result that is not UTF-8 with
`Decrypted data is not valid UTF-8`. Both refuse a key shorter than the data
with `Key length (N bytes) must be >= input length (M bytes)` or
`... >= ciphertext length (M bytes)`, decode the whole key, and so refuse bad
hex in key bytes that the data does not reach, as
`test_invalid_hex_in_unused_key_bytes` requires. `otp generate` makes no key.
It prints the number of bytes and hex characters a key needs and a command
that reads them from `/dev/urandom`, and `hex_char_count` refuses a length
whose double overflows `usize`.

## XOR

`xor_hex_with_limit` and `xor_bytes` XOR the data with a key that repeats
over it. A key of one byte takes a loop of its own, and an empty key leaves
the data unchanged. `bruteforce` tries the 256 keys of one byte on at most
`MAX_BRUTEFORCE_BYTES`, 32768 bytes, of input, and with `--printable` it
keeps a key only when `single_byte_xor_is_printable` finds every byte of the
result to be an ASCII graphic character or a space, which it checks without
building the result.

```mermaid
flowchart TD
    input["Decoded ciphertext"] --> fixed{"--key-length given"}
    fixed -- yes --> one["That length, at most the input length"]
    fixed -- no --> short{"Fewer than 4 bytes"}
    short -- yes --> single["Length 1"]
    short -- no --> ham["detect_key_length, lowest normalized Hamming distance first"]
    ham --> top["The first --top lengths, and 1"]
    one --> cols["One column per key byte"]
    single --> cols
    top --> cols
    cols --> best["best_single_byte_key per column, by score_xored"]
    best --> cand["XorCrackCandidate scored by english_score"]
    cand --> sort["Sorted by score, highest first"]
```

`detect_key_length` tries the key lengths from 2 to the smallest of
`max_len`, `MAX_KEY_LENGTH`, 256, and half the input, and returns nothing when
that is below 2. For each length it sums the Hamming distances of neighbouring
blocks over the smaller of the block count minus one and
`KEYLEN_HAMMING_SAMPLE_BYTES / key_len`, at least 4, with
`KEYLEN_HAMMING_SAMPLE_BYTES` at 4096, divides the sum by the pairs and the
key length, and sorts the lengths by that distance, the lowest first.

`crack_repeating_key` splits the ciphertext into one column per key byte and
takes, for each column, the byte that gives the highest `score_xored`. That
score adds the weight of each decrypted byte from `ENGLISH_BYTE_SCORE`, ten
times the share of letters, and eight times the share of spaces.

| Bytes | Weight |
| --- | --- |
| `e t a o i n`, both cases | 1.5 |
| `s h r d l u`, both cases | 1.25 |
| Other letters | 1.0 |
| Space | 1.2 |
| Digits and ``. , ' ! ? - _ { } : / \ @ #`` | 0.3 |
| Other printable ASCII | 0.1 |
| Line feed, carriage return, tab | 0.05 |
| Every other byte | -2.0 |

`crib_drag_with_limit` slides the crib over the ciphertext. At each offset the
key fragment is the ciphertext under the crib XOR the crib, and the window of
up to 8 bytes on each side is decrypted with that fragment repeated. An
offset is kept when at least 60 percent of the window is printable ASCII, a
line feed, or a tab. `run_crib` asks for one hit more than `--limit` so it
can say that hits were left out.

## Bit rotation and padding

`bitrot` rotates each byte for a width of 8, and big-endian words of 2 or 4
bytes for 16 and 32, refusing data whose length the word does not divide.
`rotate_left_32` and `rotate_right_32` take the bit count modulo 32, and the
8 and 16 bit rotations pass it to `rotate_left` and `rotate_right` of `u8`
and `u16`.

`padding::pkcs7_pad` takes a block size from 1 to 255 and always adds from 1
to a whole block of bytes that each hold the pad length. `pkcs7_unpad`
refuses empty data, a length that is not a multiple of the block size, a last
byte of 0 or above the block size, and pad bytes that differ. `zero_pad`
leaves empty data or a block size of 0 alone and refuses a block size above
`MAX_ZERO_PAD_BLOCK_SIZE`, 16777216, which the comment above the constant
gives as the guard against allocating about 4 GB of zeros for a tiny input.
`zero_unpad` removes every trailing zero byte, including those of the data.
The fuzz target `fuzz/fuzz_targets/padding.rs` runs the four functions on up
to 65536 bytes with block sizes from 1 to 255.

## Limits

| Constant | Module | Value | Guards |
| --- | --- | --- | --- |
| `MAX_AES_BYTES` | `aes_cipher` | 16777216 bytes | Input of every `aes` subcommand |
| `MAX_DES_BYTES` | `des_cipher` | 16777216 bytes | Input of every `des` subcommand |
| `MAX_RC4_BYTES` | `rc4` | 16777216 bytes | Input and key of every `rc4` subcommand |
| `MAX_OTP_BYTES` | `otp` | 16777216 bytes | Input and key of `otp` |
| `MAX_XOR_BYTES` | `xor` | 16777216 bytes | Input and key of `cipher`, input of `keylength`, `crack`, and `crib` |
| `MAX_BRUTEFORCE_BYTES` | `xor` | 32768 bytes | Input of `bruteforce` |
| `MAX_KEY_LENGTH` | `xor` | 256 | `--max-len` and `--key-length` |
| `MAX_CRACK_TOP` | `xor` | 32 | `--top` of `crack` |
| `MAX_CRIB_LEN` | `xor` | 256 bytes | `--crib` |
| `MAX_CRIB_HITS` | `xor` | 10000 | `--limit` |
| `MAX_BITROT_BYTES` | `bitrot` | 16777216 bytes | Input of `bitrot` |
| `MAX_PADDING_BYTES` | `padding` | 16777216 bytes | Input of `padding` |
| `MAX_ZERO_PAD_BLOCK_SIZE` | `padding` | 16777216 | `--block-size` of `zero-pad` |

The limit of `xor bruteforce` lives in `run_bruteforce`, so
`single_byte_xor_bruteforce` and `xor cipher` take more, as
`library_bruteforce_accepts_input_beyond_cli_cap` and
`cipher_run_accepts_input_beyond_bruteforce_cap` require.
`bruteforce_run_rejects_excessive_input` requires the refusal of one byte
over `MAX_BRUTEFORCE_BYTES` within 100 ms, before the input is decoded. The
CLI tests in `crates/app/happy-cracking/tests/rc4_test.rs` and `xor_test.rs`
require that `rc4 cipher`, `xor cipher`, `xor bruteforce`, and `xor crack`
print the control characters of a decrypted text escaped by
`display_rc4_text` and `display_xor_text`, such as `\r`, `\n`, and `U+001B`,
and never raw.
