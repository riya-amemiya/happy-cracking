# TLS provider

`hc-tls-provider`, in `crates/tools/tls-provider`, is a rustls
`CryptoProvider` written in Rust. It replaces the `ring` provider that rustls
deprecated, and `hc-net` is the only workspace crate that depends on it, for
`httpload`. `provider()` in `src/lib.rs` returns a provider with 9 cipher
suites, 3 key exchange groups, 14 signature verification algorithms, random
bytes from the operating system, and a key provider that refuses every
private key. The crate implements AES-GCM, ChaCha20, Poly1305, the field that
X25519 and Ed25519 share, the P-256 and P-384 curves, DER parsing, and the
ECDSA, Ed25519, and RSA checks itself. It takes the AES block function from
`aes`, SHA-2 from `sha2`, big integers from `num-bigint`, and random bytes
from `rand`.

```mermaid
flowchart TD
    provider["provider()"] --> suites["ALL_CIPHER_SUITES"]
    provider --> groups["ALL_KX_GROUPS"]
    provider --> sigs["verify::SUPPORTED_SIG_ALGS"]
    provider --> rng["Provider as SecureRandom"]
    provider --> keys["Provider as KeyProvider"]
    suites --> tls13["tls13, 3 suites"]
    suites --> tls12["tls12, 6 suites"]
    tls13 --> aead["aead::Aead"]
    tls12 --> aead
    tls13 --> hmac["hmac and hash"]
    tls12 --> hmac
    aead --> gcm["gcm::AesGcm"]
    aead --> chacha["chacha20 and poly1305"]
    gcm --> aescrate["aes"]
    hmac --> sha2["sha2"]
    groups --> x25519["x25519"]
    groups --> nist["nist, P-256 and P-384"]
    x25519 --> field["field25519"]
    sigs --> ecdsa["ecdsa"]
    sigs --> ed["ed25519"]
    sigs --> rsa["rsa"]
    ecdsa --> nist
    ed --> field
    ecdsa --> der["der"]
    rsa --> der
    groups --> random["random::fill"]
    rng --> random
    random --> rand["rand SysRng"]
    keys --> refuse["load_private_key returns Error::General"]
```

## Cipher suites

`ALL_CIPHER_SUITES` lists the 3 TLS 1.3 suites of `tls13` and then the 6
TLS 1.2 suites of `tls12`, and `provider()` copies it into `cipher_suites`.
Within each protocol the AES-256-GCM suite comes first, then AES-128-GCM,
then ChaCha20-Poly1305, and the TLS 1.2 ECDSA suites come before the RSA
suites. `ALL_KX_GROUPS` lists `kx::X25519`, `kx::SECP256R1`, and
`kx::SECP384R1` in that order.

| Static in `tls13` | AEAD | Key bytes | Hash | HKDF | `confidentiality_limit` |
| --- | --- | --- | --- | --- | --- |
| `TLS13_AES_256_GCM_SHA384` | AES-256-GCM | 32 | `hash::SHA384` | `HkdfUsingHmac(&HMAC_SHA384)` | `1 << 24` |
| `TLS13_AES_128_GCM_SHA256` | AES-128-GCM | 16 | `hash::SHA256` | `HkdfUsingHmac(&HMAC_SHA256)` | `1 << 24` |
| `TLS13_CHACHA20_POLY1305_SHA256` | ChaCha20-Poly1305 | 32 | `hash::SHA256` | `HkdfUsingHmac(&HMAC_SHA256)` | `u64::MAX` |

The three TLS 1.3 suites set `quic` to `None`.

| Static in `tls12` | AEAD | Hash | PRF | `sign` | `confidentiality_limit` |
| --- | --- | --- | --- | --- | --- |
| `TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384` | `AES256_GCM` | `SHA384` | `PrfUsingHmac(&HMAC_SHA384)` | `TLS12_ECDSA_SCHEMES` | `1 << 24` |
| `TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256` | `AES128_GCM` | `SHA256` | `PrfUsingHmac(&HMAC_SHA256)` | `TLS12_ECDSA_SCHEMES` | `1 << 24` |
| `TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256` | `ChaCha20Poly1305` | `SHA256` | `PrfUsingHmac(&HMAC_SHA256)` | `TLS12_ECDSA_SCHEMES` | `u64::MAX` |
| `TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384` | `AES256_GCM` | `SHA384` | `PrfUsingHmac(&HMAC_SHA384)` | `TLS12_RSA_SCHEMES` | `1 << 24` |
| `TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256` | `AES128_GCM` | `SHA256` | `PrfUsingHmac(&HMAC_SHA256)` | `TLS12_RSA_SCHEMES` | `1 << 24` |
| `TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256` | `ChaCha20Poly1305` | `SHA256` | `PrfUsingHmac(&HMAC_SHA256)` | `TLS12_RSA_SCHEMES` | `u64::MAX` |

The `suite!` macro builds every TLS 1.2 suite with
`KeyExchangeAlgorithm::ECDHE`. `TLS12_ECDSA_SCHEMES` lists `ED25519`,
`ECDSA_NISTP384_SHA384`, and `ECDSA_NISTP256_SHA256`, and
`TLS12_RSA_SCHEMES` lists `RSA_PSS_SHA512`, `RSA_PSS_SHA384`,
`RSA_PSS_SHA256`, `RSA_PKCS1_SHA512`, `RSA_PKCS1_SHA384`, and
`RSA_PKCS1_SHA256`.

## Records

```mermaid
flowchart LR
    subgraph v13["TLS 1.3 payload"]
        a13["sealed plaintext and content type byte"] --> b13["tag, 16 bytes"]
    end
    subgraph g12["TLS 1.2 AES-GCM payload"]
        a12["explicit nonce, 8 bytes"] --> b12["ciphertext"] --> c12["tag, 16 bytes"]
    end
    subgraph c12x["TLS 1.2 ChaCha20-Poly1305 payload"]
        a12x["ciphertext"] --> b12x["tag, 16 bytes"]
    end
```

`tls13::Tls13Aead` wraps a `Kind` and builds one `aead::Aead` for each
direction. The encrypter appends the content type byte to the plaintext,
seals both with the nonce that `Nonce::new` derives from the IV and the
sequence number and with the additional data of `make_tls13_aad`, and
appends the tag. The outer header carries `ContentType::ApplicationData` and
`ProtocolVersion::TLSv1_2`. The decrypter opens the payload in place,
truncates it to the plaintext, and returns `into_tls13_unpadded_message`.
`build` panics through `unreachable!` when `Aead` refuses a key, because
rustls passes keys of `key_len` bytes, as its message says.

The AES-GCM suites of TLS 1.2 ask in `key_block_shape` for a 4-byte fixed IV
and an 8-byte explicit nonce, `GCM_EXPLICIT_NONCE_LEN`. The encrypter joins
the two into one 12-byte `Iv` with `gcm_iv`, derives the nonce of each record
from it and the sequence number, and writes the last 8 bytes of that nonce in
front of the ciphertext. The decrypter keeps the 4-byte salt and reads the
other 8 bytes of the nonce from the record. A payload shorter than the
explicit nonce and the tag, 24 bytes, fails with `Error::DecryptError`. The
ChaCha20-Poly1305 suites take a 12-byte fixed IV and no explicit nonce, and
refuse a payload shorter than `TAG_LEN`, 16 bytes. Both decrypters check the
tag first and then refuse a plaintext longer than `MAX_FRAGMENT_LEN`, 16384
bytes, with `Error::PeerSentOversizedRecord`. The additional data of a TLS 1.2
record comes from `make_tls12_aad` with the sequence number, the content type,
the version, and the plaintext length. `extract_keys` reports the keys as the
`ConnectionTrafficSecrets` variant of the algorithm, and the GCM variant
returns `UnsupportedOperationError` for a key length other than 16 or 32.

## AEAD

`aead::Aead` has the variants `AesGcm(gcm::AesGcm)` and
`ChaCha20Poly1305([u8; 32])`. `Aead::aes_gcm` accepts keys of 16 or 32 bytes
and `Aead::chacha20_poly1305` keys of 32 bytes, and both return `None` for any
other length. `seal` encrypts in place and returns the tag of `TAG_LEN`, 16
bytes. `open` computes the tag over the ciphertext, compares it with
`ct::eq`, and decrypts only when it matches, so a refused buffer still holds
the ciphertext. `open_appended` splits the tag off the end of the buffer and
returns `AeadError` when the buffer is shorter than `TAG_LEN`.

`gcm::AesGcm` holds an `Aes128` or `Aes256` of the `aes` crate in a `Box`
and the hash key `h`, the encryption of a zero block. A counter block is the
12-byte nonce followed by a big-endian 32-bit counter. The keystream starts at
counter 2. The tag is GHASH over the zero-padded additional data, the
zero-padded ciphertext, and a block with both lengths in bits, XORed with the
encryption of counter block 1. `Ghash::block` multiplies without lookup
tables. `bmul64` builds a 64-bit carry-less product from masked integer
multiplications, `block` takes six such products, three of the 64-bit halves
and three of their bit-reversed forms, and folds the 256-bit result back with
shifts.

`chacha20::block` runs 10 double rounds over the 4 constant words, the key,
the 32-bit counter, and the 96-bit nonce, and `xor_stream` XORs one block into
each 64 bytes, counting up from the given counter. The ChaCha20-Poly1305 form
of `Aead` takes the Poly1305 key from the first 32 bytes of block 0, encrypts
from block 1, and feeds Poly1305 the padded additional data, the padded
ciphertext, and a 16-byte block with both lengths as little-endian `u64`.
`poly1305::Poly1305` keeps the accumulator in five 26-bit limbs, masked with
`MASK`, `0x03ff_ffff`, and `finalize` picks the accumulator or the
accumulator minus the modulus with a mask instead of a branch. `poly1305::mac`
is the one-shot form, which ends a partial last block with a `1` byte.

## Hashes and HMAC

`hash::SHA256` and `hash::SHA384` implement the `Hash` trait of rustls over
`Sha256` and `Sha384` of `sha2`, and a `Context` forks by cloning the digest
state. `hmac::HMAC_SHA256`, `HMAC_SHA384`, and `HMAC_SHA512` implement the
`Hmac` trait with blocks of 64, 128, and 128 bytes. `HmacKey::new` hashes a
key longer than the block, absorbs the inner and the outer padded key once,
and fills the padded key block with zeros, so each `sign_concat` clones the two
prepared states. The TLS 1.3 suites derive keys through `HkdfUsingHmac` of
rustls over these, and the TLS 1.2 suites through `PrfUsingHmac`. No suite
uses `HMAC_SHA512`, and `hmac_test.rs` checks it against RFC 4231.

`digest::HashAlg` is the hash of the signature checks, with the variants
`Sha256`, `Sha384`, and `Sha512`. `digest` hashes a list of parts as one
message, `output_len` returns 32, 48, or 64, and `digest_info_prefix` returns
the DER `DigestInfo` header that PKCS#1 v1.5 puts in front of the digest.

## Key exchange

| Static in `kx` | `NamedGroup` | Arithmetic | Secret | Key share |
| --- | --- | --- | --- | --- |
| `X25519` | `X25519` | `x25519` over `field25519::Fe` | 32 random bytes | 32 bytes |
| `SECP256R1` | `secp256r1` | `nist::p256()`, a `Curve<4>` | 32 random bytes, nonzero and below the order | `0x04`, x, and y, 65 bytes |
| `SECP384R1` | `secp384r1` | `nist::p384()`, a `Curve<6>` | 48 random bytes, nonzero and below the order | `0x04`, x, and y, 97 bytes |

`x25519::x25519` clears the low 3 bits and bit 255 of the scalar and sets
bit 254, clears the top bit of the u coordinate, and runs a Montgomery ladder
of 255 steps in which `Fe::cswap` swaps through a mask instead of a branch.
`field25519::Fe` holds an element in five 51-bit limbs. `shared_secret`
returns `None` for an all-zero result, which the low-order points 0 and 1
give, and `X25519Exchange::complete` turns that and a share of any length
other than 32 into `PeerMisbehaved::InvalidKeyShare`.

`nist::Field<N>` computes in Montgomery form on `N` limbs of 64 bits, and
`p256()` and `p384()` build their `Curve` once in a `OnceLock` from the hex
strings of p, b, the generator, and the order. `NistGroup::start` draws
`scalar_len()` random bytes until `is_valid_scalar` accepts them and encodes
the public point uncompressed. `NistExchange::complete` decodes the peer share
with `decode_uncompressed`, which requires `1 + 2 * scalar_len()` bytes, the
prefix `0x04`, both coordinates below p, and a point on y² = x³ − 3x + b, and
returns the affine x coordinate of the product. A product at infinity has no
affine form, so it fails with `InvalidKeyShare` as well.

`Curve::mul` reads the scalar in 4-bit windows. It fills a table with the 16
multiples 0P to 15P, doubles four times for each window, and reads every
table entry, keeping the one it needs through `select` with a mask from
`ct::mask_u64`. `Field::add`, `Field::sub`, and `Field::mul` choose between
the reduced and the unreduced result through masks too. `Curve::add` is one
formula for addition and doubling, so `mul` doubles a point by adding it to
itself. Both exchanges overwrite their secret with zeros in `Drop`.

## Signature verification

`verify::SUPPORTED_SIG_ALGS` is the `WebPkiSupportedAlgorithms` of the
provider. Its `all` list holds 14 `Algorithm` statics, and its `mapping`
ties 9 TLS `SignatureScheme`s to them. `Algorithm::verify_signature` sends
each `Kind` to one function, and a `false` from that function becomes
`InvalidSignature`.

| Statics | Public key id | Signature id | Check |
| --- | --- | --- | --- |
| `ECDSA_P256_SHA256`, `ECDSA_P256_SHA384` | `alg_id::ECDSA_P256` | `ECDSA_SHA256`, `ECDSA_SHA384` | `ecdsa::verify` on `nist::p256()` |
| `ECDSA_P384_SHA256`, `ECDSA_P384_SHA384` | `alg_id::ECDSA_P384` | `ECDSA_SHA256`, `ECDSA_SHA384` | `ecdsa::verify` on `nist::p384()` |
| `ED25519` | `alg_id::ED25519` | `alg_id::ED25519` | `ed25519::verify` |
| `RSA_PKCS1_2048_8192_SHA256`, `_SHA384`, `_SHA512` | `alg_id::RSA_ENCRYPTION` | `RSA_PKCS1_SHA256`, `_SHA384`, `_SHA512` | `rsa::verify` with `Padding::Pkcs1` |
| `RSA_PKCS1_2048_8192_SHA256_ABSENT_PARAMS`, `_SHA384_`, `_SHA512_` | `alg_id::RSA_ENCRYPTION` | `RSA_PKCS1_SHA256_ABSENT_PARAMS` and its two siblings, the object identifier alone | `rsa::verify` with `Padding::Pkcs1` |
| `RSA_PSS_2048_8192_SHA256_LEGACY_KEY`, `_SHA384_`, `_SHA512_` | `alg_id::RSA_ENCRYPTION` | `RSA_PSS_SHA256`, `_SHA384`, `_SHA512` | `rsa::verify` with `Padding::Pss` |

`mapping` ties `ECDSA_NISTP384_SHA384` to `ECDSA_P384_SHA384` and
`ECDSA_P256_SHA384`, and `ECDSA_NISTP256_SHA256` to `ECDSA_P256_SHA256` and
`ECDSA_P384_SHA256`, so a key on either curve passes under either scheme.
`ED25519` and each PSS and PKCS#1 v1.5 scheme map to one algorithm. The three
`_ABSENT_PARAMS` statics are in `all` and in no entry of `mapping`. The PSS
statics take a public key whose id is `RSA_ENCRYPTION`. No scheme of P-521 is
listed.

### ECDSA

`ecdsa::verify` reads the signature as a DER `SEQUENCE` of two positive
`INTEGER`s with nothing after them, and the public key as an uncompressed
point on the curve. `r` and `s` lie in 1 to n − 1, where n is the order.
The digest is cut to its first `scalar_len()` bytes and reduced modulo n,
the inverse of `s` is s^(n − 2) mod n, and the check passes when the x
coordinate of u1·G + u2·Q, reduced modulo n, equals `r`. A sum at infinity
fails. The integers are `BigUint`s of `num-bigint`, and the point arithmetic
is that of `nist`.

### Ed25519

`ed25519::verify` takes a 32-byte key and a 64-byte signature. The key
decodes only when its y coordinate re-encodes to the same bytes, when x
exists, and when x is not 0 with the sign bit set. `s` must be below the
group order L, 2^252 + 27742317777372353535851937790883648493. k is SHA-512 of
R, the key, and the message, reduced modulo L, and the check passes when the
encoding of sB − kA equals R under `ct::eq`. `constants()` computes d, 2d, the
square root of −1, the base point, and L once in a `OnceLock`. `scalar_mul`
is a double-and-add loop over the bits of the scalar.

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

`Provider` implements `SecureRandom::fill` with `random::fill`, which calls
`try_fill_bytes` of `rand::rngs::SysRng` and turns its error into
`GetRandomFailed`. The key exchange groups draw their secrets through the same
function and turn its failure into `Error::FailedToGetRandomBytes`.

## Server verification only

`KeyProvider::load_private_key` of `Provider` returns
`Error::General("hc-tls-provider does not support private keys")` for every
key, and `ecdsa`, `ed25519`, and `rsa` export a `verify` function and no
signing function. A rustls config that has to sign, the configuration of a
server or a client certificate, cannot be built on this provider. Its one user
needs neither, because every config that `httpload` builds ends in
`with_no_client_auth()`.

## httpload

`execute` in `crates/tools/net/src/httpload/engine.rs` calls `tls_setup` once
when the URL scheme is `https`, and every worker thread receives a clone of
the `TlsSetup`, which holds an `Arc<ClientConfig>` and the `ServerName`.
[network.md](network.md) describes the request path that uses it.

```mermaid
sequenceDiagram
    participant Execute as execute
    participant Setup as tls_setup
    participant Provider as hc_tls_provider
    participant Worker as worker thread
    participant Conn as TlsConn::connect
    Execute->>Setup: URL scheme is https
    Setup->>Provider: provider()
    Provider-->>Setup: CryptoProvider
    Setup->>Setup: builder_with_provider, with_safe_default_protocol_versions
    alt insecure flag set
        Setup->>Setup: dangerous().with_custom_certificate_verifier(NoVerify)
    else insecure flag not set
        Setup->>Setup: with_root_certificates(webpki_roots::TLS_SERVER_ROOTS)
    end
    Setup->>Setup: with_no_client_auth()
    Setup-->>Execute: TlsSetup
    Execute->>Worker: tls.clone()
    Worker->>Conn: address, TlsSetup, timeout
    Conn->>Conn: ClientConnection::new(config.clone(), name.clone())
```

`tls_setup` takes an IPv4 or IPv6 host as `ServerName::IpAddress` and any
other host as a DNS name. It builds the config with
`ClientConfig::builder_with_provider(Arc::new(hc_tls_provider::provider()))`
and `with_safe_default_protocol_versions()`. Without `--insecure` it trusts a
`RootCertStore` filled from `webpki_roots::TLS_SERVER_ROOTS`. With
`--insecure` it installs `NoVerify`, which accepts every certificate chain
but still checks the handshake signature with `verify_tls12_signature` and
`verify_tls13_signature` of rustls against
`hc_tls_provider::verify::SUPPORTED_SIG_ALGS`, and offers the schemes of
`SUPPORTED_SIG_ALGS.supported_schemes()`. `TlsConn::connect` opens the TCP
connection and creates a `ClientConnection` from the shared config, and a
failure of `ClientConnection::new` counts as `ErrKind::Tls`, reported as
`tls`.

## Dependencies

| Crate | Version in `[workspace.dependencies]` | Used by | For |
| --- | --- | --- | --- |
| `aes` | `0.9.4` | `gcm` | the AES-128 and AES-256 block functions |
| `num-bigint` | `0.5.1` | `ecdsa`, `ed25519`, `rsa` | `BigUint` arithmetic of the signature checks |
| `rand` | `0.10.5` | `random` | `SysRng` |
| `rustls` | `0.23.49`, default features off, `std` and `tls12` | every module that implements a rustls trait | the provider traits, `CipherSuite`, `SignatureScheme`, and `pki_types` |
| `sha2` | `0.11.3` | `hash`, `hmac`, `digest` | SHA-256, SHA-384, and SHA-512 |

The crate depends on no other workspace crate. `Cargo.lock` still lists
`ring` 0.17.14 as a dependency of `rustls-webpki` 0.103.17, so the crate
replaces `ring` as the provider that rustls calls, not as a package of the
lock file.

## Tests

The tests live in `crates/tools/tls-provider/tests` as `{module}_test.rs`,
one file for each public module and `lib_test.rs` for `src/lib.rs`. The
private `ct` and `random` modules have no test file, and `lib_test.rs`
reaches `random` through `secure_random`. `tests/common/mod.rs` holds
`unhex`, which turns a hex string into bytes and panics with `valid hex` on a
bad digit pair. The 15 files with hex vectors declare `mod common;`, and
`der_test.rs`, `field25519_test.rs`, `kx_test.rs`, and `lib_test.rs` do not.

| File | Checks |
| --- | --- |
| `aead_test.rs` | the three AEADs against fixed vectors, refused key lengths, tampered ciphertext, tags, and additional data, a wrong nonce, input shorter than the tag, and the detached tag form |
| `chacha20_test.rs` | the block and the encryption of RFC 8439, round trips, empty input, and a stream across blocks |
| `der_test.rs` | short, long, and two-byte lengths, wrong tags, non-minimal, indefinite, oversized, and truncated lengths, the padding of positive integers, and bytes after a sequence |
| `digest_test.rs` | SHA-256, SHA-384, and SHA-512 of `abc`, SHA-512 of empty input, joined parts, output lengths, and the shape of the `DigestInfo` prefixes |
| `ecdsa_test.rs` | P-256 with SHA-256 and P-384 with SHA-384, a wrong hash or curve, zero components, components at the order, trailing data, a missing component, and an invalid key |
| `ed25519_test.rs` | tests 1 and 2 of RFC 8032, a CTF message, wrong messages and lengths, a non-canonical `s`, `s` plus the order, an undecodable key, and a modified R |
| `field25519_test.rs` | byte round trips, the reduction of p, the ignored top bit, arithmetic identities, inversion, the square root of −1, the sign bit, `ct_eq`, and `cswap` |
| `gcm_test.rs` | key lengths, AES-128 and AES-256 known answers, round trips, and refused tags and additional data that leave the ciphertext as it was |
| `hash_test.rs` | SHA-256 and SHA-384 of `abc` and of empty input, the metadata, and the finish, fork, and independence of contexts |
| `hmac_test.rs` | RFC 4231 for the three HMACs, `sign_concat`, key reuse, and lengths |
| `kx_test.rs` | group names, an agreement in each group, and refused shares of the wrong length, of low order, off the curve, in the wrong encoding, and from the other curve |
| `lib_test.rs` | the suites and groups of `provider()`, `fips()` returning `false`, `secure_random`, the refused private key, and a `ClientConfig` built on the provider |
| `nist_test.rs` | ECDH vectors on both curves, the generator times the order, invalid scalars, the identity without an encoding, addition against doubling, and invalid points |
| `poly1305_test.rs` | the tag of RFC 8439, an empty message, a partial last block, incremental input, and zero padding |
| `rsa_test.rs` | PKCS#1 v1.5 and PSS signatures, padding and hash mismatches, the length and range of the signature, and refused keys with small, even, or oversized exponents, an even or short modulus, or trailing data |
| `tls12_test.rs` | AES-256-GCM and ChaCha20-Poly1305 known answers, round trips, tampered records, wrong sequence numbers, short and oversized records, lengths, key block shapes, signature schemes, and `extract_keys` |
| `tls13_test.rs` | known answers, round trips, tampered records, wrong sequence numbers, short records, lengths, suite parameters, and `extract_keys` |
| `verify_test.rs` | the signatures of the `CASES` table, modified messages and signatures, malformed keys, PKCS#1 v1.5 against PSS, the `_ABSENT_PARAMS` statics, RSA keys below 2048 bits, ECDSA scalars, a non-canonical Ed25519 `s`, algorithm ids, and the scheme list |
| `x25519_test.rs` | public keys and shared secrets against vectors, the base point 9, the ignored top bit of u, and low-order points |

`tls12_test.rs` and `tls13_test.rs` drive the suites through the
`encrypter` and `decrypter` of rustls with the 12-byte IV `0` to `11` and
check whole encoded records.
