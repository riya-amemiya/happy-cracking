# Hash and crypto

`hash`, `hashid`, `hmac`, `crc32`, and `crc32-forge` compute and identify digests, MACs, and checksums. `rsa` runs RSA and the common attacks on weak RSA keys, `hash-ext` extends a SHA-256 hash without its secret, and `jwt` decodes, analyzes, cracks, and forges JSON Web Tokens. [Hashes and JWT](../architecture/hashes-and-jwt.md) and [Number theory](../architecture/number-theory.md) explain how they work.

```sh
happy-cracking hash md5|sha1|sha256|sha512|all INPUT
happy-cracking hashid identify HASH
happy-cracking hmac md5|sha1|sha256|sha512 INPUT --key KEY
happy-cracking hmac verify-md5|verify-sha1|verify-sha256|verify-sha512 INPUT --key KEY --tag TAG
happy-cracking crc32 compute INPUT
happy-cracking crc32 verify INPUT --checksum CHECKSUM
happy-cracking crc32-forge forge HEX --target CRC
happy-cracking crc32-forge verify HEX --suffix SUFFIX --target CRC
happy-cracking rsa compute-d --p P --q Q --e E
happy-cracking rsa encrypt --m M --e E --n N
happy-cracking rsa decrypt --c C --d D --n N
happy-cracking rsa factorize-n --n N
happy-cracking rsa wiener --n N --e E
happy-cracking rsa small-e --c C --e E
happy-cracking rsa hastad --e E --ciphertexts C1,C2,... --moduli N1,N2,...
happy-cracking rsa common-modulus --n N --e1 E1 --e2 E2 --c1 C1 --c2 C2
happy-cracking rsa pollard-p1 --n N [--b B]
happy-cracking rsa pollard-rho --n N
happy-cracking rsa auto --n N [--e E] [--c C] [--b B] [--fermat-iters COUNT]
happy-cracking hash-ext sha256-extend HASH --original-len BYTES --append DATA
happy-cracking jwt decode TOKEN
happy-cracking jwt analyze TOKEN
happy-cracking jwt crack TOKEN --wordlist FILE
happy-cracking jwt forge-none [TOKEN] [--payload JSON]
happy-cracking jwt confuse TOKEN --key FILE [--alg ALG]
```

Every command prints its result on standard output. A text argument such as `INPUT` or `KEY` is used as its UTF-8 bytes. An error prints `Error:` and its message on standard error, followed by a `Caused by:` section when the message wraps a lower error, such as the parse error under `Invalid number for n`, and the command exits with a failure status.

## hash

`hash md5 INPUT`, `hash sha1 INPUT`, `hash sha256 INPUT`, and `hash sha512 INPUT` print the digest of `INPUT` as one line of lowercase hex. `hash all INPUT` prints the four digests on lines labeled `MD5:`, `SHA1:`, `SHA256:`, and `SHA512:`.

```sh
happy-cracking hash sha256 "password"
happy-cracking hash md5 "hello"
happy-cracking hash sha1 "hello"
happy-cracking hash sha512 "hello"
happy-cracking hash all "hello"
```

`hash all "hello"` prints the digests that the other three examples print one by one:

```
MD5:    5d41402abc4b2a76b9719d911017c592
SHA1:   aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d
SHA256: 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
SHA512: 9b71d224bd62f3785d96d46ad3ea3d73319bfbc2890caadae2dff72519673ca72323c3d99ba5c11d7c7acc6e14b8c5da0c4663475c2e5c3adef46f73bcdec043
```

- An `INPUT` longer than 16777216 bytes is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

## hashid

`hashid identify HASH` names the hash types that `HASH` can be, from its length, its characters, and its prefix. White space around `HASH` is ignored. The command prints `Possible hash types:` and one line `  - NAME` for each candidate, in the order of the table, or `Unknown hash format` when no rule holds.

| `HASH`                                                  | Candidates                                        |
| ------------------------------------------------------- | ------------------------------------------------- |
| 32 hex digits                                           | MD5, MD4, MD2, NTLM                               |
| 40 hex digits                                           | SHA-1, RIPEMD-160                                 |
| 56 hex digits                                           | SHA-224                                           |
| 64 hex digits                                           | SHA-256, RIPEMD-256, Snefru-256, GOST R 34.11-94  |
| 96 hex digits                                           | SHA-384                                           |
| 128 hex digits                                          | SHA-512, Whirlpool, SHA-512/256                   |
| Starts with `$2a$`, `$2b$`, `$2y$`, or `$2x$`           | bcrypt                                            |
| Starts with `$argon2`                                   | Argon2                                            |
| Starts with `$1$`                                       | MD5 Crypt (Unix)                                  |
| Starts with `$5$`                                       | SHA-256 Crypt (Unix)                              |
| Starts with `$6$`                                       | SHA-512 Crypt (Unix)                              |
| 24, 28, 44, or 88 Base64 characters, not all hex digits | MD5, SHA-1, SHA-256, or SHA-512 (Base64)          |
| 16 hex digits                                           | MySQL (old)                                       |
| 41 characters that start with `*`                       | MySQL 5.x                                         |

```sh
happy-cracking hashid identify "5d41402abc4b2a76b9719d911017c592"
```

```
Possible hash types:
  - MD5
  - MD4
  - MD2
  - NTLM
```

- A `HASH` longer than 4096 characters after trimming is refused with `Hash exceeds maximum length of 4096`.

## hmac

`hmac md5 INPUT --key KEY`, `hmac sha1`, `hmac sha256`, and `hmac sha512` print the HMAC tag of the message `INPUT` under `KEY` as lowercase hex. `-k` is the short form of `--key`. A key longer than the block of the hash, 64 bytes for MD5, SHA-1, and SHA-256 and 128 bytes for SHA-512, is replaced by its digest, as HMAC defines.

`hmac verify-md5 INPUT --key KEY --tag TAG`, `verify-sha1`, `verify-sha256`, and `verify-sha512` compute the tag again and compare it with the hex string `TAG` in constant time. `-t` is the short form of `--tag`. They print `ok` when the tags are equal and `mismatch` otherwise. A `TAG` that is not hex, has the wrong length, or is longer than 128 characters prints `mismatch` as well, and is not an error.

```sh
happy-cracking hmac sha256 "message" --key "secret"
happy-cracking hmac verify-sha256 "message" --key "secret" --tag "8b5f48702995c1598c573db1e21866a9b825d4a794d169d7060a03605796360b"
happy-cracking hmac md5 "what do ya want for nothing?" --key "Jefe"
happy-cracking hmac sha1 "what do ya want for nothing?" --key "Jefe"
happy-cracking hmac sha512 "message" --key "secret"
happy-cracking hmac verify-md5 "what do ya want for nothing?" --key "Jefe" --tag "750c783e6ab0b503eaa86e310a5db738"
happy-cracking hmac verify-sha1 "what do ya want for nothing?" --key "Jefe" --tag "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
```

The `md5` example with the key `Jefe` prints `750c783e6ab0b503eaa86e310a5db738`, the `sha1` example prints `effcdf6ae5eb2fa2d27416d5f184df9c259a7c79`, and the `verify-md5` and `verify-sha1` examples print `ok`.

- A `KEY` or an `INPUT` longer than 16777216 bytes is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

## crc32

`crc32 compute INPUT` prints the CRC-32 of `INPUT` as 8 lowercase hex digits. It is the CRC-32 of the reflected polynomial `0xEDB88320`, which gives `cbf43926` for `123456789`.

`crc32 verify INPUT --checksum CHECKSUM` lowercases `CHECKSUM` and compares it as text with those 8 digits. It prints `Match`, or `Mismatch (expected CHECKSUM, got COMPUTED)` with `CHECKSUM` as it was given. A checksum written without its leading zeros never matches.

```sh
happy-cracking crc32 compute "hello"
happy-cracking crc32 verify "123456789" --checksum "CBF43926"
```

The first example prints `3610a686` and the second prints `Match`.

- An `INPUT` longer than 16777216 bytes is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.
- A `CHECKSUM` longer than 8 characters is refused with `Checksum exceeds maximum length of 8`.

## crc32-forge

`crc32-forge forge HEX --target CRC` reads the data as hex and prints, as 8 hex digits, the 4 bytes that give the data followed by them the CRC-32 `CRC`. `HEX` takes upper and lower case digits, white space around it is ignored, and it needs an even number of digits. `CRC` is at most 8 hex digits.

`crc32-forge verify HEX --suffix SUFFIX --target CRC` appends the bytes of the hex `SUFFIX` to the data and prints `Match` when the result has the CRC-32 `CRC`, or `Mismatch (expected TARGET, got ACTUAL)` with both as 8 hex digits. It appends every byte of `SUFFIX`, whatever its length.

```sh
happy-cracking crc32-forge forge "deadbeef" --target "cafebabe"
happy-cracking crc32-forge verify "deadbeef" --suffix "7fd9a5c6" --target "cafebabe"
```

The first example prints `7fd9a5c6` and the second prints `Match`.

- A `HEX` or a `SUFFIX` of more than 33554432 hex digits, which is 16777216 bytes, is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.
- An odd number of digits or a character that is not a hex digit is refused with `Invalid hex input`, with the error of the hex decoder under `Caused by:`.
- A `CRC` longer than 8 characters is refused with `Target exceeds maximum length of 8`, and an empty one or one that is not hex with `Invalid hex target CRC32`.

## rsa

Every number of `rsa` is a decimal integer that is not negative. White space around it is ignored, and it may have at most 4933 digits, which is the length of the largest 16384-bit number. Every value that an operation uses may have at most 16384 bits. A longer argument or a larger value is refused with `NAME exceeds the maximum allowed size of 16384 bits to prevent Denial of Service`, where `NAME` names the value, and text that is not a number with `Invalid number for NAME`.

The subcommands that recover a message `M` print it on three lines: `Decimal: M`, then `ASCII: TEXT` when the big-endian bytes of `M` are printable ASCII characters or spaces, and `Hex: BYTES` with those bytes in hex.

`rsa compute-d --p P --q Q --e E` prints the private exponent `d`, the inverse of `E` modulo `(P - 1)(Q - 1)`. It refuses `P` or `Q` of 0 with `RSA primes p and q must be non-zero`, and an `E` that has no inverse with `Modular inverse does not exist (gcd is G)`.

`rsa encrypt --m M --e E --n N` prints `M^E mod N`. `rsa decrypt --c C --d D --n N` computes `C^D mod N` and prints it as a message. Both refuse an `N` of 0 with `Modulus must be non-zero`.

`rsa factorize-n --n N` factors `N` with Fermat's method, which finds two primes that are close to each other, and prints `p = P` and `q = Q`. It takes at most 1000000 steps. An even `N` gives 2 and `N / 2`. It refuses an `N` of 0 or 1 with `Cannot factorize n <= 1`, and reports `Fermat factorization failed after 1000000 iterations` when the steps run out.

`rsa wiener --n N --e E` recovers a small private exponent with Wiener's attack and prints it. It accepts a candidate only after a test value of 2 survives encryption with `E` and decryption with it. It reports `Wiener's attack failed to recover d` when no candidate passes.

`rsa small-e --c C --e E` prints the integer `E`-th root of `C`, rounded down, as a message. This recovers `M` when `M^E < N`, the case that the help of the subcommand names, because then no reduction modulo `N` took place. The root is not checked to be exact. `E` is a whole number from 1 to 4294967295, and an `E` of 0 is refused with `Exponent e must be non-zero`.

`rsa hastad --e E --ciphertexts C1,C2,... --moduli N1,N2,...` recovers a message that was encrypted with the same small `E` under `E` different moduli. `E` is from 1 to 64, each list has at most 64 comma-separated values, and each list needs at least `E` values, of which the first `E` are used.

- An `E` above 64 is refused with `Exponent e 65 exceeds the maximum allowed of 64 to prevent Denial of Service`, with the given value in place of 65, and a list of more than 64 values with `Hastad ciphertext list exceeds maximum of 64 values to prevent Denial of Service`, or `Hastad modulus list ...` for the moduli.
- Too few values are refused with `Hastad's attack requires at least e=E pairs of (ciphertext, modulus)`, a modulus of 0 with `All moduli must be non-zero`, and two moduli that share a factor with `Modular inverse does not exist (gcd is G)`.
- When the combined value has no exact `E`-th root, the command reports `Hastad's attack failed: e-th root is not exact`.

`rsa common-modulus --n N --e1 E1 --e2 E2 --c1 C1 --c2 C2` recovers a message that was encrypted under the same `N` with two exponents whose GCD is 1. It refuses other exponents with `Common modulus attack requires gcd(e1, e2) = 1, got G`, an `N` of 0 with `Modulus must be non-zero`, and reports `Modular inverse does not exist` when it needs the inverse of a ciphertext that shares a factor with `N`.

`rsa pollard-p1 --n N [--b B]` runs Pollard's p - 1 method with the smoothness bound `B`, 100000 by default and at most 10000000. It starts from `a = 2`, raises `a` to the power `k` modulo `N` for each `k` from 2 to `B`, and stops at the first `k` where `gcd(a - 1, N)` is a factor between 1 and `N`. It prints `p = P` and `q = Q`, and splits an even `N` into 2 and `N / 2`.

- A larger `B` is refused with `Smoothness bound B exceeds the maximum allowed limit of 10000000 to prevent DoS`, and an `N` of 0 or 1 with `Cannot factorize n <= 1`.
- A GCD equal to `N` stops the method with `Pollard p-1 failed: GCD equals n (try smaller bound)`, and a search that ends at `B` without a factor reports `Pollard p-1 failed to factor n with bound B=B`.

`rsa pollard-rho --n N` factors `N` with Pollard's Rho in Brent's variant and, when that gives up, with the elliptic curve method on 64 curves, which finds a prime factor that the first search misses, such as one of 48 bits. It prints `p = P` and `q = Q`. An even `N` gives 2 and `N / 2`. It refuses an `N` of 0 or 1 with `Cannot factorize n <= 1`, and reports `The elliptic curve method failed to factor n` when both searches give up, which they do for an odd prime `N`.

`rsa auto --n N [--e E] [--c C] [--b B] [--fermat-iters COUNT]` tries the attacks in a fixed order and prints the first that succeeds. `E` is 65537 by default, `B` is 100000, and `COUNT` is 1000000. `C` is optional, and with it the command also decrypts the message.

1. small-e, when `C` is given, `E` is from 2 to 32, and `C` has an exact `E`-th root.
2. wiener.
3. fermat, with at most `COUNT` steps and never more than 10000000.
4. pollard-p1, with the bound `B` and never more than 10000000.
5. pollard-rho.
6. ecm, the elliptic curve method on 64 curves.

The output starts with `Method: NAME`, where `NAME` is `small-e (e=E)`, `wiener`, `fermat`, `pollard-p1`, `pollard-rho`, or `ecm`. Then come `p = P` and `q = Q` when the method factored `N`, `d = D` when it found the private exponent, and, when `C` was given and could be decrypted, `m (decimal) = M`, `m (ascii) = TEXT` when the bytes are printable, and `m (hex) = BYTES`. The command refuses an `N` or an `E` of 0 with `Modulus must be non-zero` and `Exponent e must be non-zero`, and reports `All automatic RSA attacks failed` when every attack fails.

```sh
happy-cracking rsa compute-d --p 61 --q 53 --e 17
happy-cracking rsa encrypt --m "123" --e "17" --n "3233"
happy-cracking rsa auto --n "3233" --e "17"
happy-cracking rsa decrypt --c "2557" --d "2753" --n "3233"
happy-cracking rsa factorize-n --n "10403"
happy-cracking rsa wiener --n "256027" --e "36431"
happy-cracking rsa small-e --c "1000000" --e "3"
happy-cracking rsa hastad --e 3 --ciphertexts "2820,2270,8782" --moduli "10403,11663,14351"
happy-cracking rsa common-modulus --n "3233" --e1 "17" --e2 "19" --c1 "2557" --c2 "513"
happy-cracking rsa pollard-p1 --n "1112989" --b 1000
happy-cracking rsa pollard-rho --n "10403"
```

`compute-d` prints `2753`. `auto` finds the factors with Fermat's method and prints:

```
Method: fermat
p = 53
q = 61
d = 2753
```

`decrypt` and `common-modulus` both recover 42, which prints as `Decimal: 42`, `ASCII: *`, and `Hex: 2a`. `factorize-n` prints `p = 101` and `q = 103`, and `wiener` prints `7`. `small-e` prints `Decimal: 100`, `ASCII: d`, and `Hex: 64`, and `hastad` prints `Decimal: 99`, `ASCII: c`, and `Hex: 63`.

## hash-ext

`hash-ext sha256-extend HASH --original-len BYTES --append DATA` runs the length extension attack on SHA-256. `HASH` is `SHA-256(secret || message)` as 64 hex digits, `BYTES` is the length of `secret || message` in bytes, and `DATA` is the text to append. The command prints two lines:

```
New hash:       HEX
Forged suffix:  HEX
```

The forged suffix is the padding that SHA-256 put after `secret || message`, followed by `DATA`. Sending `message` followed by the suffix to a server that hashes its secret in front of what it receives gives the new hash, without knowing the secret.

```sh
happy-cracking hash-ext sha256-extend "<hash>" --original-len 8 --append "admin=true"
```

`<hash>` stands for the 64 hex digits of the original hash.

- A `DATA` longer than 65536 bytes is refused with `Append data exceeds maximum length of 65536 bytes to prevent Denial of Service`.
- A `HASH` longer than 64 characters after trimming is refused with `Original hash exceeds maximum length of 64 hex characters to prevent Denial of Service`, one that is not hex with `Invalid hex in original hash`, and one of another length with `SHA-256 hash must be 32 bytes (64 hex chars), got N`.
- A `BYTES` so large that the bit length of the message no longer fits the 64-bit length field of SHA-256 is refused with `Message length exceeds SHA-256's 64-bit bit-length field`, `Padded original length overflow`, or `Extended message length overflow`.

## jwt

Every `jwt` subcommand that reads a token ignores white space around it and refuses it when it is longer than 65536 bytes, with `JWT exceeds maximum length of 65536 bytes to prevent Denial of Service`. A token needs exactly three parts separated by dots, or it is refused with `Invalid JWT format: expected 3 dot-separated parts`. Each part is base64url without padding, and the header and the payload must be UTF-8 text. Otherwise the command reports `Failed to decode JWT header (invalid base64url)`, `JWT header is not valid UTF-8`, the same two for the payload, or `Failed to decode JWT signature (invalid base64url)`.

`jwt decode TOKEN` prints the header and the payload as text and the signature as hex, on lines that start with `Header:`, `Payload:`, and `Signature:`. It does not verify the signature. Newline, tab, and carriage return are printed as `\n`, `\t`, and `\r`, and every other control character as `U+` and four hex digits, so a token cannot send control sequences to the terminal.

`jwt analyze TOKEN` prints the header and the payload the same way, then `Algorithm: ALG`, where `ALG` is the `alg` of the header or `unknown`, an empty line, and either `No obvious vulnerabilities detected.` or `Potential vulnerabilities:` followed by one line `  [!] WARNING` for each finding.

| Header                                 | Warning                                                                        |
| -------------------------------------- | ------------------------------------------------------------------------------ |
| `alg` is `none` in any case            | `Algorithm is "none" - signature verification is disabled!`                    |
| `alg` is HS256, HS384, or HS512 in any case | `Symmetric algorithm (ALG) - check for algorithm confusion attacks (RS256 -> HS256)` |
| Has `jku`                              | `"jku" (JWK Set URL) header present - possible SSRF or key injection`          |
| Has `x5u`                              | `"x5u" (X.509 URL) header present - possible SSRF or key injection`            |
| Has `kid`                              | `"kid" (Key ID) header present - check for SQL injection or path traversal`    |
| Has `jwk`                              | `"jwk" (embedded key) header present - possible key self-signing attack`       |
| Is not JSON                            | `Invalid JSON header - parsing failed`, alone                                  |

`jwt crack TOKEN --wordlist FILE` tries every line of `FILE` as the HMAC secret of an HS256, HS384, or HS512 token, in parallel on every thread of the machine. `-w` is the short form of `--wordlist`. Lines end at a newline, a carriage return at the end of a line is dropped, and empty lines are skipped. The command prints `Found secret: SECRET`, or `Not found`. When several lines match, it prints one of them.

- A token with another algorithm is refused with `Token algorithm is ALG (need HS256/HS384/HS512 for dictionary crack)`, with `ALG` in upper case.
- A `FILE` that cannot be opened or read is reported with `Failed to open file: FILE` or `Failed to read file: FILE`, and one longer than 268435456 bytes is refused with `Input exceeds maximum size of 268435456 bytes to prevent Denial of Service`.

`jwt forge-none [TOKEN] [--payload JSON]` prints a token with the header `{"alg":"none","typ":"JWT"}`, the payload, and an empty signature, so the token ends with a dot. `-p` is the short form of `--payload`. The payload is `JSON` when `--payload` is given, and otherwise the payload of `TOKEN`. One of the two is required. `TOKEN` is always decoded as a token, so a raw JSON payload goes through `--payload`. The payload is refused when it is longer than 65536 bytes, with `JWT payload exceeds maximum length of 65536 bytes to prevent Denial of Service`, and when it is not JSON, with `Payload is not valid JSON`.

`jwt confuse TOKEN --key FILE [--alg ALG]` forges a token for an algorithm confusion attack. It sets the `alg` of the header of `TOKEN` to `ALG`, keeps the other fields of the header and the payload, and signs the result with HMAC, using the bytes of `FILE`, such as a PEM public key, as the secret. `-k` is the short form of `--key`. `ALG` is HS256, HS384, or HS512 in any case, and HS256 by default.

- Another `ALG` is refused with `Forge algorithm must be HS256, HS384, or HS512`, a header that is not JSON with `Invalid header JSON`, and a header that is JSON but neither an object nor `null` with `JWT header is not a JSON object`.
- A `FILE` that cannot be opened or read is reported with `Failed to open file: FILE` or `Failed to read file: FILE`, and one longer than 1048576 bytes is refused with `Input exceeds maximum size of 1048576 bytes to prevent Denial of Service`.

```sh
happy-cracking jwt decode "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
happy-cracking jwt analyze "eyJhbG..."
happy-cracking jwt crack "eyJhbG..." --wordlist words.txt
happy-cracking jwt forge-none --payload '{"sub":"admin","role":"root"}'
happy-cracking jwt confuse "eyJhbG..." --key public.pem
```

`eyJhbG...` stands for a whole token. The `decode` example prints the header `{"alg":"HS256","typ":"JWT"}`, the payload `{"sub":"1234567890","name":"John Doe","iat":1516239022}`, and the 32 bytes of the signature as 64 hex digits.
