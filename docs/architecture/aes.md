# AES

`hc-aes`, in `crates/crypto/aes`, implements the AES block cipher of FIPS-197
with keys of 128, 192, and 256 bits. It has no dependency and no `unsafe`, so
it cannot call the AES instructions of the processor, and its three types
compute the rounds with ordinary integer operations that LLVM turns into
vector instructions where it can.

- `Aes` runs blocks in a bitsliced form, 8, 16, 32, or 64 at a time, and runs
  in constant time. Its `Keystream` encrypts the counter blocks of one nonce
  for counter mode, 32 or 128 at a time.
- `TableAes` reads lookup tables indexed by bytes of the state, one block at
  a time or four side by side, and chains the blocks of CBC encryption
  itself.
- `HybridAes` runs two bitsliced passes of eight blocks side by side with one
  or two table blocks, on the processors where that finishes long runs of
  blocks sooner than `TableAes`, and hands the blocks to `TableAes` on the
  others.

`hc-zip` decrypts WinZip AES entries with `apply_ctr_le` of `HybridAes`,
counter mode over a 128-bit little-endian counter. `hc-tls-provider` computes
AES-GCM with `Aes` and its `Keystream`, as [tls-provider.md](tls-provider.md)
describes. `aes_cipher` of `hc-symmetric` runs the ECB and CBC modes of the
`aes` command with `HybridAes` and `TableAes`, as
[Symmetric ciphers](symmetric-ciphers.md) explains.

```mermaid
flowchart TD
    winzip["hc_zip::winzip"] --> hybrid["HybridAes"]
    gcm["hc_tls_provider::gcm"] --> aes
    gcm --> stream["Keystream"]
    command["hc_symmetric::aes_cipher"] --> hybrid
    command --> table
    hybrid --> table["TableAes"]
    hybrid --> keys["fixslice::RoundKeys"]
    aes["Aes"] --> keys
    stream --> keys
    keys --> wide["wide, 32 blocks"]
    keys --> sliced["sliced, 128 counter blocks"]
    keys --> sbox["sbox::forward, sbox::inverse"]
    wide --> sbox
    sliced --> sbox
    keys --> schedule["table::expand_key"]
    table --> schedule
    table --> tables["TABLES"]
```

## Key schedule

`table::expand_key` takes a key of 16, 24, or 32 bytes and a `SubWord`
function, and returns the number of rounds, 10, 12, or 14, and the round keys
as up to `MAX_WORDS`, 60, little-endian words, or `None` for any other length.
It follows section 5.2 of FIPS-197: every `nk`-th word passes through
`RotWord`, `SubWord`, and the round constant, which `xtime` doubles in
GF(2^8), and a 256-bit key also passes the fourth word of each group through
`SubWord`. `TableAes` passes a `SubWord` that looks up the S-box, and the
bitsliced keys pass `sbox::sub_word`, which runs the S-box circuit on the four
bytes, so the key schedule of `Aes` reads no table either. All three types
start from it, so a key that one type accepts the others accept too.

## Aes

`fixslice::RoundKeys` holds the state of eight blocks as eight bit planes of
16 lanes, one lane for each byte of a block, at `4 * column + row`. Bit `b` of
lane `l` of plane `p` is bit `p` of byte `l` of block `b`. `transpose` moves
the eight blocks into that form and back with three rounds of bit swaps
across the eight bytes of each lane. Each operation on a plane is a loop over
its 16 lanes of `u8`, written so that LLVM can compile it to 128-bit vector
instructions of SSE2 and NEON.

`sbox::forward` computes the S-box on the eight planes with a circuit of 113
gates, 81 XOR and 32 AND, OR, or AND-NOT, and `sbox::inverse` computes the
inverse S-box with 127 gates, 93 XOR and 34 AND. `forward` is generic over the
word that holds a plane, `u8` lanes here, `u32` words in `wide`, `sliced`, and
`sub_word`, and `u16` in the heads of `sliced`. It takes each input byte XORed
with `INPUT_MASK`, `0x9c`, and returns the S-box XORed with `OUTPUT_MASK`,
`0xbd`. Under those masks 21 of the nonlinear gates take one input inverted
and 7 turn into OR, so an AND-NOT and the XOR after it compile to one `BCAX`
instruction on Apple Silicon and an AND-NOT to one `PANDN` on SSE2.
`ShiftRows` and `MixColumns` map a mask that is the same in every byte to
itself, so the encryption round keys carry the masks: the first adds
`INPUT_MASK`, each middle key `INPUT_MASK ^ OUTPUT_MASK`, and the last
`OUTPUT_MASK`. The constant `0x63` of the affine map is XORed into every round
key but the first instead of into the state, so neither circuit needs a NOT
of its own.

`ShiftRows` is never applied to the state. After round `r`, row `j` lies `j·r`
positions short of where FIPS-197 has it, and the whole state is rotated by
the number of columns in `FRAMES[r]`, because `mix` takes the
neighbouring columns of `MixColumns` from three lane permutations whose shifts
depend on `r % 4`. `place` lays out the round key of round `r` in the same
positions and also spreads each bit of a key byte over the eight blocks.
After the last round, row `j` lies `j·rounds` positions short. That is a
multiple of four for the 12 rounds of AES-192 and two positions in the odd
rows for the 10 rounds of AES-128 and the 14 rounds of AES-256, so
`swap_odd_rows` exchanges the two halves of the odd rows when `rounds % 4` is
2, and `unframe` then undoes the rotation. Decryption runs the rounds
backwards with `unmix`, which picks the instance of `inverse_round` for
`round % 4`. It multiplies every column by `5 + 4x^2`, which turns
`MixColumns` into `InvMixColumns`, and then mixes the columns as `mix` does,
with the lane permutations of both steps written out by a macro. Its round
keys are built by `inverse` the first time a key decrypts, in a
`OnceLock<Box<Schedule>>`, so a key that only encrypts never builds them.

`Aes::decrypt_blocks` runs full passes of eight blocks and pads the last pass
with zero blocks. `Aes::encrypt_blocks` runs pairs of 32-block passes over
each 64 blocks, then 32-block passes, and pads a rest of 25 to 31 blocks into
one more 32-block pass, as the next section describes. A smaller rest runs in
passes of eight blocks, and on aarch64 in passes of 16 through `encrypt_two`,
which feeds the 32 lanes of two eight-block states to one S-box call, with a
rest of 9 to 15 blocks padded into one such pass. The lanes are permuted with
indices fixed at compile time, and no step reads memory at an address that
depends on the key or the data or branches on them.

## 32 blocks in 32-bit lanes

`wide` holds 32 blocks as four groups of eight. A state is four columns, and
a column is eight bit planes of one `u32` for each group. Byte `r` of the
word of plane `p`, group `g`, and column `c` holds bit `p` of byte `4c + r` of
the eight blocks of group `g`, one block in each bit, which is the bit order
of `fixslice` with the four rows of a column in one word. A plane of a column
over the four groups is 128 bits, one vector register of SSE2 or NEON.
`load` and `store` move the blocks in and out with three rounds of bit swaps
across the eight words of a group. In `mix` the next row of a column is the
word rotated by 8 bits and the row after it the word rotated by 16, so
`MixColumns` costs rotations instead of lane permutations, and the
neighbouring columns follow the same frames as in `fixslice`. `spread` turns
each placed round key of `RoundKeys` into the words of the four groups, and
`RoundKeys` builds these keys in a `OnceLock<Box<[wide::Key; MAX_ROUNDS + 1]>>` the first
time a call reaches a 32-block pass. `rounds` is the one copy of the round
loop for one state and for a pair of states, kept out of line so that its
S-box and its mixing stay inlined in it.

## Counter keystreams

`Aes::keystream` takes a 12-byte nonce and returns a `Keystream`, whose `fill`
writes the encryption of the counter blocks from a given counter on, each the
nonce followed by the counter as a big-endian `u32` that wraps after
`u32::MAX`. Counter blocks of one nonce share their first 12 bytes, the first
three columns of the state, and the passes of the keystream compute those
bytes once instead of once for each block.

- `wide::head` adds the first round key to the three nonce columns and runs
  their S-box once for each `Keystream`. Each 32-block pass then adds the
  first key and runs the first S-box on the counter column alone.
- `sliced` holds 128 blocks as 16 bytes of eight planes of 128 bits, one
  block in each bit. A run of 128 counters that starts at a multiple of 128
  differs only in the low seven bits of byte 15, whose planes are the fixed
  `PATTERNS` of the block indexes, so the first S-box runs on that byte
  alone. `MixColumns` of the first round carries the counter into the first
  column only, so the second S-box runs on four bytes, and `Head` holds the
  other three first-round bytes of that column and the 12 bytes after the second S-box
  of the other columns. `sliced::head` computes them with the S-box circuit on
  `u16` planes of the 16 bytes, once for each run of 256 counters, which share
  every byte but the last. The rounds from the third on run on all 16 bytes,
  and `store` takes the last `ShiftRows` through `source`, turns the planes
  back into blocks, and adds the last round key. `RoundKeys` builds the keys
  of `sliced`, the masked key bytes of each round and their bits spread to
  whole words, in a `OnceLock` the first time a keystream reaches a 128-block
  pass.

`fill` runs a whole run of 128 counters through `sliced` and copies the part
from the first counter on when the first counter is not a multiple of 128
but lies 1 to 32 counters into its run and the request reaches the end of the
run, as AES-GCM does when it starts at counter 1. It then runs the runs of 128
that follow from a multiple of 128 through `sliced`, the next multiples of 32
through `wide`, and the last 0 to 31 counter blocks through `encrypt_blocks`.
A `Keystream` keeps both heads between calls and computes a new `sliced`
head only when the counter reaches another run of 256. The counters and the
nonce choose no address and no branch that depends on the key, so the
keystream runs in constant time as `Aes` does.

## TableAes

The tables are built at compile time by `const fn` and live in one `static`,
`TABLES`, so every function reads the same copy. `forward_sbox` takes the
inverse of each byte in GF(2^8) as its 254th power and applies the affine map
of FIPS-197, and `inverse_sbox` inverts the result. `ENCRYPT[r]` holds, for
each byte `s`, the column `2S(s), S(s), S(s), 3S(s)` rotated left by `8r`
bits, and `DECRYPT[r]` the column `14I(s), 9I(s), 13I(s), 11I(s)` of the
inverse S-box `I` rotated the same way. The four rotations take 4 KiB of
read-only data for each direction and save three rotations in every column
of every round.

`TableAes::encrypt_block` loads the block as four little-endian column words
and XORs the first round key into them. Each middle round computes a new
column as `ENCRYPT[0]` of the low byte of one column, `ENCRYPT[1]` of the
second byte of the next, `ENCRYPT[2]` of the third byte of the one after, and
`ENCRYPT[3]` of the high byte of the last, XORed with the round key word,
which performs `SubBytes`, `ShiftRows`, `MixColumns`, and `AddRoundKey` in 16
lookups per round. The last round looks up the S-box alone, since it has no
`MixColumns`. `cbc_encrypt_blocks` keeps the chaining value in four words
from one block to the next and writes the last ciphertext back as the next
IV.

`TableAes::new` also builds the round keys of the equivalent inverse cipher
of section 5.3.5 of FIPS-197: the round keys in reverse order, with
`InvMixColumns` applied to all but the first and the last by
`inverse_mix_word`, which multiplies each byte by 9, 11, 13, and 14 with
`xtime`. `decrypt_block` then runs the same loop as `encrypt_block` with
`DECRYPT`, the columns taken in the order of `InvShiftRows`, and the inverse
S-box in the last round.

`TableAes::encrypt_blocks` and `decrypt_blocks` run groups of four blocks
through each round together, and the blocks after the last full group one at
a time. Within a group, `paired_round` keeps each state as 16 bytes and reads
`paired_encrypt` or `paired_decrypt`, 64-bit copies of `ENCRYPT` and
`DECRYPT` with each entry in the low half for an even column and in the high
half for an odd one. The 16 lookups of a round then XOR into two 64-bit words,
the first and the second column in one and the third and the fourth in the
other, which are stored back as the 16 bytes of the new state. The 64-bit
tables take 16 KiB for each direction.

The addresses that the lookups read depend on the key and the data, so the
time of a block depends on the cache.

## HybridAes

The bitsliced passes keep the vector units busy, and the table lookups keep
the load units and the scalar units busy, so running both at once can finish
more blocks than either alone. `RoundKeys::encrypt_pair_with` and
`decrypt_pair_with` run two bitsliced passes of eight blocks in lockstep, the
S-box of one and then of the other and the same for the mixing, and, inside
the same loop over the rounds, one round of `TableAes::round_split` or
`inverse_round_split` on `K` more blocks. Two passes give each processor core
two independent chains of vector instructions, so one runs while the other
waits on the results of its last step. `HybridAes` splits the blocks into
groups of `2 * 8 + EXTRA`, where `EXTRA` is 1 on x86_64 and 2 on aarch64,
and runs the blocks that do not fill a group through
`TableAes::encrypt_blocks` or `decrypt_blocks`.

`plan` decides once per process, in a `OnceLock`, whether `encrypt_blocks`
and `decrypt_blocks` take the pairs or hand every block to `TableAes`. On
x86_64 it reads the vendor, the family, and the model through `cpuid`. AMD
and Hygon processors before family `0x1a` pair both directions, Intel
processors of family 6 with model `0x6a` or `0x6c`, the Ice Lake Xeons, pair
encryption only, and every other x86_64 processor uses `TableAes` alone.
aarch64 pairs both directions, and other architectures use `TableAes` alone.
A build with `--cfg fuzzing`, which `cargo fuzz` passes, leaves the `cpuid`
path out and uses `TableAes` alone on x86_64, because the toolchain of the
ClusterFuzzLite image still declares `__cpuid` an unsafe function.
The choice follows timings of 4095 blocks in one process on the runners of
CI. The pairs finished sooner in both directions on the AMD EPYC 7763 and
9V74, of family `0x19`, and on Apple M1, and for encryption on the Xeon 8370C,
an Ice Lake. On the EPYC 9V45, of family `0x1a`, on the Xeon 8573C, 6973P,
and 6975P, and for decryption on the 8370C, `TableAes` alone was as fast, or
the pairs gained less than the time that building the bitsliced keys and
running their code for the first time in a process cost.

`HybridAes::new` builds only the `TableAes` and keeps the key. It builds the
bitsliced round keys in a `OnceLock<Box<RoundKeys>>` the first time a call
fills a group, so a caller that encrypts or decrypts fewer blocks than a
group, or does so on a processor that does not pair, pays for the table keys
alone, and the
bitsliced keys of about 2 KiB live on the heap instead of the stack of the
caller.

`apply_ctr_le` XORs its input with the encryption of the counters `counter`,
`counter + 1`, and so on, each written as 16 little-endian bytes. Counters
that differ only in their low byte share the other 15 bytes, so the state
after the first round differs only in the first byte of the first column,
and after the second round only through the four table lookups that the
first column feeds. `table::Counters` computes, once for each run of 256
counters, the first-round column without that byte and the four second-round
columns without those lookups, and then finishes the second round of each
counter with one lookup for the first round and four for the second.
`RoundKeys::encrypt_counters_with` places the second-round states of eight
counters in the bitsliced layout that `FRAMES[2]` and two shifts give, which
takes the even rows of each column from the next column and the odd rows from
the column before, XORs `INPUT_MASK` into every byte, because the table rounds
leave the state without the mask that the masked round keys would have added,
and runs one bitsliced pass and `K` table blocks from the third round. A group
of `apply_ctr_le` is eight bitsliced and four table blocks on every processor,
which `zipcrack` on WinZip AES entries ran faster than six table blocks on the
x86_64 runner of CI and as fast on the Apple Silicon runner, and blocks that
do not fill a group run through the table rounds from the third round one at
a time.

The table blocks make `HybridAes` depend on the cache as `TableAes` does.
`zipcrack` decrypts an archive with passwords that it tries itself, and the
`aes` command takes its key and data from the command line of the person who
runs it, so neither has a secret to hide from the machine it runs on.

## Tests

`crates/crypto/aes/tests/table_test.rs` encrypts and decrypts the examples of
appendix C of FIPS-197 for the three key lengths with `TableAes`, and with
`Aes` on three copies of the block. It checks that `Aes` and `TableAes`
refuse keys of 0, 15, 17, 20, 31, 33, and 64 bytes, compares
`HybridAes::encrypt_blocks`, `HybridAes::decrypt_blocks`,
`TableAes::encrypt_blocks`, and `TableAes::decrypt_blocks` with `TableAes`
one block at a time on every run from 0 to 60 blocks for each key length, and
checks that `cbc_encrypt_blocks` chains the blocks as CBC does and returns the
last ciphertext as the next IV. It also compares `apply_ctr_le` with
`TableAes` encrypting each counter on inputs of 0 to 4,100 bytes, from
counters that cross a run of 256 and that wrap past the largest 128-bit
value. `aes_test.rs` checks `Aes` against the FIPS-197 examples and the ECB
vectors of NIST for the three key lengths, and compares with `TableAes` every
run from 1 to 20 blocks and runs of 24 to 130 blocks, which reach the
16-block, 32-block, and 64-block passes and their padded rests.
`keystream_test.rs` compares `Keystream::fill` with `TableAes` encrypting each
counter block for the three key lengths, from counters 1 to 32 into a run of
128, from multiples of 128, from counters past the first 32 of a run, and
across the wrap after `u32::MAX`, and fills one `Keystream` from consecutive
and distant counters so that it keeps and replaces its heads. `zip_test.rs`
of `hc-zip` checks the WinZip AES entries of each strength, and `gcm_test.rs`
of `hc-tls-provider` checks AES-GCM over every length class of its keystream
and its GHASH.
