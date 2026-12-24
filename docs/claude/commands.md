# Development Commands

```bash
# Build the project
cargo build --workspace

# Run tests
cargo test --workspace

# Run tests with output
cargo test --workspace -- --nocapture

# Format code (required for CI)
cargo fmt --all

# Run clippy linter (must pass with no warnings)
cargo clippy --workspace -- -D warnings

# Run the CLI
cargo run -- <command>

# Companion binaries in the hrg and hfd packages
cargo run -p hrg --bin hgrep -- <args>
cargo run -p hfd --bin hfind -- <args>

# The re bench of hc-re, which bench.yml runs on the head and the base of a pull request
cargo bench -p hc-re --bench re

# The hc-noise timings, which bench.yml runs on macOS for the head and the base of a pull request
cargo run --release --manifest-path .github/bench/noise/Cargo.toml
```

`.cargo/config.toml` builds every crate for `x86_64-unknown-linux-gnu` with `target-cpu=x86-64-v3`, so the compiler vectorizes loops such as `count` of `hc-memchr` with AVX2 registers. The other searches of `hc-memchr` pick AVX2 at run time and need no flag. Cargo reads that file only when it runs inside the repository, and a `RUSTFLAGS` variable replaces those flags, so add `-C target-cpu=x86-64-v3` to it when setting it on that target.

The commands of the fuzz targets are in [Fuzzing](fuzzing.md).

## CLI Usage Examples

### Encoding

```bash
# Base64
cargo run -- base64 encode "Hello, World!"
cargo run -- base64 decode "SGVsbG8sIFdvcmxkIQ=="

# Base32
cargo run -- base32 encode "Hello"
cargo run -- base32 decode "JBSWY3DP"

# Base58
cargo run -- base58 encode "Hello"
cargo run -- base58 decode "9A8o"

# Base62
cargo run -- base62 encode "Hello"
cargo run -- base62 decode "73XpUgyM"

# Base85 (ASCII85)
cargo run -- base85 encode "Hello"
cargo run -- base85 decode "87cURDZ"

# Base91
cargo run -- base91 encode "Hello"
cargo run -- base91 decode ">OwJh"

# Hex
cargo run -- hex encode "flag{hex}"
cargo run -- hex decode "666c61677b6865787d"

# URL encoding
cargo run -- url encode "hello world&foo=bar"
cargo run -- url decode "hello%20world%26foo%3Dbar"

# Binary
cargo run -- binary encode "Hi"
cargo run -- binary decode "01001000 01101001"

# Morse code
cargo run -- morse encode "SOS"
cargo run -- morse decode "... --- ..."

# A1Z26 cipher (A=1, B=2, ..., Z=26)
cargo run -- a1z26 encode "Hello"
cargo run -- a1z26 decode "8-5-12-12-15"

# Baudot code
cargo run -- baudot encode "hello"
cargo run -- baudot decode "10100 00001 01001 01001 11000"

# Braille
cargo run -- braille encode "Hello"
cargo run -- braille decode "⠓⠑⠇⠇⠕"

# NATO phonetic alphabet
cargo run -- nato encode "hello"
cargo run -- nato decode "HOTEL ECHO LIMA LIMA OSCAR"

# Phone keypad
cargo run -- phone encode "hello"
cargo run -- phone decode "44 33 555 555 666"

# Flag semaphore
cargo run -- semaphore encode "hello"
cargo run -- semaphore decode "2-3 1-6 3-2 3-2 3-6"

# Tap code
cargo run -- tapcode encode "hello"
cargo run -- tapcode decode ". ..... . ..... ... . ... . ... ....."

# Base45 (RFC 9285)
cargo run -- base45 encode "AB"
cargo run -- base45 decode "BB8"

# uuencode
cargo run -- uuencode encode "flag{uu}"

# Quoted-Printable (RFC 2045)
cargo run -- qp encode "café="
cargo run -- qp decode "caf=C3=A9=3D"
```

### Classic Ciphers

```bash
# ROT13
cargo run -- rot13 "Hello"

# ROT47
cargo run -- rot47 "Hello"

# Caesar cipher
cargo run -- caesar encrypt "Hello" --shift 3
cargo run -- caesar decrypt "Khoor" --shift 3
cargo run -- caesar bruteforce "Khoor"

# XOR
cargo run -- xor cipher "48656c6c6f" --key "41"
cargo run -- xor cipher "48656c6c6f" --key "A" --ascii
cargo run -- xor bruteforce "48656c6c6f" --printable
cargo run -- xor keylength "00112233445566778899aabbccddeeff" --max-len 40
cargo run -- xor crack "<hex>" --max-len 40
cargo run -- xor crib "<hex>" --crib "flag{"

# Vigenere cipher
cargo run -- vigenere encrypt "HELLO" --key "KEY"
cargo run -- vigenere decrypt "RIJVS" --key "KEY"
cargo run -- vigenere crack "RIJVSRIJVSRIJVS"
cargo run -- vigenere key-length "RIJVSRIJVSRIJVS"

# Beaufort cipher
cargo run -- beaufort encrypt "HELLO" --key "KEY"
cargo run -- beaufort decrypt "DANZQ" --key "KEY"

# Gronsfeld cipher (numeric Vigenere)
cargo run -- gronsfeld encrypt "HELLO" --key "123"
cargo run -- gronsfeld decrypt "IGOMQ" --key "123"

# Atbash cipher (A↔Z)
cargo run -- atbash transform "HELLO"

# Rail Fence cipher
cargo run -- railfence encrypt "HELLO WORLD" --rails 3
cargo run -- railfence decrypt "HOREL OLLWD" --rails 3
cargo run -- railfence bruteforce "HOREL OLLWD"

# Affine cipher (ax+b mod 26)
cargo run -- affine encrypt "HELLO" --a 5 --b 8
cargo run -- affine decrypt "RCLLA" --a 5 --b 8
cargo run -- affine bruteforce "RCLLA"

# Playfair cipher
cargo run -- playfair encrypt "HELLO WORLD" --key "MONARCHY"
cargo run -- playfair decrypt "CFSUPMOMZPD" --key "MONARCHY"

# Four-square cipher
cargo run -- foursquare encrypt "HELLO WORLD" --key1 "KEYONE" --key2 "KEYTWO"
cargo run -- foursquare decrypt "FYGFHXHQLK" --key1 "KEYONE" --key2 "KEYTWO"

# Hill cipher
cargo run -- hill encrypt "HELLO" --key "6 24 1 13 16 10 20 17 15"
cargo run -- hill decrypt "TFJJZX" --key "6 24 1 13 16 10 20 17 15"

# Bifid cipher
cargo run -- bifid encrypt "HELLO" --key "KEY"
cargo run -- bifid decrypt "CMODH" --key "KEY"

# ADFGVX cipher
cargo run -- adfgvx encrypt "HELLO" --key "default" --transposition-key "KEY"
cargo run -- adfgvx decrypt "DDXDVDFAXF" --key "default" --transposition-key "KEY"

# Columnar Transposition cipher
cargo run -- columnar encrypt "HELLO" --key "KEY"
cargo run -- columnar decrypt "EOHLLX" --key "KEY"

# Baconian cipher
cargo run -- baconian encode "HELLO"
cargo run -- baconian decode "AABBB AABAA ABABB ABABB ABBAB"

# Polybius square
cargo run -- polybius encrypt "HELLO"
cargo run -- polybius decrypt "23 15 31 31 34"

# One-time pad
cargo run -- otp encrypt "Hello" --key "0102030405"
cargo run -- otp decrypt "49676f686a" --key "0102030405"
cargo run -- otp generate 16

# AES-128
cargo run -- aes ecb-encrypt "00112233445566778899aabbccddeeff" --key "000102030405060708090a0b0c0d0e0f"
cargo run -- aes ecb-decrypt "69c4e0d86a7b0430d8cdb78070b4c55a" --key "000102030405060708090a0b0c0d0e0f"
cargo run -- aes cbc-encrypt "00112233445566778899aabbccddeeff" --key "000102030405060708090a0b0c0d0e0f" --iv "00000000000000000000000000000000"
cargo run -- aes cbc-decrypt "7649abac8119b246cee98e9b12e9197d" --key "000102030405060708090a0b0c0d0e0f" --iv "00000000000000000000000000000000"
cargo run -- aes ecb-detect "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff"

# DES/Triple-DES
cargo run -- des encrypt "0123456789abcdef" --key "133457799bbcdff1"
cargo run -- des decrypt "85e813540f0ab405" --key "133457799bbcdff1"
cargo run -- des tdes-encrypt "0123456789abcdef" --key "0123456789abcdef0123456789abcdef0123456789abcdef"
cargo run -- des tdes-decrypt "56cc09e7cfdc4cef" --key "0123456789abcdef0123456789abcdef0123456789abcdef"

# RC4
cargo run -- rc4 cipher "48656c6c6f" --key "4b6579"
cargo run -- rc4 cipher-ascii "Hello" --key "Key"
cargo run -- rc4 sbox --key "4b6579"

# Simple Substitution
cargo run -- substitution encode "Hello" --alphabet "QWERTYUIOPASDFGHJKLZXCVBNM"
cargo run -- substitution decode "Itssg" --alphabet "QWERTYUIOPASDFGHJKLZXCVBNM"
cargo run -- substitution solve "Itssg"

# Enigma I/M3/M4
cargo run -- enigma encrypt "HELLO"
cargo run -- enigma decrypt "ILBDA"
cargo run -- enigma crack "BDZGO" --crib "AAAAA"
```

### Hash / Crypto

```bash
# Generate hashes
cargo run -- hash md5 "password"
cargo run -- hash sha1 "password"
cargo run -- hash sha256 "password"
cargo run -- hash sha512 "password"
cargo run -- hash all "password"

# Identify hash type
cargo run -- hashid identify "5d41402abc4b2a76b9719d911017c592"

# HMAC
cargo run -- hmac md5 "message" --key "secret"
cargo run -- hmac sha1 "message" --key "secret"
cargo run -- hmac sha256 "message" --key "secret"
cargo run -- hmac sha512 "message" --key "secret"
cargo run -- hmac verify-sha256 "message" --key "secret" --tag "8b5f48702995c1598c573db1e21866a9b825d4a794d169d7060a03605796360b"

# CRC32
cargo run -- crc32 compute "hello"
cargo run -- crc32 verify "hello" --checksum "3610a686"
cargo run -- crc32-forge forge "deadbeef" --target "cafebabe"
cargo run -- crc32-forge verify "deadbeef" --suffix "12345678" --target "cafebabe"

# RSA
cargo run -- rsa compute-d --p 61 --q 53 --e 17
cargo run -- rsa encrypt --m "123" --e "17" --n "3233"
cargo run -- rsa decrypt --c "855" --d "2753" --n "3233"
cargo run -- rsa factorize-n --n "3233"
cargo run -- rsa wiener --n "3233" --e "17"
cargo run -- rsa small-e --c "123" --e "3"
cargo run -- rsa hastad --e 3 --ciphertexts "c1,c2,c3" --moduli "n1,n2,n3"
cargo run -- rsa common-modulus --n "3233" --e1 "17" --e2 "257" --c1 "c1" --c2 "c2"
cargo run -- rsa pollard-p1 --n "3233"
cargo run -- rsa pollard-rho --n "3233"
cargo run -- rsa auto --n "3233" --e "17"

# Hash Extension Attack
cargo run -- hash-ext sha256-extend "5d41402abc4b2a76b9719d911017c592" --original-len 8 --append "admin=true"

# JWT
cargo run -- jwt decode "eyJhbG..."
cargo run -- jwt analyze "eyJhbG..."
cargo run -- jwt crack "eyJhbG..." --wordlist words.txt
```

### Cracking

```bash
# Hash cracking
cargo run -- hashcrack dict "5d41402abc4b2a76b9719d911017c592" --wordlist words.txt
cargo run -- hashcrack brute "<hash>" --algo md5 --preset alnum --min-len 1 --max-len 4
cargo run -- hashcrack lookup "5d41402abc4b2a76b9719d911017c592" --table rainbow.txt
cargo run -- hashcrack rule "<hash>" --wordlist words.txt --rules rules.txt
cargo run -- hashcrack mask "<hash>" --mask 'flag{?d?d?d}' --algo md5
cargo run -- hashcrack hybrid "<hash>" --wordlist words.txt --max-digits 4

# ZIP cracking (ZipCrypto or WinZip AES)
cargo run -- zipcrack dict --file secret.zip --wordlist words.txt
cargo run -- zipcrack brute --file secret.zip --charset "0123456789" --min-len 1 --max-len 6
cargo run -- zipcrack mask --file secret.zip --mask 'AB?c?cZ' --charset 01
cargo run -- zipcrack random --file secret.zip --length 4 --count 1000 --charset 0123456789
cargo run -- zipcrack info --file secret.zip
```

### Attack / Recon

```bash
cargo run -- solve run "Khoor" --top 10
cargo run -- portscan parse scan.nmap
cargo run -- portscan scan 127.0.0.1
cargo run -- portscan commons
cargo run -- httpload run http://127.0.0.1:8080/ -n 200 -c 50
```

### Advanced Crypto

```bash
# Elliptic Curve
cargo run -- ec add "1,2" "3,4" --a 1 --b 1 --p 17
cargo run -- ec multiply "1,2" --n 5 --a 1 --b 1 --p 17
cargo run -- ec order "1,2" --a 1 --b 1 --p 17
cargo run -- ec pohlig-hellman "1,2" "3,4" --a 1 --b 1 --p 17 --order 18

# Diffie-Hellman
cargo run -- dh pubkey --g 2 --p 23 --a 6
cargo run -- dh shared-secret --public-key 8 --p 23 --a 15
cargo run -- dh dlog --g 2 --p 23 --target 18 --order 22
```

### Utilities

```bash
# Character frequency analysis
cargo run -- frequency analyze "Hello World"
cargo run -- frequency chi-squared "Hello World"
cargo run -- frequency ioc "Hello World"

# Auto-detect and decode
cargo run -- auto decode "SGVsbG8gV29ybGQ="
cargo run -- auto decode "SGVsbG8=" --recursive

# Shannon entropy analysis
cargo run -- entropy analyze "Hello World"

# Encoding/cipher identification, file type, and strings
cargo run -- cipherid analyze "SGVsbG8gV29ybGQ="
cargo run -- filetype identify "89504e470d0a1a0a"
cargo run -- strings extract --file firmware.bin --min-len 6 --encoding both

# Number theory tools
cargo run -- math gcd 12345 67890
cargo run -- math lcm 12 18
cargo run -- math modinv 3 26
cargo run -- math modpow 2 10 1000

# Prime factorization
cargo run -- primes factorize 84
cargo run -- primes isprime 104729

# String tools
cargo run -- str reverse "hello"
cargo run -- str ord "hello"
cargo run -- str chr "104 101 108 108 111"

# String generation
cargo run -- wordgen random --length 16 --count 1000
cargo run -- wordgen enumerate --charset abc --min-len 2 --max-len 4
cargo run -- wordgen mask 'AB?c?cZ' --charset 01

# Number base conversion
cargo run -- numconv convert 255 --from 10 --to 16
cargo run -- numconv convert ff --from 16 --to 2

# Chain operations
# Ops: base64/32/hex/url/binary-encode/decode, rot13, rot47, reverse, upper, lower
cargo run -- chain run "Hello" --ops "base64-encode,hex-encode"
cargo run -- chain run "48656c6c6f" --ops "hex-decode,reverse"

# Hexdump
cargo run -- hexdump dump "Hello World"
cargo run -- hexdump reverse "00000000: 4865 6c6c 6f20 576f 726c 64              Hello World"

# Bit rotation
cargo run -- bitrot rotl "deadbeef" --bits 1 --width 32
cargo run -- bitrot rotr "deadbeef" --bits 1 --width 32

# Padding
cargo run -- padding pkcs7-pad "deadbeef"
cargo run -- padding pkcs7-unpad "646561646265656604040404" --block-size 8
cargo run -- padding zero-pad "deadbeef" --block-size 8
cargo run -- padding zero-unpad "64656164626565660000000000000000"
```
