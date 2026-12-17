# Analysis

`hc-analysis`, in `crates/tools/analysis`, holds seven modules that inspect a
text or a file and report on it: `cipherid`, `entropy`, `filetype`,
`frequency`, `hexdump`, `strings`, and `strtools`. Each module has an action
enum and a `run()`, and `UtilitiesCommands` in `main.rs` calls them as the
commands `cipherid`, `entropy`, `filetype`, `frequency`, `hexdump`, `strings`,
and `str`. The crate depends on `hc-encoding` for the hex decoders of
`strings` and `filetype`. `cipherid` reads the statistics of
`frequency`, and `hc-solve` calls `cipherid::analyze`,
`frequency::chi_squared`, and `strtools::reverse`, as
[Solving](solving.md) describes. The options and messages of the commands are
in the user guide [Utilities](../readme/utilities.md).

```mermaid
flowchart LR
    cipherid["cipherid::analyze"] --> ioc["frequency::index_of_coincidence"]
    cipherid --> chi["frequency::chi_squared"]
    strings["strings"] --> hexdec["hc_encoding::hex::decode_hex_with_limit"]
    solve["hc-solve solve"] --> cipherid
    solve --> chi
    chain["hc-solve chain"] --> reverse["strtools::reverse"]
```

| Module | Command | Input | Limit |
| --- | --- | --- | --- |
| `cipherid` | `cipherid analyze` | a text argument | none |
| `entropy` | `entropy analyze` | a text argument | none |
| `filetype` | `filetype identify` | a hex argument or `--file` | the first `MAX_IDENTIFY_BYTES`, 512 bytes |
| `frequency` | `frequency analyze`, `chi-squared`, `ioc` | a text argument | none |
| `hexdump` | `hexdump dump`, `reverse` | a text argument or a dump | `MAX_HEXDUMP_BYTES`, 16 MiB |
| `strings` | `strings extract` | a hex argument or `--file` | `MAX_STRINGS_BYTES`, 16 MiB, and `MAX_EXTRACTED_STRINGS`, 250,000 strings |
| `strtools` | `str reverse`, `ord`, `chr` | a text argument | none |

## cipherid

`cipherid::analyze` trims its input and returns no candidate for an empty
one. Otherwise `detect_formats` and `detect_statistics` each push
`Candidate` values with a `name`, a `confidence` from 0 to 1, and a `reason`,
and the list is sorted by confidence, highest first, and by name among equal
confidences. Every detector that matches adds its candidate, so one input
gets several guesses, and the order tells which fits best.

```mermaid
flowchart TD
    input["input"] --> trim["trim"]
    trim --> empty{"empty"}
    empty -- yes --> none["no candidates"]
    empty -- no --> formats["detect_formats"]
    formats --> stats["detect_statistics"]
    stats --> letters{"20 or more ASCII letters"}
    letters -- no --> english["detect_english"]
    letters -- yes --> ioc["index of coincidence"]
    ioc --> english
    english --> sort["sort by confidence, then name"]
    sort --> print["print_candidates"]
```

`detect_formats` checks the alphabet and the length of the trimmed text.

| Candidate | Condition | Confidence |
| --- | --- | --- |
| `flag / plaintext marker` | a `{`, a `}` after it, and a non-empty prefix of ASCII letters, digits, and `_` | 0.97 |
| `Hex` | 2 or more hex digits, even length | 0.9 with a letter, 0.55 with digits only |
| `Binary` | 8 or more `0` and `1`, whitespace ignored | 0.92 for a multiple of 8 bits, 0.7 otherwise |
| `Morse` | only `.`, `-`, `/`, and space, with a dot or a dash | 0.93 |
| `A1Z26 / decimal` | 2 or more groups of digits split on `-`, space, `,`, `.`, tab, or newline, all from 1 to 26 | 0.9 |
| `Decimal / numeric` | the same groups with a value outside 1 to 26 | 0.6 |
| `Braille` | characters of U+2800 to U+28FF and whitespace | 0.95 |
| `NATO phonetic` | 2 or more tokens, at least 60 percent of them in `NATO_WORDS` | 0.5 plus 0.45 times the ratio |
| `Base58` | 4 or more ASCII letters and digits without `0`, `O`, `I`, and `l` | 0.45 with a non-hex character, 0.2 otherwise |
| `Base32` | 8 or more characters, a multiple of 8, `A` to `Z` and `2` to `7` before `=` padding | 0.82 |
| `Base64` | 4 or more characters, a multiple of 4, the Base64 alphabet before `=` padding | 0.9 with `=`, a lowercase letter, `+`, or `/`, 0.6 otherwise |
| `Base85` | 5 or more characters from `!` to `u` with one that is not a letter or digit | 0.4 |

The flag detector lowercases the prefix it reports, so `FLAG{x}` gives
`contains 'flag{...}' CTF flag marker`, which
`test_uppercase_flag_marker_reason_is_lowercased` pins.

`detect_statistics` counts the ASCII letters. With fewer than 20 it only runs
`detect_english`, because the index of coincidence of a short text says
little. With 20 or more, it computes `frequency::index_of_coincidence`. A
value of 0.058 or more gives `Monoalphabetic (substitution / Caesar / Atbash)
or plaintext` at 0.75, a value of 0.05 or less gives `Polyalphabetic
(Vigenere / Beaufort)` at 0.75, and a value between gives `Polyalphabetic or
short monoalphabetic` at 0.45.

`detect_english` splits the text at every character that is not an ASCII
letter and counts the words found in `COMMON_WORDS`, ignoring case. Two or
more hits give `English plaintext` at 0.6 plus 0.1 for each hit, capped at
0.95. Without two hits, a `frequency::chi_squared` score below 50 gives
`English plaintext` at 0.5.

`run` prints one line for each candidate, `name  (confidence 0.90)  -
reason`. When no candidate reaches `STRONG_THRESHOLD`, 0.3, a line
`No strong match. Showing the top guesses:` comes first. An empty list prints
`No candidates: input is empty.`, which a blank input gives and so does an
input that no detector matches. `solve` uses the same threshold and keeps
only the candidates of 0.3 or more.

## entropy

`entropy::calculate` counts the 256 byte values of the UTF-8 bytes of the
input and returns the Shannon entropy, the sum of `-p * log2(p)` over the
values that occur, in bits per byte. It is 0 for an empty input and at most
8. `entropy::classify` names the range.

| Entropy | Classification |
| --- | --- |
| 7.5 or more | `High (likely encrypted/compressed)` |
| 4.0 to below 7.5 | `Medium (natural language/code)` |
| below 4.0 | `Low (low entropy data)` |

`entropy_test.rs` pins the two bounds with 7.5, 4.0, and 3.99. `run` prints
`Entropy: <value with 4 decimals> bits/byte` and `Classification: <range>`.

## filetype

`filetype identify` takes exactly one of a hex argument and `--file`. Both,
or neither, fail with `Provide exactly one of <input> or --file`, with
`, not both` added when both are given.

The command looks at a prefix and never at the whole file.
`read_identify_prefix` opens the file and keeps what one `read` call returns
into a buffer of `MAX_IDENTIFY_BYTES`, 512 bytes, so a device that never ends,
such as `/dev/zero`, still gives 512 bytes, which
`read_identify_prefix_bounds_device_without_eof` checks.
`decode_identify_hex` trims the argument and cuts it to 1024 characters before
it decodes it, so a long dump decodes only its first 512 bytes. 512 bytes
cover the deepest signature, `ustar` at offset 257, which
`read_identify_prefix_covers_tar_ustar_offset` checks.

`filetype::identify` compares fixed byte strings at fixed offsets and pushes
every `Signature` that matches, with its `name`, `description`, and `offset`.
`CA FE BA BE` pushes both `Java class` and `Mach-O`, because Java class files
and universal Mach-O binaries share it. `RIFF` reads the form type at offset
8 and pushes `WAV`, `WEBP`, `AVI`, or `RIFF` for an unknown form, and a RAR v5
match skips the v4 check.

| Name | Bytes | Offset |
| --- | --- | --- |
| `PNG` | `89 50 4E 47` | 0 |
| `JPEG` | `FF D8 FF` | 0 |
| `GIF` | `GIF87a` or `GIF89a` | 0 |
| `BMP` | `BM` | 0 |
| `ICO` | `00 00 01 00` | 0 |
| `PDF` | `%PDF` | 0 |
| `ZIP` | `50 4B 03 04`, `50 4B 05 06` for an empty archive, `50 4B 07 08` for a spanned one | 0 |
| `GZIP` | `1F 8B` | 0 |
| `BZIP2` | `BZh` | 0 |
| `XZ` | `FD 37 7A 58 5A 00` | 0 |
| `7Z` | `37 7A BC AF 27 1C` | 0 |
| `RAR` | `52 61 72 21 1A 07 01 00` for v5, `52 61 72 21 1A 07 00` for v4 | 0 |
| `ELF` | `7F 45 4C 46` | 0 |
| `PE` | `MZ` | 0 |
| `Java class` and `Mach-O` | `CA FE BA BE` | 0 |
| `Mach-O` | `FE ED FA CE` for 32-bit, `FE ED FA CF` for 64-bit | 0 |
| `MP3` | `49 44 33` for an ID3 tag, `FF FB` for an MPEG frame | 0 |
| `OGG` | `OggS` | 0 |
| `FLAC` | `fLaC` | 0 |
| `WAV`, `WEBP`, `AVI`, `RIFF` | `RIFF`, then `WAVE`, `WEBP`, or `AVI ` at offset 8 | 0 |
| `SQLite` | `SQLite format 3` and a zero byte | 0 |
| `TAR` | `ustar` | 257 |

`run` prints `<name> - <description> (offset <n>)` for each match, or
`No known file type signature matched`. The fuzz target
`fuzz/fuzz_targets/filetype_identify.rs` feeds up to 65,536 bytes to
`identify`.

## frequency

`frequency::analyze` counts characters, not bytes. With `alpha_only`, it
keeps 26 counters and folds every ASCII letter to uppercase, and the total is
the number of letters. Without it, it counts every character, code points
below 256 in an array of 256 counters and the others in a `HashMap`, and the
total is the number of characters. `test_analyze_latin1_as_chars_not_bytes`
checks that `éé` counts as two `é` and not as four bytes. The list holds the
character, its count, and its percentage of the total, sorted by count,
highest first.

The printer shows a table of `Char`, `Count`, `Freq %`, and `English %`. The
last column comes from `ENGLISH_FREQ`, the percentage of each letter in
English text from `E` at 12.7 to `Z` at 0.07, and stays empty for other
characters. `display_char_label` writes a space as `SPACE`, newline, tab, and
carriage return as `\n`, `\t`, and `\r`, and other control characters as
`U+` and four hex digits.

`frequency::chi_squared` counts the ASCII letters, folded to uppercase, and
returns the sum over the 26 letters of `(observed - expected)^2 / expected`,
where the expected count is the `ENGLISH_FREQ` percentage of the letter
count. A lower score is closer to English, and a text without letters gives
infinity. `run` prints the score with `Likely English text` below 50,
`Possibly English text` below 100, and `Unlikely to be English text` above.

`frequency::index_of_coincidence` is the sum of `n * (n - 1)` over the counts
of the 26 letters, divided by `N * (N - 1)` for the letter count `N`, and 0
when `N` is 1 or less. `run` prints the value with 6 decimals and a note when
it lies within 0.01 of 0.0667, the value of English, or of 0.0385, the value
of random text.

## hexdump

`hexdump::dump_bytes` writes 16 bytes on each line in the layout of `xxd`.

```
00000000: 4865 6c6c 6f20 576f 726c 64              Hello World
```

The offset takes 8 lowercase hex digits, or more when it needs more. A colon
and a space follow, then 8 groups of 2 bytes in 4 hex digits separated by
spaces, with spaces in place of the missing bytes of a short last line, then
2 spaces and the bytes as text. A byte from 0x20 to 0x7E shows as itself and
every other byte as `.`. `hexdump dump` dumps the UTF-8 bytes of its argument
through `dump_with_limit`, which refuses an input longer than
`MAX_HEXDUMP_BYTES`, 16 MiB.

`hexdump::reverse` turns a dump back into bytes. It refuses a dump longer
than 8 characters for each byte of the limit before it reads a line. Then
for each line it skips a line that is empty or has no `:`, takes the text
after the first `:` up to the first two spaces in a row, which leaves the text
column out, and reads every hex digit of that part in pairs, skipping the
spaces between the groups. An odd number of digits on a line fails with
`odd number of hex digits`. Before it appends a line, it checks that the
bytes so far and the bytes of the line stay within the limit, so the decoded
size is bounded as well as the text. `hexdump reverse` prints the bytes as
UTF-8 without a newline and fails with `Reversed data is not valid UTF-8`
otherwise. The fuzz target `fuzz/fuzz_targets/hexdump_reverse.rs` feeds up to
65,536 bytes of UTF-8 to `reverse`.

## strings

`strings extract` takes exactly one of a hex argument and `--file`, with the
same messages as `filetype`. A file is read through `take` with one byte
more than `MAX_STRINGS_BYTES`, 16 MiB, and refused when it reaches that byte.
A hex argument is trimmed, refused when it has more than twice
`MAX_STRINGS_BYTES` characters, and decoded with
`hc_encoding::hex::decode_hex_with_limit`. When that decoder fails,
`invalid_strings_hex` decodes the text again with `hc_encoding::hex::decode_hex`
to attach its reason to `Failed to decode input as hex`.

```mermaid
flowchart LR
    source{"hex argument or --file"} --> bytes["bytes, at most 16 MiB"]
    bytes --> enc{"--encoding"}
    enc -- ascii --> ascii["extract_ascii"]
    enc -- utf16le --> utf16["extract_utf16le"]
    enc -- both --> ascii
    enc -- both --> utf16
    ascii --> out["one string per line"]
    utf16 --> out
```

`extract_ascii` returns every run of bytes from 0x20 to 0x7E that is at least
`min_len` bytes long. `extract_utf16le` returns every run of 2-byte units
whose low byte is from 0x20 to 0x7E and whose high byte is 0, at least
`min_len` units long, as the string of the low bytes. The search for the
start of a UTF-16LE run moves one byte at a time, so a run at an odd offset
is found, which `extract_utf16le_from_hex_finds_odd_offset_and_uppercase`
checks. Both refuse a `min_len` of 0 with `min_len must be at least 1`. Both
check the count before each new string and refuse more than
`MAX_EXTRACTED_STRINGS`, 250,000, so input of alternating printable and
unprintable bytes cannot build an unbounded list. With `both`, the ASCII
strings print first and the UTF-16LE strings after them, each list under its
own count limit.

On x86_64, the scans test for SSE2 at run time with
`is_x86_feature_detected!` and then look at 16 bytes per step.
`printable_mask16` subtracts 0x20 from each byte and compares the unsigned
minimum with 0x5E to mark the bytes from 0x20 to 0x7E. `zero_mask16` marks the
zero bytes, and the UTF-16LE scan combines the printable mask of the low
bytes with the zero mask of the high bytes and packs the even bits with
`pack_even_bits16`. `pack_utf16le_lo_sse2` collects the low bytes with
`_mm_packus_epi16`. Other targets, aarch64 among them, use the scalar loops.
The helpers read and write their 16 bytes through `u128` and
`_mm_set_epi64x` or `_mm_cvtsi128_si64`, without pointers. The only `unsafe`
blocks of the crate are the calls into these `#[target_feature]` functions
after the run-time check.
`extract_ascii_matches_scalar_for_simd_tails_and_alignments` and
`extract_utf16le_matches_scalar_for_simd_tails_and_alignments` compare both
paths with a scalar copy in the test file for every length from 0 to 40.

## strtools

`strtools::reverse` reverses the bytes of an ASCII input and the Unicode
scalar values of any other input, so a multibyte character stays whole, which
`test_reverse_unicode_scalars` checks. `ord` writes each character as the
character, `=`, and its code point in decimal, separated by spaces, so `ABC`
gives `A=65 B=66 C=67`. `chr` splits its input at whitespace, parses each part
as a `u32`, and turns it into a `char`. A part that is not a number fails with
`Invalid code point: <part>`, and a number that is no Unicode scalar value,
such as a surrogate, fails with `Invalid Unicode code point: <n>`. The `chain`
operation `reverse` of `hc-solve` calls `strtools::reverse`.
