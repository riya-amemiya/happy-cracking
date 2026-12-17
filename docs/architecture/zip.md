# ZIP reader

`hc-zip`, in `crates/tools/zip`, reads ZIP archives held in memory, checks a
password against an encrypted entry, and decrypts and decompresses an entry
with an output limit. `zipcrack` of `hc-crack` runs every attack on it, as
[cracking.md](cracking.md) describes. It takes the AES block cipher from
`aes`, SHA-1 from `hc-digest`, CRC-32 and HMAC from `hc-hash`, and the
DEFLATE decoder from `hc-inflate`, in `crates/search/inflate`, which depends
on no crate and which `hc-internal` re-exports as `hc_internal::inflate`.
Neither crate has `unsafe`.

```mermaid
flowchart TD
    crack["hc-crack zipcrack"] --> lib["lib: Archive, Entry, Method, Encryption, Strength, Error"]
    lib --> cp437["cp437: names that are not UTF-8"]
    lib --> zipcrypto["zipcrypto: Keys, check, Body"]
    lib --> winzip["winzip: Prf, check, decrypt, ctr"]
    lib -- "inflate_prefix" --> inflate["hc-inflate"]
    zipcrypto -- "crc32::fold_byte" --> hash["hc-hash"]
    lib -- "crc32::compute_bytes" --> hash
    winzip -- "hmac::hmac" --> hash
    winzip -- "sha1::compress" --> digest["hc-digest"]
    winzip --> aes["aes"]
    internal["hc-internal::inflate"] --> inflate
```

## Entries

`Archive::parse` takes the bytes and the largest number of entries it
accepts. `find_end` looks for the end of central directory record in the
last 65,557 bytes, from the end backwards, and takes the first record whose
comment ends inside the bytes. When a ZIP64 locator sits right before it,
`Directory::read` takes the entry count, the size, and the offset of the
central directory from the ZIP64 end record, which it looks for at the
offset that the locator records and then right before the locator. A count
above the limit is refused as `Error::TooManyEntries` before any entry is
read.

`Directory::start` takes the central directory at its recorded offset when
the signature is there. Otherwise it takes the central directory that ends
where the end record starts, and the difference between that place and the
recorded offset is the length of a prefix in front of the archive, such as
the stub of a self-extracting archive, which every local header offset is
shifted by.

`Entry::read` reads one central directory header and its extra fields. A
ZIP64 field replaces the uncompressed size, the compressed size, and the
local header offset whose 32-bit values are `0xFFFF_FFFF`, in that order. A
WinZip AES field sets the encryption to `Aes` with its strength and its
version and the method to the one that the field names, and a second one,
or one on an entry whose method is not 99, makes the archive malformed. An
Info-ZIP Unicode Path field of version 1 sets the name when the CRC-32 that
it holds is the CRC-32 of the stored name. The data of an entry is read
from its local header, whose name and extra lengths can differ from those
of the central directory, and holds an `Error` when the local header or the
data cannot be read, so one broken entry leaves the others readable.

`Entry::name` returns the Unicode Path name, or else the stored name as
UTF-8, or else the stored name decoded as code page 437 with the table of
`cp437`, which maps the 128 bytes from `0x80` up and keeps the bytes below
as ASCII.

## Password checks

`Entry::check` reads only the start of the data. For ZipCrypto, `Keys`
holds the three keys of PKWARE's APPNOTE, which `update` folds a byte into
with `crc32::fold_byte` of `hc-hash` and the multiplier `0x0808_8405`. The
keys start from the password, decrypt the 12-byte header, and the last
plain byte is compared with the high byte of the CRC-32, or of the
modification time when flag bit 3 announces a data descriptor, as the
writers do that cannot know the CRC-32 before the data. A wrong password
passes once in 256 tries.

For WinZip AES, the data starts with a salt of 8, 12, or 16 bytes and a
2-byte password verifier, and ends with a 10-byte authentication code. The
verifier is the last 2 bytes of the PBKDF2-HMAC-SHA1 output with 1,000
iterations, after the AES key and the HMAC key. `Prf` hashes the inner and
outer pads of the password once, and every iteration finishes the two
states with one padded block each through `sha1::compress` of `hc-digest`,
so an iteration costs two compressions. `check` computes only the 20-byte
block that holds the verifier, which is block 2 for AES-128, block 3 for
AES-192, and block 4 for AES-256. A wrong password passes once in 65,536
tries.

## Decryption

`Entry::decrypt` takes the password and the largest output, and returns the
output only when every check holds. A WinZip AES entry derives the blocks of
both keys and the verifier, compares the verifier, checks the first 10 bytes
of the HMAC-SHA1 of the encrypted data against the authentication code, and
decrypts with AES in counter mode, whose 128-bit little-endian counter
starts at 1. `ctr` encrypts 32 counter blocks at a time with
`encrypt_blocks`, so the cipher runs on several blocks at once. An AE-2
entry stores no CRC-32, so its output is not checked against one.

A ZipCrypto entry decrypts its data with `Body`, which keeps the keys and
the decrypted bytes and decrypts further on request. In Deflate, the entry
first decrypts up to 256 bytes, then up to 4 KiB and 64 KiB, and decodes
each start with `inflate_prefix` of `hc-inflate`. An invalid start refuses
the password at once, and a stream that ends inside a start is the whole
output, so the rest of the data is never decrypted. A wrong password that
passes the header check therefore costs a few hundred bytes of decryption
instead of the whole entry, which is the common case in a dictionary attack
on a large entry.

```mermaid
flowchart TD
    open["Body::open: decrypt the header, compare the check byte"] -- differs --> none["None"]
    open --> start["decrypt up to 256 B, 4 KiB, 64 KiB"]
    start --> prefix{"inflate_prefix"}
    prefix -- Invalid --> none
    prefix -- Complete --> crc{"CRC-32"}
    prefix -- Truncated --> start
    start -- "no start left that is shorter than the entry" --> finish["decrypt the rest, inflate_prefix with the entry size"]
    finish --> crc
    crc -- differs --> none
    crc -- matches --> some["Some(output)"]
```

A Stored entry is copied when it fits the limit, and a Deflate entry is
decoded with the size of the entry as the expected size, so the output is
allocated once. The CRC-32 of the output comes from `crc32::compute_bytes`
of `hc-hash`, which runs four slice-by-8 states over four 4 KiB lanes of
each 16 KiB block and joins them, as [hashes-and-jwt.md](hashes-and-jwt.md)
describes.

## DEFLATE

`hc-inflate` decodes a raw DEFLATE stream with `inflate` and a zlib stream
with `zlib`, which also checks the header and the Adler-32. `Bits` refills
a 64-bit register eight bytes at a time. `Table` is a two-level Huffman
table with a 10-bit first level. `fast` decodes a literal or a match while at
least eight input bytes and a full match of output room remain, decoding a
second literal in the same step when it fits, and copies matches 16 bytes at
a time, and the checked `step` handles the end of the input and of the
output.

`inflate_prefix` decodes the start of a stream into `Prefix::Complete` with
the output when the final block ends inside it, `Prefix::Truncated` when
decoding stops because the input ran out, and `Prefix::Invalid` when
decoding fails before the last input byte. A refill reads eight bytes while
eight remain and reads the rest of the input otherwise, so every code is
decoded from real bits while eight bytes remain, and a failure there cannot
come from the cut. A stored block cut inside its header or its data marks
the input as read to its end for the same reason. A valid stream cut at any
point is therefore never `Invalid`, while a failure in the last bytes of the
input is reported as `Truncated`.

The output starts with room for the expected size, up to the limit, and
doubles when it fills, so `inflate` starts with 1 MiB, and `inflate_prefix`
with the size that the caller gives.

## Tests

`zip_test.rs` of `hc-zip` writes its archives with the `zip` crate, a
dev-dependency: Stored, Deflate, ZIP64, ZipCrypto, and WinZip AES of each
strength and of both versions, with a prefix in front, with a Unicode Path
field, and with a CRC-32, a method, a name, or a local header changed by
hand. The
ZipCrypto entries that the `zip` crate writes all carry a data descriptor,
so the file builds one ZipCrypto entry without a descriptor byte by byte,
with its own encryptor and CRC-32. A 300,000-byte entry of noise checks the
decryption past every start, and 2,000 wrong passwords check that none of
them gets through.

`src/tests.rs` of `hc-inflate` holds the cases of stored, fixed, and
dynamic blocks, of matches at fourteen periods, of the zlib wrapper, of the inputs
that are refused, and of the three results of `inflate_prefix`, among them
streams cut inside a fixed block, a dynamic header, a stored header, and a
stored body.
