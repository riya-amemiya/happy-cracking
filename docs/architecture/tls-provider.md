# TLS provider

`hc-tls-provider`, in `crates/tools/tls-provider`, holds the cryptography of
the TLS client of `hc-tls` and the certificate checks of `hc-x509`, written
in Rust. It offers AES-GCM and ChaCha20-Poly1305, SHA-256 and SHA-384 states
for the transcript of a handshake, HMAC and HKDF, key shares of X25519,
secp256r1, and secp384r1, 14 signature verification algorithms with the 9 TLS
signature schemes that map to them, and random bytes. The crate implements
AES-GCM, the P-256 and P-384 curves, DER parsing, HMAC, HKDF, and the ECDSA,
Ed25519, and RSA checks itself. It takes ChaCha20-Poly1305, X25519, the
Edwards25519 points, and random bytes from `hc-noise` of the workspace, which
[noise.md](noise.md) describes, the AES block function and its counter
keystream from `hc-aes` of the workspace, which [aes.md](aes.md) describes,
SHA-2 from `sha2`, and big integers from
[digitan](https://github.com/riya-amemiya/digitan). [tls.md](tls.md)
describes how `hc-tls` and `hc-x509` use it.

```mermaid
flowchart TD
    tls["hc-tls"] --> aead["aead::Aead"]
    tls --> hash["hash::Hash"]
    tls --> hmac["hmac::sign, hkdf_extract, hkdf_expand"]
    tls --> kx["kx::Group and KeyShare"]
    tls --> scheme["verify::Scheme"]
    tls --> random["random::fill"]
    x509["hc-x509"] --> alg["verify::Algorithm"]
    scheme --> alg
    aead --> gcm["gcm::AesGcm"]
    aead --> chacha["hc_noise::aead"]
    gcm --> hcaes["hc_aes::Aes and Keystream"]
    gcm --> ghash["ghash::Key and Tables"]
    hash --> sha2["sha2"]
    hmac --> sha2
    kx --> x25519["hc_noise::x25519"]
    kx --> nist["nist, P-256 and P-384"]
    kx --> random
    alg --> ecdsa["ecdsa"]
    alg --> ed["ed25519"]
    alg --> rsa["rsa"]
    ecdsa --> nist
    ed --> edwards["hc_noise::edwards"]
    ecdsa --> der["der::Reader"]
    rsa --> der
    random --> secret["hc_noise::random::secret"]
```

## AEAD

`aead::Aead` has the variants `AesGcm(Box<gcm::AesGcm>)` and
`ChaCha20Poly1305([u8; 32])`. `Aead::aes_gcm` accepts keys of 16 or 32 bytes
and `Aead::chacha20_poly1305` keys of 32 bytes, and both return `None` for any
other length. `seal` encrypts in place and returns the tag of `TAG_LEN`, 16
bytes. `open` leaves a refused buffer holding the ciphertext, and refuses a
tag of any length other than `TAG_LEN`. `open_appended` splits the tag off
the end of the buffer and returns `AeadError` when the buffer is shorter than
`TAG_LEN`.

`gcm::AesGcm` holds an `Aes` of `hc-aes`, the hash key in a
`OnceLock<ghash::Key>`, the GHASH tables in a `OnceLock<ghash::Tables>`, and
the number of text bytes that the key has hashed. A counter block is the
12-byte nonce followed by a big-endian 32-bit counter. The keystream starts at
counter 2. The tag is GHASH over the zero-padded additional data, the
zero-padded ciphertext, and a block with both lengths in bits, XORed with the
encryption of counter block 1, and the hash key `H` is the encryption of a
zero block.

- A record with at most 16 bytes of additional data and 96 bytes of text, as
  the handshake messages and alerts of TLS 1.3 are, encrypts counter blocks 1
  to 7 and a zero block in one call of `encrypt_blocks`, so the first such
  record of a key gets `H` from the same pass.
- A longer record takes its keystream from `Keystream::fill`, first counters
  1 to 127, which hold the tag mask and the first 2016 bytes, and then runs
  of 128 counters, 2048 bytes each, which are the 128-block passes of
  `hc-aes`. `seal` encrypts each piece and hashes it while it is still in the
  cache, and `open` hashes each piece and then decrypts it. When the tag does
  not match, `open` runs the keystream over the buffer once more, so the
  buffer holds the ciphertext again before `AeadError` returns.

`ghash::Power` multiplies by one power of `H` in GF(2^128) without lookup
tables. It splits the operand and the power into their 64-bit halves and the
XOR of the halves, three products of Karatsuba, and builds each 64-bit
carry-less product from 16 integer multiplications of the bits spaced four
apart. The power leaves out its lowest four bits in those multiplications, so
at most 15 one bits meet in a sum and no carry reaches the next bit of the
same class, and the four bits come back as masked XORs. The products of a
group of blocks add up unreduced in `Sums`, and `finish` reduces them once
per group. A message of fewer than 16 blocks is hashed with `H` alone, one
block per group. From 16 blocks on, `Key` builds `H^4` to `H` once by
`ladder` and hashes groups of four blocks, the first group shortened so that
the length block meets `H`.

After a key has hashed 32 KiB of text, `AesGcm` builds `Tables` once: for
each of the powers `H^ROWS` to `H`, with `ROWS` 16 on aarch64 and 8 on other
targets, the 256 products of the power with a byte in the first position of a
block. A block adds the entry of each of its 16 bytes to the accumulator of
that byte position, `total` folds the 16 accumulators into one value with
multiplications by `x^8`, `x^16`, `x^32`, and `x^64`, and every `ROWS` blocks
the hash so far is multiplied by `H^ROWS`. The tables take 32 KiB, or 64 KiB
on aarch64, and are indexed by the bytes of the ciphertext, the additional
data, and the lengths, which the record carries in the clear, and never by a
byte of the key, `H`, or the plaintext.

The ChaCha20-Poly1305 form of `Aead` seals with `seal_in_place` and opens
with `open_in_place` of `hc_noise::aead`, which take the Poly1305 key from
the first 32 bytes of block 0, encrypt from block 1, and compare the tag with
a mask before they decrypt.

## Hashes and HMAC

`hash::Hash` has the variants `Sha256` and `Sha384` over the states of
`sha2`. `Hash::new` takes a `digest::HashAlg` and returns `None` for
`Sha512`, because no cipher suite hashes its transcript with SHA-512.
`update` absorbs bytes, `alg` names the algorithm, and `current` returns the
digest of everything absorbed so far by finishing a clone of the state, so
the state keeps absorbing afterwards. `Hash` is `Clone`, and a clone hashes
on independently of its source.

`hmac::sign` takes a `HashAlg`, a key, and a list of parts, and returns the
HMAC of the parts joined into one message. Its blocks are 64 bytes for
SHA-256 and 128 bytes for SHA-384 and SHA-512. A key longer than the block is
hashed first, the padded key is XORed with `0x36` for the inner hash and with
`0x5c` for the outer hash, and the padded key block is overwritten with zeros
through `fill(0)` plus `black_box` before the outer hash finishes, the same
shape as `KeyShare`. `hkdf_extract` is `sign` with the salt as the
key and the input keying material as the one part, as RFC 5869 defines it. An
empty salt needs no case of its own, because `sign` pads it to the same block
of zeros as the salt of hash length zeros that RFC 5869 puts in its place.
`hkdf_expand` takes the pseudorandom key, the info as a list
of parts, and a length, computes T(1), T(2), and so on as `sign` over the
previous block, the info parts, and the counter byte, and truncates the joined
blocks to the length. A length above 255 times the hash length returns an empty
buffer, as RFC 5869 forbids more than 255 blocks. After the last block it
overwrites that leftover HMAC output and the truncated tail with zeros through
`fill(0)` plus `black_box`. `hc-tls` derives the secrets of TLS 1.3 and the
pseudorandom function of TLS 1.2 from these two functions and `sign`.

`digest::HashAlg` is the hash of the signature checks, with the variants
`Sha256`, `Sha384`, and `Sha512`. `digest` hashes a list of parts as one
message, `output_len` returns 32, 48, or 64, and `digest_info_prefix` returns
the DER `DigestInfo` header that PKCS#1 v1.5 puts in front of the digest.

## Key exchange

`kx::Group` has the variants `X25519`, `Secp256r1`, and `Secp384r1`, listed in
that order in `Group::ALL`. `id` returns the TLS `NamedGroup` number, `0x001d`,
`0x0017`, and `0x0018`, and `from_id` returns the group of a number or `None`.
`Group::start` draws a secret and returns a `KeyShare`, or `RandomError` when
the random bytes fail. `KeyShare::group` names its group, `public` returns the
bytes that a `key_share` extension carries, and `complete` takes the share of
the peer and returns the shared secret, or `None` when the share is refused.

| Group | Arithmetic | Secret | Key share |
| --- | --- | --- | --- |
| `X25519` | `hc_noise::x25519` | 32 random bytes | 32 bytes |
| `Secp256r1` | `nist::p256()`, a `Curve<4>` | 32 random bytes, nonzero and below the order | `0x04`, x, and y, 65 bytes |
| `Secp384r1` | `nist::p384()`, a `Curve<6>` | 48 random bytes, nonzero and below the order | `0x04`, x, and y, 97 bytes |

An X25519 share is computed with `hc_noise::x25519::public_key`, which
multiplies the fixed base with the table of `hc_noise::edwards`. `complete`
refuses a peer share of any length other than 32 and runs the Montgomery
ladder of `hc_noise::x25519::shared_secret`, which returns `None` for an
all-zero result, the result of the low-order points 0 and 1.

`nist::Field<N>` computes in Montgomery form on `N` limbs of 64 bits, and
`p256()` and `p384()` build their `Curve` once in a `OnceLock` from the hex
strings of p, b, the generator, and the order. A share on either curve draws
`scalar_len()` random bytes until `is_valid_scalar` accepts them and encodes
the public point uncompressed. `complete` decodes the peer share with
`decode_uncompressed`, which requires `1 + 2 * scalar_len()` bytes, the
prefix `0x04`, both coordinates below p, and a point on y² = x³ − 3x + b, and
returns the affine x coordinate of the product. A product at infinity has no
affine form, so `complete` returns `None` for it as well.

`Curve::mul` reads the scalar in 4-bit windows. It fills a table with the 16
multiples 0P to 15P, doubles four times for each window, and reads every
table entry, keeping the one it needs through `select` with a mask from
`ct::mask_u64`. `Field::add`, `Field::sub`, and `Field::mul` choose between
the reduced and the unreduced result through masks too. `Curve::add` is one
formula for addition and doubling, so `mul` doubles a point by adding it to
itself. `KeyShare` overwrites its secret with zeros in `Drop` through
`fill(0)` plus `black_box`, the same shape as `Keypair` of `hc-noise`.

## Signature verification

`verify::Algorithm` pairs the DER contents of two `AlgorithmIdentifier`s, the
one of the subject public key in `public_key_alg_id` and the one of the
signature in `signature_alg_id`, with a private `Kind`. `Algorithm::verify`
takes the public key, the message, and the signature, sends the `Kind` to one
function, and returns whether the signature holds. `verify::ALL` lists the 14
statics, and `hc-x509` picks the one whose signature id equals the
`signatureAlgorithm` of a certificate and whose public key id equals that of
the issuer key.

| Statics | Public key id | Signature id | Check |
| --- | --- | --- | --- |
| `ECDSA_P256_SHA256`, `ECDSA_P256_SHA384` | `ECDSA_P256` | `ECDSA_SHA256`, `ECDSA_SHA384` | `ecdsa::verify` on `nist::p256()` |
| `ECDSA_P384_SHA256`, `ECDSA_P384_SHA384` | `ECDSA_P384` | `ECDSA_SHA256`, `ECDSA_SHA384` | `ecdsa::verify` on `nist::p384()` |
| `ED25519` | `ED25519_ID` | `ED25519_ID` | `ed25519::verify` |
| `RSA_PKCS1_2048_8192_SHA256`, `_SHA384`, `_SHA512` | `RSA_ENCRYPTION` | `RSA_PKCS1_SHA256`, `_SHA384`, `_SHA512` | `rsa::verify` with `Padding::Pkcs1` |
| `RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS`, `_SHA384_`, `_SHA512_` | `RSA_ENCRYPTION` | `RSA_PKCS1_SHA256_ABSENT_PARAMS` and its two siblings, the object identifier alone | `rsa::verify` with `Padding::Pkcs1` |
| `RSA_PSS_2048_8192_SHA256_LEGACY_KEY`, `_SHA384_`, `_SHA512_` | `RSA_ENCRYPTION` | `RSA_PSS_SHA256`, `_SHA384`, `_SHA512` | `rsa::verify` with `Padding::Pss` |

`verify::Scheme` is the TLS `SignatureScheme` of a handshake signature, with
9 variants in the order that `Scheme::ALL` and the `signature_algorithms`
extension of `hc-tls` list them: ECDSA P-384 with SHA-384 (`0x0503`), ECDSA
P-256 with SHA-256 (`0x0403`), Ed25519 (`0x0807`), RSA-PSS with SHA-512,
SHA-384, and SHA-256 (`0x0806`, `0x0805`, `0x0804`), and RSA PKCS#1 v1.5 with
SHA-512, SHA-384, and SHA-256 (`0x0601`, `0x0501`, `0x0401`). `id` and
`from_id` convert between a variant and its number, `is_rsa` is true for the
six RSA schemes, and `in_tls13` is false for the three PKCS#1 v1.5 schemes,
which TLS 1.3 forbids in `CertificateVerify`. `algorithms` returns the
statics that a scheme may verify with. `EcdsaP384Sha384` maps to
`ECDSA_P384_SHA384` and `ECDSA_P256_SHA384`, and `EcdsaP256Sha256` to
`ECDSA_P256_SHA256` and `ECDSA_P384_SHA256`, so a key on either curve passes
under either scheme. `Ed25519` and each PSS and PKCS#1 v1.5 scheme map to one
algorithm. The three `_ABSENT_PARAMS` statics are in `ALL` and reached by no
scheme. The PSS statics take a public key whose id is `RSA_ENCRYPTION`. No
scheme of P-521 is listed.

### ECDSA

`ecdsa::verify` reads the signature as a DER `SEQUENCE` of two positive
`INTEGER`s with nothing after them, and the public key as an uncompressed
point on the curve. `r` and `s` lie in 1 to n − 1, where n is the order.
The digest is cut to its first `scalar_len()` bytes and reduced modulo n,
the inverse of `s` is s^(n − 2) mod n, and the check passes when the x
coordinate of u1·G + u2·Q, reduced modulo n, equals `r`. A sum at infinity
fails. The integers are `BigUint`s of `digitan`, and the point arithmetic
is that of `nist`.

### Ed25519

`ed25519::verify` takes a 32-byte key and a 64-byte signature. The key
decodes only when its y coordinate re-encodes to the same bytes, when x
exists, and when x is not 0 with the sign bit set. `s` must be below the
group order L, 2^252 + 27742317777372353535851937790883648493. k is SHA-512 of
R, the key, and the message, reduced modulo L, and the check passes when the
encoding of sB − kA equals R under `ct::eq`. `order()` builds L once in a
`OnceLock`. The points are those of `hc_noise::edwards`. `Point::decompress`
decodes the key, `Point::mul_base` computes sB with the fixed-base table, and
`Point::mul` computes kA with signed 4-bit windows.

### RSA

`rsa::verify` reads the public key as a DER `SEQUENCE` of the positive
`INTEGER`s n and e with nothing after them. The modulus has `MIN_BITS`, 2048,
to `MAX_BITS`, 8192, bits, the exponent is at least 3, at most 33 bits long,
and odd, and the modulus is odd. The signature has the byte length of n and
is below n. The function raises it to e modulo n and pads the result on the
left with zeros to that length.

- `Padding::Pkcs1` builds the expected block `0x00 0x01`, at least 8 bytes of
  `0xff`, `0x00`, the `DigestInfo` prefix, and the digest, and compares the
  whole block with `ct::eq`.
- `Padding::Pss` takes a salt as long as the digest. The encoded message
  holds the bits of the modulus minus 1, any leading byte past it is 0, and
  the last byte is `0xbc`. MGF1 with the same hash unmasks the data block,
  whose unused top bits must be 0 and which holds zeros, `0x01`, and the
  salt. The check compares the hash of 8 zero bytes, the message digest, and
  the salt with the stored hash under `ct::eq`.

### DER and comparisons

`der::Reader::read` accepts a tag and a definite length in short form, or in
long form with 1 to 3 length bytes, `0x81` to `0x83`. A long form must be
minimal: no leading zero byte, a length of at least `0x80`, and no length
that fits in fewer bytes. `read_positive_integer` accepts a leading zero only
before a byte of `0x80` or more, and refuses zero, negative, and empty
integers. `der::sequence` refuses bytes after the outer `SEQUENCE`.

`ct::eq` returns `false` for slices of different lengths, and otherwise ORs
the XOR of each byte pair, passes the result through
`std::hint::black_box`, and compares it with 0. `ct::mask_u64` turns a `bool`
into a `u64` of all zeros or all ones. `ct` and `random` are private modules
of the crate.

## Randomness

`random::fill` calls `hc_noise::random::secret` and turns its error into
`RandomError`. `kx` draws its secrets through it, and `hc-tls` draws the
client random and the session id of its `ClientHello` through it. `hc_noise::random::secret` fills from the ChaCha20 generator of
the calling thread, whose key comes from `/dev/urandom`, as
[noise.md](noise.md) describes.

## Server verification only

`ecdsa`, `ed25519`, and `rsa` export a `verify` function and no signing
function, and the crate holds no private key type. A TLS server and a client
that presents a certificate cannot be built on it. `hc-tls` needs neither,
because it answers a `CertificateRequest` with an empty `Certificate`.

## Dependencies

| Crate | Version in `[workspace.dependencies]` | Used by | For |
| --- | --- | --- | --- |
| `digitan` | `1.0.0` | `ecdsa`, `ed25519`, `rsa` | `BigUint` arithmetic of the signature checks |
| `hc-aes` | `=3.0.0`, the workspace crate | `gcm` | the AES-128 and AES-256 block functions and the counter keystream |
| `hc-noise` | `=3.0.0`, the workspace crate | `aead`, `ed25519`, `kx`, `random` | ChaCha20-Poly1305, X25519, the Edwards25519 points, and the random bytes of `secret` |
| `sha2` | `0.11.3` | `digest`, `hash`, `hmac` | SHA-256, SHA-384, and SHA-512 |

`hc-aes` and `hc-noise` are the two workspace crates that the crate depends on.

## Tests

The tests live in `crates/tools/tls-provider/tests` as `{module}_test.rs`,
one file for each public module. The private `ct` module has no test file.
`tests/common/mod.rs` holds `unhex`, which turns a hex string into bytes and
panics with `valid hex` on a bad digit pair. The 10 files with hex vectors
declare `mod common;`, and `der_test.rs`, `kx_test.rs`, and `random_test.rs`
do not. The tests of ChaCha20, Poly1305, X25519, and the field live in
`crates/crypto/noise/tests` with the code they check.

| File | Checks |
| --- | --- |
| `aead_test.rs` | the three AEADs against fixed vectors, refused key lengths, tampered ciphertext, tags, and additional data, a wrong nonce, input shorter than the tag, and the detached tag form |
| `der_test.rs` | short, long, and two-byte lengths, wrong tags, non-minimal, indefinite, oversized, and truncated lengths, the padding of positive integers, and bytes after a sequence |
| `digest_test.rs` | SHA-256, SHA-384, and SHA-512 of `abc`, SHA-512 of empty input, joined parts, output lengths, and the shape of the `DigestInfo` prefixes |
| `ecdsa_test.rs` | P-256 with SHA-256 and P-384 with SHA-384, a wrong hash or curve, zero components, components at the order, trailing data, a missing component, and an invalid key |
| `ed25519_test.rs` | tests 1 and 2 of RFC 8032, a CTF message, wrong messages and lengths, a non-canonical `s`, `s` plus the order, an undecodable key, and a modified R |
| `gcm_test.rs` | key lengths, AES-128 and AES-256 known answers, round trips, refused tags and additional data that leave the ciphertext as it was, also on a 5000-byte text, and `seal` and `open` against a bitwise GHASH over `TableAes` counter blocks for lengths from 0 to 70,001 bytes, which reach the short records, the Horner and the four-power GHASH, the 128-counter pieces, and the tables after 32 KiB |
| `hash_test.rs` | SHA-256 and SHA-384 of `abc` and of empty input, the refusal of SHA-512, `alg`, updates in parts, `current` before later updates, and the independence of a clone |
| `hmac_test.rs` | RFC 4231 for the three hashes, parts against their concatenation, tag lengths, the first and the third case of RFC 5869, info parts, the requested length of `hkdf_expand`, a length above 255 hash blocks, and the RFC 5869 prefix of a 255-block expand. `hmac.rs` checks that `wipe_secret` leaves a buffer of zeros, that a length above 255 blocks is empty, and that a 255-block expand keeps its shorter OKM |
| `kx_test.rs` | group ids, `from_id`, the group of a share, an agreement in each group, and refused shares of the wrong length, of low order, off the curve, in the wrong encoding, and from the other curve. `kx.rs` checks that `wipe_secret` leaves a buffer of zeros |
| `nist_test.rs` | ECDH vectors on both curves, the generator times the order, invalid scalars, the identity without an encoding, addition against doubling, and invalid points |
| `random_test.rs` | two fills that differ and an empty buffer |
| `rsa_test.rs` | PKCS#1 v1.5 and PSS signatures, padding and hash mismatches, the length and range of the signature, and refused keys with small, even, or oversized exponents, an even or short modulus, or trailing data |
| `verify_test.rs` | the signatures of the `CASES` table, modified messages and signatures, malformed keys, PKCS#1 v1.5 against PSS, the `_ABSENT_PARAMS` statics, RSA keys below 2048 bits, ECDSA scalars, a non-canonical Ed25519 `s`, algorithm ids, `ALL`, scheme ids, the schemes of TLS 1.3, the RSA schemes, the order of the ECDSA mappings, and a reference signature under every scheme |
