# Noise

`hc-noise`, in `crates/crypto/noise`, implements the
`Noise_XX_25519_ChaChaPoly_BLAKE2s` handshake of the Noise Protocol
Framework and the primitives under it: ChaCha20, Poly1305, the
ChaCha20-Poly1305 AEAD of RFC 8439, BLAKE2s-256, X25519 of RFC 7748, and the
points of Edwards25519. Its `random` module reads random bytes from
`/dev/urandom` and holds two ChaCha20 generators, `Secret` for secrets and
`Rng` for the candidates of a search. The crate has no dependency
and no `unsafe`. `hc-tls-provider` takes its ChaCha20-Poly1305 cipher suites,
its X25519 key exchange, the points of its Ed25519 checks, and its random
bytes from the crate, `hc-crack` takes its random indices from it, and
`hc-internal` re-exports it as `hc_internal::noise`.

```mermaid
flowchart TD
    noise["noise: Handshake, Transport, Keypair"] --> aead["aead"]
    noise --> blake["blake2s"]
    noise --> x25519["x25519"]
    noise --> random["random"]
    aead --> chacha["chacha20"]
    aead --> poly["poly1305"]
    x25519 --> edwards["edwards"]
    x25519 --> field["field"]
    edwards --> field
    tls["hc-tls-provider"] --> aead
    tls --> x25519
    tls --> edwards
    tls --> random
    crack["hc-crack"] --> random
    random --> chacha
    internal["hc-internal::noise"] --> noise
```

## Handshake

`Handshake::new` takes the `Role`, the static `Keypair`, the ephemeral
`Keypair`, and the prologue. The protocol name has 33 bytes, more than the 32
of a hash, so the handshake hash starts as BLAKE2s of the name, the chaining
key starts equal to it, and the prologue is mixed into the hash. XX sends
three messages.

```mermaid
sequenceDiagram
    participant I as Initiator
    participant R as Responder
    I->>R: e, payload
    Note over I,R: 32 bytes and the payload in clear
    R->>I: e, ee, s, es, payload
    Note over I,R: 32 + 48 + payload + 16 bytes
    I->>R: s, se, payload
    Note over I,R: 48 + payload + 16 bytes
```

A token `e` sends the ephemeral public key and mixes it into the hash. A
token of two letters mixes the X25519 result of that pair into the chaining
key through HKDF, which sets a new cipher key and resets its counter to 0. A
token `s` and every payload after the first key are sealed with
ChaCha20-Poly1305 under the handshake hash as additional data, and every
sent or received ciphertext is mixed into the hash. HKDF is HMAC-BLAKE2s
with a block of 64 bytes, the inner pad `0x36`, and the outer pad `0x5c`.
`hmac` overwrites those pads with zeros through `fill(0)` plus `black_box`
after it has hashed them. `hkdf` overwrites its temporary HMAC-BLAKE2s
output the same way after it has derived the two keys. `compose` and
`parse` overwrite the X25519 output of each `ee`, `es`, and `se` mix the
same way after `mix_key`. `into_transport`
splits the chaining key into two keys, of which the initiator sends with
the first and the responder with the second.

`write_message` and `read_message` return `Error::Order` when the role
does not send or receive at this step, and a step that fails with
`Error::Length` or `Error::Decrypt` moves the state to a broken step that
refuses every later call. A message has at most `MESSAGE`, 65535, bytes.

## Transport

`Transport` keeps no counter. `write_message` and `read_message` take the
counter of each message, which the caller sends beside it, and build the
nonce from 4 zero bytes and the counter in little-endian order, as the
`StatelessTransportState` of snow does. The counter `u64::MAX` is reserved
and returns `Error::Nonce`. `remote_static` returns the static key of the
peer and `hash` the handshake hash. `Keypair` and `Transport` overwrite
their secret keys with zeros in `Drop`. A dropped `Handshake` overwrites
its chaining key and cipher key the same way, including after
`into_transport`.

## ChaCha20 and the AEAD

`ChaCha20::stream` computes up to `LANES`, 16, blocks in one loop over the
lanes, each lane the whole block function, and stores word `w` of lane `l`
at `keys[w][l]`. The loop runs `count.min(LANES)` times and sits in its own
`#[inline(never)]` function, and LLVM turns it into vector instructions of
the width that the build enables, 4 lanes with SSE2 and 8 with AVX2 on
x86-64. On aarch64 LLVM leaves that loop scalar, so `stream` there computes
the lanes in groups of `GROUP`, 8, each a loop of exactly `HALF`, 4, lanes
that LLVM turns into NEON instructions. The body of that loop runs the block
function of lane `l` and of lane `l + HALF` with their steps interleaved,
because a group of 4 lanes alone measured no faster than the scalar loop on
Apple silicon: each step of a block waits on the one before it, and the
interleaved second block gives the core a second chain of steps to run in
the meantime. The lanes after the last whole group go through the loop over
the remaining lanes, as before. The rounds are written as
macros, so that the loop body holds the whole block function without
`#[inline(always)]`, which the workspace lints refuse.
`xor` and `apply` work in batches of `BATCH`, 1024 bytes, and XOR the words
of each lane into the blocks of the batch.

`aead` takes the Poly1305 key from the first 32 bytes of block 0 and
encrypts from block 1. `start` overwrites that block with zeros through
`fill(0)` plus `black_box` after `Poly1305::new`. The tag covers the padded
additional data, the padded ciphertext, and both lengths as little-endian
`u64`. `open` and `open_in_place` compare the tag through a masked OR before
they decrypt.

## Poly1305

`Poly1305` keeps the accumulator in three limbs of 44, 44, and 42 bits and
multiplies with `u128` products. It precomputes r, r², r³, and r⁴ and folds
four blocks with one reduction, h = (h + m₁)·r⁴ + m₂·r³ + m₃·r² + m₄·r. When
the build enables AVX2, input of 1024 bytes or more goes first through 16
lanes of five 26-bit limbs, which step by r¹⁶ and which `lanes` keeps in its
own `#[inline(never)]` function so that the loop is vectorized. On aarch64,
where NEON is always there, the lanes take input of 4096 bytes or more,
because at 1024 bytes the 44-bit limbs alone are faster there. The 16 lanes
are folded back into the 44-bit accumulator at the end. On x86-64 without
AVX2 the 26-bit lanes are slower than the 44-bit limbs, so they are not used.

| Build, MB/s of `mac` | 4 KiB, both paths | 4 KiB, 44-bit only | 64 KiB, both paths | 64 KiB, 44-bit only |
| --- | --- | --- | --- | --- |
| x86-64 baseline, SSE2 | 2446 to 2567 | 2808 to 2845 | 2784 to 2808 | 2829 to 2882 |
| x86-64-v3, AVX2 | 3590 to 3677 | 3125 to 3138 | 4515 to 4559 | 3128 to 3192 |
| aarch64, Apple M4 Pro | 8005 to 8488 | 7165 to 7237 | 9581 to 10361 | 7310 to 7482 |

The x86-64 rows come from the 4-core Xeon described below. The aarch64 row
comes from three rounds on an Apple M4 Pro with Rust 1.100.1, where 64 KiB
is 65519 bytes, and the same rounds gave 4966 to 5065 MB/s with both paths
against 6540 to 6805 MB/s with the 44-bit limbs alone at 1 KiB.

## BLAKE2s

`compress` keeps the 16 words of the state as four rows of four words, runs
the column step of a round on whole rows, and rotates rows 1 to 3 by one, two,
and three words for the diagonal step and back. The 10 rounds are unrolled,
so the message word that each lane adds is a constant index.

## Field and curves

`field::Fe` holds an element modulo 2^255 − 19 in five limbs of 51 bits.
`add_lazy` adds without carrying, which a following `mul` or `square`
absorbs, and `sub` adds 16p before it subtracts. `invert` and `pow_p58` use
the addition chain of 2^250 − 1. Every function that the tables need is a
`const fn`.

`edwards::Point` uses extended coordinates (X, Y, Z, T) and one unified
formula for addition and doubling. `decompress` refuses a y that is not
below p, a y without an x on the curve, and x = 0 with the sign bit set.
`mul_base` splits the scalar into 64 signed digits of 4 bits and adds one
entry of `TABLE` for each digit: 32 rows of 8 multiples in the affine form
(y + x, y − x, 2dxy), built by const evaluation at compile time. It adds the
odd digits, doubles four times, and adds the even digits, as ref10 does, and
adds 2^255·B through a masked choice when bit 255 of the scalar is set. Each
entry is chosen by reading all 8 entries of the row and keeping one through
a mask. `mul` computes a table of 8 multiples of any point in the cached form
(y + x, y − x, z, 2dt) and runs 65 signed digits. `comb` and `mul` overwrite
those digits through `fill(0)` plus `black_box` after they have used them.
`mul_base` overwrites its copy of the scalar, with bit 255 cleared, the same
way after `comb`.

`x25519::x25519` clamps the scalar and runs the Montgomery ladder of 255
steps, in which `Fe::swap` swaps through a mask, then overwrites that
clamped copy through `fill(0)` plus `black_box`. `public_key` multiplies the
clamped scalar with `mul_base` and maps the point to u = (Z + Y)/(Z − Y),
which takes about a third of the time of the ladder, and overwrites the
clamped copy the same way. `shared_secret` returns `None` for an all-zero
result.

## Random numbers

`random::fill` reads bytes from `/dev/urandom`, which it opens once and keeps
in a `OnceLock`. `Keypair::generate` draws its secret with it.

`Secret` is a generator for secrets. It holds a key of 32 bytes, which
`Secret::new` reads with `fill` and `Secret::from_key` takes from the caller.
`Secret::fill` computes the ChaCha20 keystream under that key with a nonce
of 0, keeps the first 32 bytes of block 0 as the key of the next call, and
hands out the other 32 bytes of that block and then the blocks from 1 on.
The bytes of a call so come from a key that the generator no longer holds
after the call. A buffer above a mebibyte takes a new key for each
mebibyte, and an empty buffer leaves the key as it is. `Secret::reseed`
reads 32 bytes with `fill` and combines them into the key with XOR.

`random::secret` fills a buffer from the `Secret` of the calling thread. It
creates that `Secret` on the first call of the thread and reseeds it after
every 1024 calls, so it reads `/dev/urandom` once in 1024 calls. The
`SecureRandom` and the key exchange groups of `hc-tls-provider` draw their
bytes with it.

`Rng` is a generator for values that are no secrets, such as the candidates
of a password search. `Rng::new` reads a key of 32 bytes with `fill` on Unix
and builds it from 4 hashes of `std::hash::RandomState` on other systems,
and `Rng::from_key` takes the key from the caller. The generator encrypts
zeros with ChaCha20 under that key, 16 blocks at a time, and hands the
keystream out as little-endian `u64` words through `next_u64` and as bytes
through `fill`. The nonce starts at 0 and counts up when the block counter
wraps. `fork` reads 32 bytes of the stream as the key of a new `Rng`, so
each job of a parallel search owns a generator.

`Below::new(bound)` prepares the draw of indices under `bound`. Its span is
the largest power of `bound` that is at most 2^57, or `bound` itself above
that, and its count is the exponent of that power, at most 64.
`Below::fill` takes one word of the `Rng` for every `count` indices. It
refuses the word when the low 64 bits of the word times the span are under
2^64 modulo the span, which leaves every value under the span equally
likely. It then multiplies the word by `bound` once for each index, each
time taking the high 64 bits of the product as the index and keeping the
low 64 bits as the word of the next index. For a bound up to 2^57 a word is
refused less than once in 128 draws. A bound of 0 counts as 1.

## Speed

The numbers come from one process that ran snow 0.10.3, curve25519-dalek
5.1.0, and blake2 0.11.0 beside this crate, with fat LTO and one codegen unit,
on a 4-core Xeon at 2.1 GHz whose timings vary by about 15%. snow picks AVX2
at run time on x86-64, so its AEAD runs AVX2 in both builds.

| Operation | snow, x86-64 baseline | hc-noise, x86-64 baseline | snow, x86-64-v3 | hc-noise, x86-64-v3 |
| --- | --- | --- | --- | --- |
| Seal 65519 bytes | 1243 MB/s | 792 MB/s | 1354 MB/s | 1531 MB/s |
| Seal 1000 bytes | 395 MB/s | 663 MB/s | 776 MB/s | 1024 MB/s |
| Seal 64 bytes | 41 MB/s | 207 MB/s | 165 MB/s | 194 MB/s |
| Open 65519 bytes | 1264 MB/s | 787 MB/s | 1331 MB/s | 1517 MB/s |
| Open 1000 bytes | 419 MB/s | 676 MB/s | 796 MB/s | 997 MB/s |
| Open 64 bytes | 42 MB/s | 197 MB/s | 174 MB/s | 182 MB/s |

On the baseline build ChaCha20 runs on SSE2 at about 1100 MB/s, which the
16-lane loop reaches and which neither 4, 8, nor 32 lanes beat, against about
1840 MB/s of the AVX2 code of the `chacha20` crate.

| Operation, baseline build | Other crate | hc-noise |
| --- | --- | --- |
| Both sides of the XX handshake | snow, 342 µs | 262 µs |
| X25519 ladder | curve25519-dalek, 44.9 µs | 36.4 µs |
| X25519 public key | curve25519-dalek, 14.0 µs | 13.5 µs |
| BLAKE2s of 96 bytes | blake2, 310 MB/s | 354 MB/s |
| BLAKE2s of 4096 bytes | blake2, 455 MB/s | 493 MB/s |

Against the code that `hc-tls-provider` had before, the 26-bit Poly1305 and
the one-block ChaCha20, the crate is 1.3 to 1.7 times faster for Poly1305
and 1.1 to 2 times faster for ChaCha20 from 64 bytes to 64 KiB, its X25519
ladder about twice as fast, and its X25519 public key about 5 times as fast.

Against `rand` 0.10.5, with which `hc-crack` drew its indices before,
`wordgen random` writes 2,000,000 lines 1.5 to 3.1 times as fast with `Rng`
and `Below`, and `zipcrack random` tries 2,000,000 passwords 1.08 to 1.09
times as fast. `secret` fills 32 bytes in 96 ns, and the `SysRng` of `rand`,
from which `hc-tls-provider` took its bytes before, in 202 ns. 5000 requests
of `httpload`, each on a new TLS connection to a server on the same machine,
take 2.1 to 3.2 s with either.

## Tests

`crates/crypto/noise/tests` holds one file for each module. The vectors come
from RFC 8439 for ChaCha20, Poly1305, and the AEAD, from RFC 7748 for X25519
with its 1 and 1000 iterations, and from RFC 8032 for the public keys of
`edwards`. The long Poly1305 and AEAD inputs, the BLAKE2s digests, and the
derived Ed25519 scalars come from the `cryptography` package and `hashlib`
of Python, and `noise_test.rs` pins the three handshake messages, the
handshake hash, and two transport messages that snow 0.10.3 wrote with the
same keys and payloads. `noise.rs` checks that `wipe_secret` leaves a buffer
of zeros and a BLAKE2s block of 64 bytes, pins the two keys of `hkdf`, and
checks that `mix_key` keeps its chaining and cipher key after the material
is overwritten. `edwards.rs` checks that `wipe_secret` leaves a buffer of
zeros, a recode of 64 digits, and a 32-byte key, and that `comb` keeps its
Montgomery u and `mul_base` keeps its point.
`random_test.rs` compares the bytes and the words of
`Rng` with the keystream of `ChaCha20` under the same key, checks which bytes
`fork` takes, counts how often `Below` draws each index and each pair of
neighbours under a bound of 3, and compares the bytes of `Secret` and the
key of its next call with the blocks of `ChaCha20` under the same key. `hc-encoding` is the dev-dependency that turns
the hex of the vectors into bytes.
