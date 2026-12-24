# Byte search

`hc-memchr`, in `crates/search/memchr`, finds the first or the last place of
a byte, the first place of any of two or three bytes, the count of a byte,
and the first place of a substring. It depends on no crate, and its only
`unsafe` code is one block in `x86`, which calls the searches written for
AVX2 once the processor is known to have it, and the ones written for SSE2
otherwise. The prefilters of `hc-re` and `hc-pcre`, as
[regex-engine.md](regex-engine.md) and [pcre.md](pcre.md) describe, the
line splitting of `hc-grep` and `hrg`, as
[searcher-and-printer.md](searcher-and-printer.md) and
[gnu-grep-compatibility.md](gnu-grep-compatibility.md) describe, the line
DFA of `hc-gnu`, the ignore files and globs of `hc-walker`, as
[walker.md](walker.md) describes, and the git configuration reader of
`hc-fs`, as [filesystem-helpers.md](filesystem-helpers.md) describes, call
it, and `hc-internal` re-exports it as `hc_internal::memchr`.

```mermaid
flowchart TD
    lib["lib: memchr, memchr2, memchr3, memrchr, count, frequency"] --> words["lib: short haystacks as words"]
    lib -- "longer haystack on x86_64" --> x86["x86: AVX2 or SSE2, chosen at run time"]
    lib -- "longer haystack elsewhere" --> portable["portable: first block, wide blocks, blocks, last block"]
    lib --> memmem["memmem: Finder"]
    memmem -- "pair" --> freq["frequency"]
    memmem -- "a needle of one byte" --> lib
    memmem -- "32 or more places on x86_64" --> x86
    memmem -- "32 or more places elsewhere" --> places["memmem::portable: short, blocks, dense, batch"]
    x86 --> twoway["TwoWay"]
    places --> twoway
    re["hc-re prefilter, split, columns"] --> lib
    re --> memmem
    pcre["hc-pcre prefilter, vm"] --> lib
    gnu["hc-gnu line DFA, exclude"] --> lib
    gnu --> memmem
    grep["hc-grep searcher, matcher, literal"] --> lib
    grep --> memmem
    walker["hc-walker"] --> lib
    fs["hc-fs gitconfig"] --> lib
    hrg["hrg"] --> lib
    internal["hc-internal::memchr"] --> lib
```

## Vector instructions

A haystack too short for the vector searches is read as 8-byte words on every
target, where a SWAR expression leaves the high bit set in each byte that
matched, and `trailing_zeros` or `leading_zeros` names the first or the last
of them. The target decides which search reads a longer haystack.

### x86_64

`x86` holds the searches as functions with `#[target_feature]`, written once
in the macro `searches!` and expanded into the module `avx2`, whose vectors
hold 32 bytes, and the module `sse2`, whose vectors hold 16. Each call asks
`is_x86_feature_detected!` for AVX2, which reads one cached word and tests a
bit, and is a constant when the build target has AVX2, as the build of this
repository on Linux does through `.cargo/config.toml`. A build for every
x86_64 processor therefore scans with AVX2 where the processor has it.

Safe code can call a function with `#[target_feature]` only from a function
that has the same features. The macro `pick!` calls the two modules from
outside, and its `unsafe` block is sound because an AVX2 function runs only
after the test for AVX2, and every x86_64 processor has SSE2. The modules
themselves are safe code. The intrinsics that compare and combine registers
are safe functions there, and `load` builds a register from the 8-byte words
of an array instead of reading through a pointer, which compiles to one load.
It names the words one by one, because the same load written with a closure
over their indices compiles to five instructions.

`movemask` turns the compare of each byte into one bit of a mask, and
`trailing_zeros` or, for a search from the end, `leading_zeros` names the
place.

### Other targets

`portable` and `memmem::portable` get their speed from loops that the
compiler turns into vector instructions. A loop compares every byte of a
fixed-size array, such as `[u8; 64]`, and folds the results into one `bool`
with `|`, which compiles to compares, a combine, and one mask test for each
16 bytes on aarch64 with NEON. The compiler turns no loop that sets one bit
for each compare into vector instructions, so the place inside a block of 64
that holds a match is the minimum, or for `memrchr` the maximum, over the
block of the offset of each byte that matched, read from a table of the
offsets 0 to 63, which compiles to vector compares, selects, and one
horizontal minimum with no branch. aarch64 has no `movemask`, and a mask built
with NEON from an `and` with the bit of each place and an add across each 8
bytes made `memchr` and `memrchr` of a common byte about 0.65 to 0.85 of the
speed of the table on the macOS arm64 runner of GitHub Actions, so aarch64
uses the table.

## Bytes

`memchr`, `memchr2`, and `memchr3` share one search, which takes a test of a
register on x86_64 and a test of one byte and one of a word elsewhere, and
the length of the haystack picks its path.

| Length | Path |
| --- | --- |
| Below 8 | A loop over the bytes |
| 8 to 15 | The word at the start, then the words after it, the last one overlapping the one before |
| 16 to 31 on x86_64, 16 to 63 elsewhere | One vector test of the first and the last 16 bytes, or of the first and the last 32 bytes from 32 on, which together cover the haystack, then the words |
| 32 and more on x86_64 | The first 32 bytes, blocks of 128 from the first address that is a multiple of 32, blocks of 32, and a last block of 32 that overlaps the one before |
| 64 and more elsewhere | One block of 64 at the start, tested 16 bytes at a time, blocks of 128 from the first address that is a multiple of 64, whose 64-byte halves are tested once the whole block holds a match, blocks of 64, and a last block of 64 that overlaps the one before |

The first block is tested before the others because a match near the start,
such as the end of a short line, is common. On targets other than x86_64, the
first 16 bytes that hold a match give the place from their two words with the
SWAR expression, which costs less than the minimum over 64 bytes. The blocks
after the first start at a multiple of 32 or 64 in memory, so no load crosses
a cache line, and the blocks of 128 make one mask test for all their registers
on a long haystack without a match. On x86_64, a block of 128 that holds a
match gets a 64-bit mask of its first half, and one of its second half when
the first is zero. The loops over the blocks move the start of a slice or an
iterator instead of an index into the haystack, so each load reads from one
register plus a constant. With an index, a build for `x86-64-v3` turns each
AVX2 compare that reads memory into two operations, fewer blocks fit in the
window of the processor at once, and a scan for an absent byte in 120 MB of
text ran at about 0.87 of the speed of `memchr` instead of about 1.
On targets other than x86_64, the window test of `memchr2` and `memchr3`
takes the minimum of the `xor` of a byte with each needle, which is zero only
where one of them matched. The block tests combine the compares with each
needle on every target.

`memrchr` runs the same paths from the end. It tests the last block, 32 bytes
on x86_64 and 64 bytes in steps of 16 elsewhere, moves the end of the next
block to a multiple of 32 or 64 in memory, walks the blocks of 128 and the
smaller ones backwards, and tests the first block, which overlaps the one
after it. Its word tests are exact in every byte, because they take the
highest match of a word, where the shorter expression of `memchr` can mark a
byte above a match.

`count` is the same code on every target, and the compiler picks its vector
instructions from the build target. It adds the result of each compare into
64 counters of one byte, one for each place of a 64-byte block, and adds the
counters into the total after 255 blocks, before one of them can overflow. A
haystack of 1024 bytes or more starts its blocks at a multiple of 64 in
memory. The bytes before the first block and after the last are counted by
words, where an exact SWAR test leaves one bit in each byte that matched, and
one multiplication adds the bits of all the words.

`frequency` ranks a byte by how often it appears in text, from 150 for a
space down to 1 for a byte outside printable ASCII. An upper case letter
ranks a tenth of its lower case letter plus one. The ranks sit in a table of
256 bytes that a `const` block fills, so a rank costs one load. The
prefilters of `hc-re` pick the rarest bytes of a literal with it.

## Substrings

`memmem::Finder::new` keeps the needle and picks two places in it with `pair`,
the place of its rarest byte and the place of the rarest byte that differs
from that one, the one farthest from the first place among equally rare
bytes, because bytes next to each other in a needle tend to occur next to
each other in text too, such as `#[` in Rust source. `find` compares, for each
place of the haystack, the byte at the first place of the needle with the
first rare byte and the byte at the second place with the second, so a
candidate needs both, and only a candidate is compared with the whole needle.

| Needle and haystack | Path |
| --- | --- |
| Empty needle | Matches at 0 |
| Needle of one byte | `memchr` |
| Needle longer than the haystack | No match |
| Fewer than 8 candidate places | A loop over the places |
| 8 to 15 candidate places | Two overlapping words |
| 16 to 31 candidate places | Lanes of 16 places, the last one overlapping the one before |
| 32 or more candidate places on x86_64 | `search`, a block of 32 places, blocks of 128, and a last block of 128 that overlaps the one before, or blocks of 32 below 128 places |
| 32 or more candidate places elsewhere, needle of up to 16 bytes | `short`, blocks of 64 places and a last block of 64 that overlaps the one before, or blocks of 32 below 64 places |
| 32 or more candidate places elsewhere, longer needle | `blocks`, blocks of 64 places and then blocks of 32 |

In a haystack of 32 or more candidate places, a candidate is compared with
the first 16 bytes of the needle as two words under a mask, so a check costs
the same at every candidate for a needle of up to 16 bytes, and a longer
needle compares the rest after them.

A search for a needle of more than 16 bytes counts the bytes that the checks
compare, and once a block finds the count past four times its offset plus
1024, it builds `TwoWay` for the needle and hands it the rest of the haystack,
so `Finder::new` builds no `TwoWay` for a search that never falls back to it.
A haystack in which almost every place is a candidate, such as `xzxz` against
a needle that starts with `xyxy` and ends with `xz`, therefore takes time
linear in its length.

### Places on x86_64

`search` compares both bytes at 32 places from the start and at 128 places in
each block after them, and tests a block of 128 with one `movemask` of the
combined results. A block that holds a candidate gets one 128-bit mask of its
places, and `first` checks their candidates in order. Two masks of 64 places
would add a branch on which half holds the candidate, which the processor
cannot predict. The places after the last block of 128 are read as one block
that overlaps it, whose mask drops the places tested before, so the end of the
haystack costs one more test. `check` loads its two words from the candidate,
or from the last 16 bytes of the haystack, shifted to the candidate, when
fewer than 16 bytes follow it, so it has no branch on the distance to the end.

`batch`, the loop of `find_many`, skips blocks of 128 places without a
candidate and reads the 8192 places from the first block with a candidate on
in blocks of 64. Matches that stand 100 to 400 bytes apart fall into about
every second block of 128, and blocks of 64 read them faster. `batch` stops 16
bytes before the end of the haystack, so `starts` loads the 16 bytes at a
candidate without the shift of `check`.

### Places on other targets

`short` tests a block of 64 places with one vector test of both bytes. A
block that holds a candidate gets the mask of its candidates from `raw`,
which packs the results of four places, two bits apart, into each byte of a
16-byte array and reads that array as one 64-bit word, in which bit `b`
stands for place `(b & 7) * 8 + b / 8` of the block. A loop that sets one
bit for each of 64 compares stays scalar code, because the compiler turns no
such loop into vector instructions. `earliest` checks the candidates in the
order of the bits, skips a place after the earliest match it has found, and
returns that match, so the mask needs no reordering before the checks.
`find_many` writes every match in order, so it takes the mask from `bits`,
which puts the places in order with three steps of a bit matrix transpose.
A candidate less than 16 bytes before the end of the haystack, where the two
words of the check would read past it, goes through `verify`.

When no block of 64 holds a candidate, `short` tests the places after the
last of them as one block of 64 that overlaps the block before, and a
haystack of fewer than 64 places tests its first and its last 32 places.
After a block whose candidates all fail, `short_from` tests the rest of the
blocks of 64 and then the places after them as one overlapping block. When
the candidates that fail outnumber the places read plus 1024 divided by 256,
`dense` picks a third place of the needle with `third`, the first of the
needle unless one of the two takes it, and else the last. When the needle has
one, `dense` tests the three bytes for the rest of the blocks of 64 that end
16 bytes before the end of the haystack, so a haystack in which both rare
bytes are common does not compare the needle at most places.

`blocks` tests blocks of 64 places with one vector test of both bytes and
takes the candidates of a block that holds one from `bits`, in order, and
tests the places after the last block of 64 in blocks of 32, whose
candidates it gathers into a 32-bit mask with one multiplication for each 8
places.

### Many places

`find_many` writes the places of the needle from an offset into a slice,
places where the needle overlaps itself included, and returns how many it
wrote and the offset where the next call goes on. For a needle of up to 16
bytes it starts at the first block that holds a match and reads up to 8192
bytes from there. On x86_64 it looks for that block in steps of 128 places
with the test of `search` and reads blocks of 64 after it. Elsewhere it reads
blocks of 64 with the tests of `short`, and for a needle of one byte it tests
blocks of 64, the lanes of 16 inside a block that holds the byte, and the two
8-byte halves of such a lane with a SWAR test. When a batch finds nothing, and for a longer needle, it writes the next
place that `find` finds. `hc-re` counts the matches of a pattern that is one
literal with it, and keeps the next candidates of a `Substring` prefilter or
of the literal of a split from one batch, as
[regex-engine.md](regex-engine.md) describes.

### Two-way search

`TwoWay` is the two-way algorithm of Crochemore and Perrin. It splits the
needle at its critical factorization, the larger of the maximal suffixes
under the two orders of bytes, and compares the right half and then the
left half. A mismatch in the right half shifts past the byte that differs.
A mismatch in the left half shifts a periodic needle by its period and
remembers the prefix that is known to match, and shifts any other needle
past the larger of its halves. Before a comparison it tests the byte under
the last place of the needle against a set of the low six bits of the bytes
of the needle, and skips the length of the needle when the byte is not in
the set.

## Tests

`crates/search/memchr/src/tests.rs` compares each function with a scan of
every byte or every window, over haystacks of every length below 600 with
the byte at every offset and over random text of small and large alphabets,
and `memchr`, `memchr2`, `memchr3`, and `memrchr` with the byte at every
offset of slices of lengths around 64, 128, 192, and 256 from 64 start
addresses, so every half of a block and every alignment is covered.
It pins a zero byte among bytes of every value, `0xfe` among bytes of
`0xff`, where a test that drops the high bit would also find `0x7f`, and
slices of a larger buffer whose next byte is the needle, so a read past the
end would be seen. It also pins the count of a haystack of one byte on both
sides of the 255 blocks after which the counters are added, the order of
`frequency`, a needle at the end of the haystack, a needle of repeated
bytes after partial matches, a haystack where every other place is a
candidate and a needle of 1001 bytes that differs from the haystack only in
its last byte, which both go through `TwoWay`, the empty needle, a needle
longer than the haystack, and a clone of a `Finder`. It compares the places
that `find_many` writes, with room for 1, 3, and 64 places, with a scan of
every window from two offsets, and pins an absent needle, a long haystack
whose places each appear once, and a call with no room.

On x86_64, `a_processor_without_avx2_gives_the_same_results` sets a flag of
its thread that makes `x86` pick the SSE2 searches, and runs the tests of the
searches again, so a run on a processor with AVX2 covers both modules. The
`portable (macos-arm64)` job of the CI runs the tests on `portable` and
`memmem::portable`.
