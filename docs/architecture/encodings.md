# Encodings

`hc-encoding` in `crates/crypto/encoding` holds the 20 encoders and decoders
of the encoding commands. Each module declares an action enum that derives
`hc_args::Subcommand`, a `run` function that prints the result with `println!`,
and the `encode` and `decode` functions that other crates call.
`EncodingCommands` in `crates/app/happy-cracking/src/main.rs` holds one
variant per module and hands the action to the `run` of that module, which
`crates/app/happy-cracking/src/crypto/mod.rs` re-exports as
`happy_cracking::crypto::<module>`. [Encoding](../readme/encoding.md) is the
user guide of the commands.

Besides `hc-args` for its action enums and `hc-error` for its errors, the
crate depends on `hc-bigint` of the workspace. Base58 and Base62 go through
its `BigUint`, which [Big integers](bigint.md) describes. Every other
encoding is written in the crate. `hc-symmetric`, `hc-analysis`, `hc-solve`, `hc-hash`, and `hc-net`
depend on `hc-encoding`.

```mermaid
flowchart LR
    arg["Positional argument"] --> run["run of the module"]
    run --> enc["encode"]
    run --> dec["decode"]
    enc --> out["println!"]
    dec --> bytes["Decoded bytes"]
    bytes --> utf8{"Valid UTF-8"}
    utf8 -- yes --> out
    utf8 -- "no, base45" --> lossy45["(lossy) and from_utf8_lossy"]
    utf8 -- "no, uuencode and qp" --> lossy["from_utf8_lossy"]
    utf8 -- "no, base32, base58, base62, base85, base91, binary, hex" --> err["Decoded data is not valid UTF-8"]
```

`base45`, `uuencode`, and `quotedprintable` encode a `&[u8]` and decode to a
`Vec<u8>`, and their `run` prints bytes that are not UTF-8 through
`String::from_utf8_lossy`, with `(lossy) ` in front for Base45. The other
modules encode a `&str` and decode to a `String`, and the byte decoders among
them refuse bytes that are not UTF-8. The text codes build their output from
`char` values, so it is always UTF-8.

## The base-N family

| Module | Alphabet | Unit | Padding and leading zeros | Input limit |
| --- | --- | --- | --- | --- |
| `base32` | `A` to `Z`, `2` to `7` | 5 bits per character | `=` up to a multiple of 8 characters | None |
| `base45` | `0` to `9`, `A` to `Z`, space, `$%*+-./:` | 2 bytes to 3 characters, a last byte to 2 | None | None |
| `base58` | `1` to `9` and the letters without `I`, `O`, and `l` | The whole input as one `BigUint` | One `1` per leading zero byte | `MAX_BASE58_BYTES`, 65536 bytes |
| `base62` | `0` to `9`, `A` to `Z`, `a` to `z` | The whole input as one `BigUint` | One `0` per leading zero byte | `MAX_BASE62_BYTES`, 65536 bytes |
| `base64` | `A` to `Z`, `a` to `z`, `0` to `9`, `+`, `/` | 3 bytes to 4 characters | `=` up to a multiple of 4 characters, as in `SGVsbG8=` for `Hello` | None |
| `base85` | `!` to `u`, and `z` | 4 bytes to 5 characters | `z` for a group of four zero bytes | None |
| `base91` | 91 characters, listed below | 13 or 14 bits to 2 characters | None | None |

Base32 moves the input through a 32-bit buffer one byte at a time and writes
one character for every 5 bits. `encode` allocates
`bytes.len().div_ceil(5) * 8` bytes of `=` and overwrites them from the
front, so the padding needs no second pass. `decode` skips `=` wherever it
appears, looks every other byte up in the 256-entry `DECODE_LUT`, refuses a
byte outside the alphabet with `Invalid base32 character`, and drops the bits
left after the last whole byte. The table holds the uppercase letters only,
so lowercase input is refused.

Base45 follows RFC 9285. Two bytes form `n = 256 * a + b`, which is written
as the three digits `n % 45`, `(n / 45) % 45`, and `(n / 45 / 45) % 45`, and
a last single byte is written as two digits. `decode` refuses a group of
three digits above `0xFFFF`, a last group of two digits above `0xFF`, and a
last group of one character with
`Invalid Base45 length: trailing group must be 2 characters`. It trims its
input first, and space is digit 36 of `ALPHABET`, so a space at either end
of an encoded text is removed before the text is read.

Base58 and Base62 read the whole input as one big-endian `BigUint` and write
it with `to_radix_be`. The number loses the leading zero bytes, so `encode`
writes one zero digit for each of them in front, `1` for Base58 and `0` for
Base62, and `decode` counts the leading zero digits and puts that many zero
bytes in front of the bytes of the number. Both conversions run over the
whole input at once, so `check_base58_input_len` and
`check_base62_input_len` refuse more than `MAX_BASE58_BYTES` and
`MAX_BASE62_BYTES`, 65536 bytes each, with
`Input exceeds maximum size of 65536 bytes to prevent Denial of Service`.
`run` checks the argument before it calls `encode`, and `decode` checks its
input after trimming it, so whitespace around a valid text does not count, as
`decode_trims_before_length_check` in both test files requires. The library
`encode` functions have no limit. `decode_rejects_oversized_input` and
`run_rejects_oversized_encode_input` require the refusal to come within
100 ms, before any `BigUint` conversion.

The `base64` module encodes and decodes through `hc-base64` in
`crates/search/base64`, a crate with no dependencies that works on bytes and
returns its own `Error`. `hc_base64::encode` writes each group of 3 bytes as
4 characters, looking each half of the 24 bits up in a table of the 4096
pairs of letters, and a last group of 1 or 2 bytes as 2 or 3 characters
followed by `==` or `=`. `hc_base64::decode` drops one `=` or two at the end,
looks each character up in a table of the 256 byte values, packs each group
of 4 into 3 bytes, and checks the characters once after the loop, so a valid
text takes no branch per group. It accepts a last group of 2 or 3 characters
with or without its padding, and refuses a character outside the alphabet as
`Byte`, an `=` before the end as `Padding`, 1 character after the groups of 4
as `Length`, and bits after the last byte that are not zero as
`TrailingBits`.

`hc_encoding::base64::decode` trims its input, refuses a length that is not a
multiple of 4 before it calls `hc_base64::decode`, so its padding stays
required, and refuses bytes that are not UTF-8. A refusal of the length or of
`hc_base64::decode` reads `Failed to decode Base64`, with the error of
`hc-base64` written as `Invalid Base64 character`, `Invalid Base64 padding`,
`Invalid Base64 length` and the length, or `Invalid Base64 trailing bits`.

`encode_url_safe` and `decode_url_safe` are base64url without padding, which
`jwt` in `hc-hash` uses. They replace `+` and `/` with `-` and `_`, and a last
group of 1 or 2 bytes becomes 2 or 3 characters with no `=`.
`decode_url_safe` returns the bytes without a UTF-8 check and does not trim.
It refuses `=`, `+`, `/`, and every other character outside its alphabet, a
length that leaves 1 character after the groups of 4, and bits after the last
byte that are not zero.

Base85 is Ascii85. `encode` reads each full group of 4 bytes as a big-endian
`u32` and writes it as 5 digits counted from `!`, or as `z` when the group is
four zero bytes. A last group of `n` bytes is filled with zero bytes and
written as its first `n + 1` characters. `decode` turns `z` into four zero
bytes, reads groups of up to 5 characters from `!` to `u`, and fills a short
last group with `u`, which yields one byte less than its characters. A last
group of one character is refused with
`Invalid Base85 input: incomplete block`, and a group above `u32::MAX` with
`Invalid Base85 input: block value overflow`. `~` lies outside `!` to `u`,
so text wrapped in `<~` and `~>` is refused.

Base91 uses this `ALPHABET`, the letters, the digits, and 29 punctuation
characters.

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&()*+,./:;<=>?@[]^_`{|}~"
```

`encode` collects bits in `b` and counts them in `n`. Once it holds more
than 13 bits it takes 13 of them when their value is above 88 and 14 of them
otherwise, and writes the value as two characters, `v % 91` and then
`v / 91`. What is left at the end becomes one or two more characters.
`decode` reverses the steps, reading the characters in pairs, and refuses a
character outside the alphabet with `Invalid Base91 character`.

```mermaid
flowchart TD
    input["Input bytes"] --> big["Whole input as one BigUint"]
    input --> bits["Bit buffer"]
    input --> groups["Fixed byte groups"]
    big --> b58["base58, to_radix_be(58)"]
    big --> b62["base62, to_radix_be(62)"]
    bits --> b32["base32, 5 bits per character"]
    bits --> b91["base91, 13 or 14 bits per 2 characters"]
    groups --> b45["base45, 2 bytes to 3 characters"]
    groups --> b85["base85, 4 bytes to 5 characters"]
    groups --> uu["uuencode, 3 bytes to 4 characters"]
```

## Byte encodings

`hex` writes lowercase digits and reads both cases, without `unsafe` and
without a check of the CPU at run time. `high_digit` and `low_digit` add
`'0'`, and `'a' - '0' - 10` through a mask when the nibble is above 9.
`nibble` takes the value of a digit as the smaller of its distance to `'0'`
and its distance to `'a'` with bit 5 set plus 10, and a flag that is zero
only for a hex digit, so no branch depends on the character. `encode_into`
turns 32 bytes into 64 characters per step in `encode_wide`, which computes
the high and the low digits of the 32 bytes before it interleaves them, and
`decode_into` turns 32 characters into 16 bytes per step. It reads the two
digit values of each byte as one little-endian 16-bit word and multiplies it
by `0x1001`, so bits 8 to 15 of the product hold the high digit above the low
one, and ORs the flag of each of the 32 characters into its own byte of one
32-byte array, which it checks once at the end, so one bad character anywhere
fails the whole decode. LLVM compiles
both to SSE2 on x86_64. On aarch64, `encode_into` runs `encode_scalar` over
every byte, because LLVM turns that loop into interleaving stores there and
`encode_wide` into one lane at a time. `low_digit` computes the digit through
`'A'` and sets bit 5 afterwards, so its shape differs from that of
`high_digit`. With the same shape, LLVM merges the two computations across the
interleave into multiplications of 16-bit lanes, which are slower.
`encode_scalar` and `decode_scalar` take the bytes left after the last step
of 32. `invalid_digit` finds the first bad character through
`DECODE_LUT`.
`decode_hex_with_limit(hex_str, max_bytes)` trims its input, lowers
`max_bytes` to `MAX_HEX_BYTES`, 16777216 bytes, when it is larger, and refuses
a text longer than twice the limit before it decodes anything. An odd length
or a character that is not a hex digit gives `Failed to decode hex` over the
reason of `decode_hex`. `decode_hex` decodes without trimming and gives
`Odd number of digits` or `Invalid character 'g' at position 1`, which names
the first byte that is not a hex digit. `decode_to_slice` and
`encode_to_slice` decode into and encode into a slice that the caller owns,
and return `false` when its length is not half or twice that of the source or
a character is not a hex digit, so a caller can reuse one buffer for its
input and its output. `invalid_digit(src, start)` builds the error of
`decode_hex` for a part of a longer text, with the position counted from
`start`.
`encode_matches_byte_by_byte_formatting_across_simd_chunk_tails` compares
the encoder with `{byte:02x}` formatting and
`decode_returns_the_encoded_bytes_across_simd_chunk_tails` compares the
decoder with the original bytes for every length from 0 to 40 and for one
long input, and `decode_rejects_invalid_in_simd_chunk` puts a bad pair inside
a SIMD chunk. Every crate of the workspace encodes and decodes hex through
`encode_bytes` and `decode_hex`. `hc-symmetric` decodes the hex arguments of
`otp`, `xor`, `bitrot`, `padding`, and `aes ecb-detect` through
`decode_hex_with_limit` and writes the hex of the first four through
`encode_bytes`. It decodes and encodes the data, the key, and the IV of the
other `aes` subcommands in place through `decode_to_slice` and
`encode_to_slice`, and builds the error of a key or an IV that
`decode_to_slice` refuses through `decode_hex_with_limit`, as
[Symmetric ciphers](symmetric-ciphers.md) explains.

`binary` writes 8 digits per byte, the most significant bit first, with one
space between bytes. `decode` tries three readings in turn. `try_pack` with a
stride of 9 takes groups of 8 digits separated by exactly one space, and
with a stride of 8 it takes compact digits whose count is a multiple of 8.
Both turn 8 ASCII digits into a byte in `pack8` with one XOR and one
multiplication by `0x8040_2010_0804_0201`, and give up on any byte other than
`0` or `1`. The last reading keeps `0` and `1` and skips every other byte,
so `test_decode_skips_non_bits` decodes groups split by a newline. It refuses
a count of digits that is not a multiple of 8 with
`Binary string length must be a multiple of 8`.

`url` `encode` keeps the ASCII letters, the digits, `-`, `.`, `_`, and `~`,
and writes every other byte of the UTF-8 input as `%` and two uppercase hex
digits. `decode` trims its input, turns `%` followed by two hex digits of
either case into that byte, keeps a `%` without two hex digits after it and
every other byte, `+` included, as it is, and reports bytes that are not
UTF-8 as `Failed to decode URL:` followed by the error of
`String::from_utf8`.

`uuencode` writes the header `begin 644` and a filename, lines of up to 45
bytes, a line holding a backtick, and `end`. Each data line starts with
`uu_char` of its byte count, `(len & 0x3F) + 0x20`, and holds 4 characters
per 3 bytes, with a short last triple filled with zero bytes. `uu_char`
writes the value 0 as a space. `validate_uuencode_filename` refuses a
filename that is empty, longer than `MAX_UUENCODE_FILENAME_LEN`, 255 bytes,
`.` or `..`, or that holds a character other than an ASCII letter, a digit,
`.`, `-`, and `_`, so the header stays one line and names no directory, as
`encode_rejects_newline_in_filename` and
`encode_rejects_path_characters_in_filename` require. `decode` skips the
lines before one that starts with `begin `, reads lines until one that starts
with `end`, and skips empty lines and lines whose count is 0. It reads both a
backtick and a space as 0 and the characters from `0x21` to `0x60` as their
code minus `0x20`, and cuts each line to its declared count. It refuses any
other character with `Invalid uuencode character`, a line that declares more
bytes than it holds with `uuencode line declares more bytes than it contains`,
and text without the header or the footer with
`Missing uuencode 'begin' header` or `Missing uuencode 'end' footer`.

`quotedprintable` keeps the bytes from `0x21` to `0x7E` other than `=`. A
space or a tab stays as it is unless a newline or the end of the input
follows it, where it becomes `=20` or `=09`. A newline passes and starts a
new line, and every other byte becomes `=` and two uppercase hex digits.
`maybe_soft_break` writes `=\n` before a token that would take the line past
`MAX_LINE`, 75 characters, so a line with its soft break marker holds at most
76 characters. `decode` removes `=\n` and `=\r\n`, turns `=` and two hex
digits of either case into a byte, and copies the runs of other bytes as they
are. It refuses a `=` followed by fewer than two characters with
`Truncated '=' escape sequence` and a digit that is not hex with
`Invalid hex digit in '=' escape:`. `decode_matches_bytewise_reference`
compares it with a decoder in the test file that copies one byte at a time.

## Text codes

| Module | Table | Encode | Decode reads | Decode errors |
| --- | --- | --- | --- | --- |
| `morse` | `MORSE_TABLE`, 54 entries for the letters, the digits, and 18 punctuation marks | Codes separated by a space, words by ` / `, other characters dropped | ` / ` between words, whitespace between letters | `Unknown Morse code:` |
| `baudot` | `ITA2_TABLE`, 32 codes with a letter and a figure each | 5-digit codes separated by spaces, with the shift codes inserted | Whitespace between codes | `Invalid Baudot code:` |
| `braille` | `LETTER_TABLE`, 26 cells from U+2801 | One cell per letter, U+283C and the cell of A to J per digit, U+2800 per space, other characters dropped | One cell per character | `Unknown Braille character:`, `Invalid Braille number character:` |
| `nato` | `NATO_TABLE`, 36 words for the letters and the digits | Words separated by a space, other characters dropped | Whitespace between words, in any case | `Unknown NATO word:` |
| `phone` | `KEYPAD` for keys 2 to 9 and `PHONE_PRESS_TABLE` | Presses per letter, `-` between letters on one key, a space between keys, `0` per space | Whitespace between groups, `-` inside a group | `Invalid press count`, `Mixed digits in press sequence:`, `Empty press sequence` |
| `semaphore` | `SEMAPHORE_MAP`, 26 pairs of positions from 1 (S) to 8 (SE) | Pairs `X-Y` separated by a space, other characters dropped | Whitespace between pairs | `Unknown semaphore code:` |
| `tapcode` | `GRID`, 5 by 5 without K | Row dots, a space, column dots, three spaces between letters, ` / ` between words, K as C | ` / `, three spaces, one space | `Invalid tap code pair:`, `Tap code values out of range (1-5):`, `Invalid tap code characters:` |
| `a1z26` | None, A is 1 and Z is 26 | Numbers joined by `-` inside a run of letters, other characters copied | Digits, with `-`, space, and `,` dropped and other characters copied | `Number N is out of range (1-26)` and the digit limit |

Every encoder of this group reads letters in either case, and every decoder
writes uppercase letters. The lookup tables of the decoders are `const`
arrays built at compile time.

- `morse` packs a token into an index that starts at 1, shifts left once per
  symbol, and sets the low bit for `-`, so `.` and `..` land in different
  slots. The longest entry, `$`, has 7 symbols, so `DECODE_LUT` has 256
  slots, and `lookup_morse` refuses a longer token or one with a character
  other than `.` and `-` before it looks anything up.
- `nato` keeps `DECODE_LUT` as 26 buckets by first letter with 3 slots each,
  because the digit words share first letters with the letter words, and
  compares a token with `eq_ignore_ascii_case`. A `const` assertion that
  `decode_lut_len(&DECODE_LUT)` equals `NATO_TABLE.len()` stops the build if
  a word finds no free slot. `semaphore` indexes `DECODE_LUT` by the two
  digits of a pair, in a 9 by 9 array where `1-3` is B and `3-1` is K, under
  the same kind of assertion.
- `phone` reads a group `0` and any run of `0` as a space, and every other run
  of one digit, 1 to 4 presses long, through `DECODE_LUT[digit][count - 1]`.
- `tapcode` checks that the row and the column are 1 to 5 characters long
  before it checks that they are dots.
- `a1z26` reads at most `MAX_A1Z26_DIGITS`, 2, digits per number and refuses
  a third as soon as it reads it, so a long run of digits is refused without
  being parsed. `decode_rejects_leading_zero_padding_beyond_digit_cap` feeds
  65536 zeros before `26` and requires the refusal within 100 ms. A leading
  zero inside the limit is accepted, so `01` is A.

`baudot` keeps one shift state on both sides, starting in letters.

```mermaid
stateDiagram-v2
    [*] --> Letters
    Letters --> Figures: FIGS 11011
    Figures --> Letters: LTRS 11111
    Letters --> Letters: other code, letter column
    Figures --> Figures: other code, figure column
```

`build_char_to_code` builds `CHAR_TO_CODE` for the ASCII characters, giving
each the first code that carries it and marking whether it is a figure.
`encode` uppercases its input, writes `11011` before a figure while it is in
letters, and writes `11111` before a character of the letters column other
than space while it is in figures, because space has the same code in both
columns. A character
without a code is dropped. `decode` refuses a token that is not five `0` and
`1` digits, and writes nothing for code `00000` and the two shift codes.

## Limits

| Constant | Value | Checked in | Pinned by |
| --- | --- | --- | --- |
| `MAX_BASE58_BYTES` | 65536 bytes | `run` before `encode`, `decode` after trimming | `crates/crypto/encoding/tests/base58_test.rs` |
| `MAX_BASE62_BYTES` | 65536 bytes | `run` before `encode`, `decode` after trimming | `crates/crypto/encoding/tests/base62_test.rs` |
| `MAX_HEX_BYTES` | 16777216 bytes | `decode_hex_with_limit`, which lowers a larger limit to it | `crates/crypto/encoding/tests/hex_test.rs` |
| `MAX_A1Z26_DIGITS` | 2 digits | `decode` and `check_a1z26_digits` | `crates/crypto/encoding/tests/a1z26_test.rs` |
| `MAX_UUENCODE_FILENAME_LEN` | 255 bytes | `validate_uuencode_filename` in `encode` | `crates/crypto/encoding/tests/uuencode_test.rs` |
| `MAX_LINE` of `quotedprintable` | 75 characters | `maybe_soft_break` in `encode` | `roundtrip_long_line_soft_break` |

The other encodings take input of any length. The fuzz target
`fuzz/fuzz_targets/encodings_decode.rs` feeds up to 65536 bytes of UTF-8 to
the decoders of `hex`, `base64`, `base32`, `base58`, `base62`, `base85`,
`base91`, `base45`, `binary`, `url`, `quotedprintable`, and `uuencode`.
