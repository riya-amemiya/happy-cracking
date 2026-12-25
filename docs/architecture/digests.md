# Message digests

`hc-digest`, in `crates/crypto/digest`, puts MD4, MD5, SHA-1, SHA-256,
SHA-384, and SHA-512 behind one `Digest` trait. MD4 and MD5 are written in
the crate without `unsafe`. SHA-1, SHA-256, SHA-384, and SHA-512 keep their
state and padding in the crate and call the public compression functions of
the `sha1` and `sha2` crates, `sha1::block_api::compress`,
`sha2::block_api::compress256`, and `sha2::block_api::compress512`. Those
check the CPU at run time through `cpufeatures` and compress with its SHA
instructions when it has them, or with AVX2 for SHA-512 on x86-64. `hc-hash` takes the digests of `hash`,
`hmac`, and `jwt` from the crate, and the SHA-256 compression function of
`hash_ext`, `hc-crack` takes the digests of `hashcrack`, and `hc-zip` takes
`sha1::INIT`, `sha1::compress`, and `sha1::compress_lanes`, the public start
state and compression functions of SHA-1, for its PBKDF2-HMAC-SHA1, and
`Sha1` for its HMAC. `hc-encoding`
is its dev-dependency for the hex of the test vectors.

## The Digest trait

`Digest` has `new`, `update`, `finalize`, `digest`, `digest_lanes`, and
`batched`, with the constants `OUTPUT_SIZE` and `BLOCK_SIZE` and an `Output`
array. `digest_lanes` takes `LANES`, 8, messages and returns their digests
in the same order. Its default calls `digest` once for each message, and
every type of the crate replaces it. `batched` tells whether `digest_lanes`
computes its messages together on the CPU that runs, so that a caller
collects eight messages only when that saves time. It is `true` for MD4 and
MD5, and for a SHA type it is `true` when the compression function of the
`sha1` or `sha2` crate has no fast path on the CPU, as
[Eight lanes](#eight-lanes) describes.

Every type holds its chaining state and a `Buffer` of one block. `update`
fills the buffer, compresses it when it is full, and hands the whole blocks
of the input to the compression function without copying them. `finalize`
pads the bytes left in the buffer. `digest` hashes one slice without a
`Buffer`. `oneshot` compresses the whole blocks of the slice where they are
and pads the tail in a stack array of two blocks, so a short message costs
one compression and no copy of the hash state. The `digest` of the `sha1`
and `sha2` crates goes through the block buffer and the output types of the
`digest` crate instead, and `hashcrack` and `jwt crack` call `digest` once
for each SHA candidate when `batched` is `false`.

```mermaid
flowchart LR
    update["Digest::update"] --> buffer["Buffer::update"]
    buffer --> compress["compress"]
    finalize["Digest::finalize"] --> finish["Buffer::finish"]
    finish --> pad["pad"]
    digest["Digest::digest"] --> oneshot["oneshot"]
    oneshot --> compress
    oneshot --> pad
    pad --> compress
    lanes["Digest::digest_lanes"] --> run["lanes::run"]
    lanes -- "SHA on a CPU with a fast path" --> digest
    run --> batch["oneshot_lanes"]
    run -- "block counts differ" --> digest
    compress -- "MD4 and MD5" --> single["lanes::single"]
    compress -- "SHA" --> blockapi["block_api of sha1 and sha2"]
    single --> rounds["rounds"]
    batch -- "MD4 and MD5" --> rounds
    batch -- "SHA-1" --> sha1["sha1::compress_lanes"]
    batch -- "SHA-256, SHA-384, SHA-512" --> sha2["lanes::sha2"]
```

## Eight lanes

`digest_lanes` of MD4 and MD5 runs `lanes::run`. It keeps the state as an
array of eight words for each word of the hash state, loads the message words
of every lane, and passes them to `rounds`, whose loop over the lanes has no
branch that depends on the lane. The release profile links with fat LTO, and
there the compiler turns that loop into vector instructions. `oneshot_lanes` pads each
message and hands block `i` of every lane to the rounds together, which needs
every message to take the same number of blocks. When the counts differ,
`lanes::run` returns `None`, and `digest_lanes` calls `digest` for each
message instead. Messages shorter than 56 bytes take one block each, so a
batch of such candidates runs as one.

`compress` of MD4 and MD5, which `update`, `finalize`, and `digest` call,
runs the same `rounds` with one lane through `lanes::single`, so streaming,
one-shot, and eight-lane hashing share one round function.

The SHA types have rounds of their own for eight lanes, in safe Rust, beside
the compression functions of the `sha1` and `sha2` crates, which stay the
only path of `update`, `finalize`, and `digest`. `sha1::compress_lanes` runs
the 80 steps of SHA-1 and `lanes::sha2` the rounds of SHA-256 and of
SHA-512, generic over the word through the `Word` trait, with the round
constants and the rotations of `Shifts` as arguments. Both keep each working
variable as an array of eight words and write every step as a `from_fn` over
the lanes, a loop of eight independent words that the compiler turns into
vector instructions, and both keep the message schedule in a ring of 16
arrays.

| Type | `batched` is `false`, and `digest_lanes` calls `digest`, when |
| ---- | -------------------------------------------------------------- |
| `Sha1`, `Sha256` | x86 and x86-64 with the `sha` and `sse4.1` features, aarch64 with `sha2` |
| `Sha384`, `Sha512` | x86 and x86-64 with `avx2`, aarch64 with `sha3` |

`lanes::native_sha` and `lanes::native_sha512` read those features with
`is_x86_feature_detected` and `is_aarch64_feature_detected` of the standard
library, the features by which the `sha1` and `sha2` crates choose their
fast paths, of which SSE4.1 implies the SSE2 and SSSE3 that `sha1` also
asks for. There `digest_lanes` leaves each message to those paths, and on
every other target `batched` is `true`.

## Padding

`pad` writes the tail, the byte `0x80`, zeros, and the length of the message
in bits into one block, or into two when the tail leaves no room for the
`0x80` byte and the length field. MD4 and MD5 write the length as 64
little-endian bits, SHA-1 and SHA-256 as 64 big-endian bits, and SHA-384
and SHA-512 as 128 big-endian bits in blocks of 128 bytes. The SHA types
write their state out as big-endian words, and SHA-384 keeps the first 48
bytes of the 64.

## Rounds

The rounds of MD4 and MD5 are straight-line code, so every index into the
state and into the message is a constant and the working variables stay in
registers. Each step is one line with its message word, its constant, and
its rotation.

`sha256::compress256` is public because `hash_ext` continues SHA-256 from a
known hash, and it calls `compress256` of `sha2::block_api`.

## Tests

`crates/crypto/digest/tests` holds one file for MD4, MD5, SHA-1, and SHA-256
each, and `sha512_test.rs` for SHA-384 and SHA-512. Each hash is checked on
the empty input, `abc`, the 448-bit message that pads into a second block,
the 896-bit message, and a million `a`, a digest of the digests of every
prefix of a 300-byte pattern, which covers every tail length of the one-shot
path, an `update` in two parts at every split of that pattern against
`digest`, and a clone that continues from the same state. `digest_lanes` is
compared with `digest` for eight messages of every length up to 300 bytes,
for eight different lengths that take the same number of blocks, and for
eight lengths whose block counts differ, which takes the fallback. The unit
tests of `sha1.rs`, `sha256.rs`, and `sha512.rs` make the same three
comparisons on `wide`, the eight-lane path that `digest_lanes` takes when
`batched` is `true`, so the rounds are tested on a CPU that does not use
them, and `sha1.rs` compares `compress_lanes` with `compress` on eight
blocks.
`sha256_test.rs` also runs `compress256` from a known state.
