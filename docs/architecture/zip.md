# ZIP reader

`hc-zip`, in `crates/tools/zip`, reads ZIP archives held in memory, checks a
password against an encrypted entry, and decrypts and decompresses an entry
with an output limit. `zipcrack` of `hc-crack` runs every attack on it, as
[cracking.md](cracking.md) describes. It takes the AES block cipher from
`hc-aes`, SHA-1 from `hc-digest`, HMAC from `hc-hash`, CRC-32 from
`hc-crc32`, the DEFLATE decoder from `hc-inflate`, in
`crates/search/inflate`, which depends on no crate and which `hc-internal`
re-exports as `hc_internal::inflate`, and the number of threads from `hc-par`. Neither `hc-zip` nor `hc-inflate` has
`unsafe`.

```mermaid
flowchart TD
    crack["hc-crack zipcrack"] --> lib["lib: Archive, Entry, Method, Encryption, Strength, Error"]
    lib --> cp437["cp437: names that are not UTF-8"]
    lib --> zipcrypto["zipcrypto: Keys, check, Body"]
    lib --> winzip["winzip: Prf, check, check_lanes, Session, decrypt, inflate, ctr"]
    lib -- "inflate_prefix" --> inflate["hc-inflate"]
    zipcrypto -- "fold_byte" --> crc32["hc-crc32"]
    lib -- "checksum" --> crc32
    winzip -- "hmac::hmac" --> hash["hc-hash"]
    winzip -- "sha1::compress" --> digest["hc-digest"]
    winzip --> aes["hc-aes HybridAes"]
    winzip -- "inflate_pieces" --> inflate
    winzip -- "threads" --> par["hc-par"]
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
with `fold_byte` of `hc-crc32` and the multiplier `0x0808_8405`. The
keys start from the password, decrypt the 12-byte header, and the last
plain byte is compared with the high byte of the CRC-32, or of the
modification time when flag bit 3 announces a data descriptor, as the
writers do that cannot know the CRC-32 before the data. A wrong password
passes once in 256 tries.

For WinZip AES, the data starts with a salt of 8, 12, or 16 bytes and a
2-byte password verifier, and ends with a 10-byte authentication code. The
verifier is the last 2 bytes of the PBKDF2-HMAC-SHA1 output with 1,000
iterations, after the AES key and the HMAC key. `Prf` hashes the inner and
outer pads of the password once, overwrites that padded HMAC key block with
zeros through `fill(0)` plus `black_box`, and every iteration finishes the two
states with one padded block each through `sha1::compress` of `hc-digest`,
so an iteration costs two compressions. `check` computes only the 20-byte
block that holds the verifier, which is block 2 for AES-128, block 3 for
AES-192, and block 4 for AES-256. A wrong password passes once in 65,536
tries.

`Entry::check_lanes` checks `LANES`, 8, passwords and returns one result
for each. It calls `check` for each password, except for a WinZip AES entry
when `Sha1::batched` of `hc-digest` is `true`, which it is on a CPU without
SHA instructions. There `winzip::block_lanes` derives the eight blocks
together. It keeps the inner and outer states of the eight passwords as
five arrays of eight words, and the message of an iteration as 16 such
arrays, whose first five are the previous output and whose others are the
padding of a 20-byte message after one block, so `mac_lanes` runs
`sha1::compress_lanes` twice for an iteration and no byte is copied between
them. After `keyed` it overwrites the eight padded key blocks the same way.
The unit test of `winzip.rs` compares `block_lanes` with `Prf::block`
for each salt length and for passwords up to and above the 64 bytes of a
block, and `zip_test.rs` compares `check_lanes` with `check`.

## Decryption

`Entry::decrypt` takes the password and the largest output, and returns the
output only when every check holds. A WinZip AES entry derives the PBKDF2
blocks of both keys and the verifier through `Derivation`, whose `work` takes
the next block that no thread has taken from an `AtomicUsize` and fills its
`OnceLock`, so every thread that calls it shares the blocks, and whose `keys`
waits for all of them. A `Session` compares the verifier and builds the
`HybridAes` of the AES key. `authentic` checks the first 10 bytes of the
HMAC-SHA1 of the encrypted data against the authentication code with
`hmac::ct_eq`. The data is
decrypted with `apply_ctr_le` of `HybridAes`, AES in counter mode whose
128-bit little-endian counter starts at 1. An AE-2 entry stores no CRC-32, so
its output is not checked against one.

An entry of one piece of 16 KiB, or a machine with one thread, opens the
session with `Session::open`, which derives on the calling thread and on one
more thread for each other block when `hc_par::threads` is above 1, checks
the code, and decrypts on the calling thread before it decompresses. A longer
entry runs `pipeline`. It spawns one thread for the check and enough helpers
that four threads derive the four blocks of AES-256 at once, each of which
calls `work` first, while the calling thread builds the session from `keys`
and runs the lead step. A `Mutex` over the iterator of the pieces hands each
piece with its first counter to the next thread that asks. `decrypt` serves a
Stored entry. Its check thread runs `authentic`, and the lead and up to
`hc_par::threads() - 1` helpers decrypt the pieces. `inflate` serves a
Deflate entry. Its check thread decrypts every piece in order, putting each
finished piece into the `OnceLock` of its place, and runs `authentic` after
the last one. The calling thread meanwhile passes the pieces in order to
`inflate_pieces` of `hc-inflate`, which waits for each piece when it needs
it, so the decryption, the HMAC, and the decompression overlap. Decrypting a
piece takes less than half the time of decompressing it, so one thread keeps
ahead of the decompression, and the two threads leave the other cores of a
machine with two cores and two hardware threads each to the rest of the
system. Once decompression ends, it empties the iterator so that the check
thread stops decrypting. Both return the output only when the authentication
code matches.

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
allocated once. The CRC-32 of the output comes from `checksum` of `hc-crc32`,
which runs four slice-by-8 states over four 4 KiB lanes of each 16 KiB block
and joins them, as [hashes-and-jwt.md](hashes-and-jwt.md)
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

`inflate_pieces` decodes a raw DEFLATE stream that arrives as an iterator of
byte slices, and asks the iterator for the next slice only when `Bits` has
used up the current one, so a caller can hand over each piece as soon as it
exists. `Bits` keeps the iterator beside the current slice. `fast` runs on a
copy of the reader that holds the current slice alone, which `view` makes
and `resume` writes back, so its loop is the same as for a single slice,
and the checked `step` crosses into the next slice through the refill. A
stored block copies its bytes with `read`, which takes them across slices.
It returns the output when the final block ends, and `None` when the stream
is invalid, passes the limit, or ends before the final block.

The output starts with room for the expected size, up to the limit, and
doubles when it fills, so `inflate` starts with 1 MiB, and `inflate_prefix`
and `inflate_pieces` with the size that the caller gives.

## DEFLATE compression

`deflate` in `src/deflate.rs` of `hc-inflate` compresses a slice into a raw
DEFLATE stream, and `zlib_deflate` puts the zlib header and the Adler-32
around it. `hc-internal` re-exports both, and `hc-zip`, which only reads
archives, calls neither.

```mermaid
flowchart LR
    data["input"] --> finder["Finder: hash chains over the last 32 KiB"]
    finder -- "literals and matches" --> tokens["up to 32,768 tokens"]
    tokens --> lengths["lengths: Huffman codes of at most 15 bits"]
    lengths --> size{"smallest of the three"}
    size --> dynamic["dynamic block"]
    size --> fixed["fixed block"]
    size --> stored["stored block"]
    dynamic --> writer["Writer: 64-bit register"]
    fixed --> writer
    stored --> writer
```

`Finder` hashes the four bytes at a position into one of 32,768 slots.
`heads` holds the last position of each slot and `links` the position before
it for each place of the window, so `search` walks from the nearest earlier
position to farther ones. It gives up after 24 positions, at the end of the
window, or once a match is as long as 258 bytes or the rest of the input. It
compares the byte that a longer match needs before it compares the whole
match, eight bytes at a time. When a match is shorter than 32 bytes,
`compress` also searches one byte later, and writes a literal instead of the
match when the later one is longer.

A block ends after 32,768 tokens. `lengths` builds the Huffman tree from two
queues, the sorted weights and the joined nodes, which both stay in order. It
then cuts codes that are too long down to the limit and lengthens shorter
ones until the code is complete again. `Header` writes the code lengths as runs with their own
Huffman code. `block` adds up the bits of the block with its own codes and
with the fixed ones and writes the smaller, or stores the input bytes when
they take less room than both.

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
stored body. The cases of `inflate_pieces` cut streams of fixed, dynamic,
and stored blocks into two pieces at every byte and into pieces of one
byte, put empty pieces between the bytes, end the pieces before the final
block, and pass the limit inside a stored block that spans two pieces. The
cases of `deflate` check the bytes of short streams and the type of the first
block, and decode the streams of matches of every length and at both ends of
every distance code, of a match at the far end of the window and one past it,
of byte counts that follow the Fibonacci numbers, whose codes would pass 15
bits, and of more tokens than one block holds.
