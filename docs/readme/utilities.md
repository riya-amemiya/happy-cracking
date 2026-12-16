# Utilities

These commands decode and inspect data, generate candidate strings, and compute small numbers that come up while solving a challenge. `auto` and `chain` decode, `cipherid`, `entropy`, `frequency`, `filetype`, `strings`, and `hexdump` inspect, `wordgen` generates, `math`, `primes`, and `numconv` compute, and `str`, `bitrot`, and `padding` transform. [Analysis](../architecture/analysis.md), [Solving](../architecture/solving.md), [Cracking](../architecture/cracking.md), [Number theory](../architecture/number-theory.md), and [Symmetric ciphers](../architecture/symmetric-ciphers.md) explain how they work.

```sh
happy-cracking auto decode INPUT [--recursive] [--max-depth N] [--aggressive] [--max-nodes N]
happy-cracking chain run INPUT --ops OPS
happy-cracking cipherid analyze INPUT
happy-cracking entropy analyze INPUT
happy-cracking frequency analyze INPUT [--alpha-only]
happy-cracking frequency chi-squared INPUT
happy-cracking frequency ioc INPUT
happy-cracking filetype identify [HEX] [--file PATH]
happy-cracking strings extract [HEX] [--file PATH] [--min-len N] [--encoding ascii|utf16le|both]
happy-cracking math gcd A B
happy-cracking math lcm A B
happy-cracking math modinv A M
happy-cracking math modpow BASE EXP M
happy-cracking primes factorize N
happy-cracking primes isprime N
happy-cracking str reverse INPUT
happy-cracking str ord INPUT
happy-cracking str chr CODES
happy-cracking wordgen random --length N [--count N] [--charset CHARS] [--force]
happy-cracking wordgen enumerate --charset CHARS [--min-len N] [--max-len N] [--force]
happy-cracking wordgen mask MASK [--charset CHARS] [--force]
happy-cracking numconv convert NUMBER [--from BASE] [--to BASE]
happy-cracking hexdump dump INPUT
happy-cracking hexdump reverse DUMP
happy-cracking bitrot rotl HEX [--bits N] [--width 8|16|32]
happy-cracking bitrot rotr HEX [--bits N] [--width 8|16|32]
happy-cracking padding pkcs7-pad HEX [--block-size N]
happy-cracking padding pkcs7-unpad HEX [--block-size N]
happy-cracking padding zero-pad HEX [--block-size N]
happy-cracking padding zero-unpad HEX
```

`auto` prints a carriage return in a decoded text as `\r` and other control characters, except newline and tab, as `U+` and four hex digits, so a crafted input cannot send escape sequences to the terminal. `chain`, `hexdump reverse`, and `str chr` print their results as they are.

## auto

`auto decode INPUT` trims the input and tries these encodings on it: Base64, Base32, Base58, Base62, Base45, Base85, Base91, hex, URL encoding, binary, Morse code, tap code, Baudot, Baconian, A1Z26, phone keypad, flag semaphore, NATO, Braille, uuencode for an input that starts with `begin `, and Quoted-Printable. Each encoding first checks that the input has its alphabet and length. A decoding counts only when the result is printable text, except for Morse code and URL encoding, and a URL or Quoted-Printable decoding counts only when it changes the input. The command prints one line `[Name] text` for each decoding, in the order of the list, or `No encoding detected`.

- `-r`, `--recursive` decodes each result again and prints the results as a tree, indented by two spaces for each level. It decodes at most 256 texts and skips a text it has seen. A branch that reaches the depth limit prints `[Max depth reached]`, and one that finds the 256 texts used up prints `[Max nodes reached]`.
- `-m`, `--max-depth N` is the depth of `--recursive` and `--aggressive`. The default is 5. With `--recursive`, a value above 12 fails with `Maximum decode depth N exceeds the maximum allowed limit of 12 to prevent Denial of Service`, and with `--aggressive` it counts as 12.
- `--aggressive` searches the decodings breadth first and prints every text it reached as `[path] text`, best first, with the path of encodings joined by `->` and `identity` for the input itself. ` [FLAG?]` follows the path when the text holds `flag{`, `ctf{`, or `picoctf{` in any case, or is 8 to 200 bytes long with a `{` and a `}`. The score favors flags, printable text, ASCII, and spaces. A blank input prints `No encoding path found`. `--aggressive` takes precedence over `--recursive`.
- `--max-nodes N` is the number of texts that `--aggressive` expands. The default is 32, and values below 1 or above 256 count as 1 or 256. `--recursive` does not read it.

```sh
happy-cracking auto decode "SGVsbG8gV29ybGQ="
happy-cracking auto decode "SGVsbG8=" --recursive
```

## chain

`chain run INPUT --ops OPS` applies operations to the input in order and prints the result.

- `-o`, `--ops OPS` is a comma-separated list of operations. It is required, spaces around the names are ignored, and a blank list prints the input unchanged.

| Operation | Effect |
| --- | --- |
| `base64-encode`, `base64-decode` | Base64 |
| `base32-encode`, `base32-decode` | Base32 |
| `hex-encode`, `hex-decode` | hex |
| `url-encode`, `url-decode` | URL percent-encoding |
| `binary-encode`, `binary-decode` | 8-bit binary |
| `rot13`, `rot47` | ROT13 and ROT47 |
| `reverse` | reverses the characters |
| `upper`, `lower` | uppercases or lowercases with the Unicode rules |

More than 50 operations fail with `Too many operations: N (limit: 50)` before any runs. A text longer than 52428800 bytes, 50 MiB, before or after any operation fails with `Output size limit exceeded: N bytes (limit: 52428800 bytes)`. An operation that fails, such as a decoding of invalid input, fails with `Failed at operation 'op'` and the reason, and an unknown name gives the reason `Unknown operation: op`.

```sh
# Chain operations (CyberChef-style pipeline)
happy-cracking chain run "Hello" --ops "base64-encode"
happy-cracking chain run "SGVsbG8=" --ops "base64-decode,rot13"
happy-cracking chain run "Hello" --ops "upper,hex-encode"
```

## cipherid

`cipherid analyze INPUT` guesses the encoding or cipher of a text from its alphabet, its length, and its letter statistics, and prints every guess as `name  (confidence 0.90)  - reason`, best first. The guesses are a CTF flag marker, hex, binary, Morse code, A1Z26 or decimal numbers, Braille, NATO words, Base58, Base32, Base64, Base85, a monoalphabetic or a polyalphabetic cipher from the index of coincidence of 20 or more letters, and English plaintext from common words or the chi-squared score. When no guess reaches a confidence of 0.30, the line `No strong match. Showing the top guesses:` comes first. When nothing fits, including for a blank input, the command prints `No candidates: input is empty.`

```sh
# Identify the likely encoding/cipher of a text
happy-cracking cipherid analyze "SGVsbG8gV29ybGQ="
```

## entropy

`entropy analyze INPUT` prints the Shannon entropy of the UTF-8 bytes of the input as `Entropy: N.NNNN bits/byte`, from 0 to 8, and `Classification:` with `High (likely encrypted/compressed)` from 7.5, `Medium (natural language/code)` from 4.0, and `Low (low entropy data)` below.

```sh
# Shannon entropy analysis
happy-cracking entropy analyze "Hello World"
```

## frequency

`frequency analyze INPUT` counts the characters of the input and prints `Character Frequency Analysis`, `Total characters:` and the count, and a table of each character with its count, its percentage, and the percentage of that letter in English text, most frequent first. A space shows as `SPACE`, a newline, a tab, and a carriage return as `\n`, `\t`, and `\r`, and other control characters as `U+` and four hex digits.

- `-a`, `--alpha-only` counts only the ASCII letters, with lowercase and uppercase counted together.

`frequency chi-squared INPUT` compares the letter counts of the input with English and prints `Chi-squared score:` with 4 decimals, where lower is closer to English, and `Likely English text` below 50, `Possibly English text` below 100, or `Unlikely to be English text`.

`frequency ioc INPUT` prints `Index of Coincidence:` of the ASCII letters with 6 decimals, the reference values `English text ~0.0667, random text ~0.0385`, and `Consistent with monoalphabetic cipher or English text` or `Consistent with polyalphabetic cipher or random text` when the value lies within 0.01 of one of them. A text with fewer than 2 letters gives 0.

```sh
happy-cracking frequency analyze "Hello World"
happy-cracking frequency chi-squared "Hello World"
happy-cracking frequency ioc "Hello World"
```

## filetype

`filetype identify` reads the first 512 bytes of a file, or of hex given as the argument, and prints every known signature that matches as `NAME - description (offset N)`, or `No known file type signature matched`. It knows PNG, JPEG, GIF, BMP, ICO, PDF, ZIP, GZIP, BZIP2, XZ, 7-Zip, RAR, ELF, PE, Java class, Mach-O, MP3, Ogg, FLAC, WAV, WebP, AVI, other RIFF forms, SQLite, and tar, whose signature sits at offset 257. One input can match more than one signature, such as `CA FE BA BE`, which is both a Java class file and a universal Mach-O binary.

- `HEX` is the data as hex. Hex beyond 1024 digits is ignored.
- `--file PATH` reads the data from a file.

Exactly one of them must be given. Both fail with `Provide exactly one of <input> or --file, not both`, and neither with `Provide exactly one of <input> or --file`. Hex that does not decode fails with `Failed to decode input as hex`, and a file that cannot be opened with `Failed to open file:` and its path.

```sh
# Identify a file type from magic bytes (hex input or --file)
happy-cracking filetype identify "89504e470d0a1a0a"
happy-cracking filetype identify --file suspicious.bin
```

## strings

`strings extract` prints the runs of printable ASCII characters, from space to `~`, in binary data, one per line.

- `HEX` is the data as hex.
- `--file PATH` reads the data from a file.
- `--min-len N` is the shortest run to print. The default is 4, and 0 fails with `min_len must be at least 1`.
- `--encoding ascii|utf16le|both` picks the strings to find. `ascii` finds runs of bytes, `utf16le` finds runs of 2-byte units whose first byte is printable and whose second byte is zero, at any byte offset, and prints them as ASCII, and `both` prints the ASCII strings and then the UTF-16LE strings. The default is `ascii`.

Exactly one of `HEX` and `--file` must be given, with the same messages as `filetype`. Data larger than 16777216 bytes, 16 MiB, fails with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`, more than 250000 strings of one encoding fail with `Extracted string count exceeds maximum of 250000 to prevent Denial of Service`, and hex that does not decode fails with `Failed to decode input as hex`.

```sh
# Extract printable strings (hex input or --file)
happy-cracking strings extract --file firmware.bin --min-len 6 --encoding both
```

## math

`math` works on whole numbers from 0 to 2^128 - 1 written in decimal. A number that does not parse fails with `Invalid number for` and the name of the argument, such as `Invalid number for a`.

- `math gcd A B` prints the greatest common divisor.
- `math lcm A B` prints the least common multiple, 0 when either number is 0. A result above 2^128 - 1 fails with `LCM overflow`.
- `math modinv A M` prints the inverse of `A` modulo `M`, from 0 to `M - 1`, and 0 for `M` of 1. `M` of 0 fails with `Modulus must be non-zero`, and `A` without an inverse fails with `Modular inverse does not exist (gcd(A, M) = G)`.
- `math modpow BASE EXP M` prints `BASE` to the power `EXP` modulo `M`, and 0 for `M` of 1. `M` of 0 fails with `Modulus must be non-zero`.

```sh
# Number theory
happy-cracking math gcd 12345 67890
happy-cracking math modinv 3 26        # Modular inverse
happy-cracking math modpow 2 10 1000   # Modular exponentiation
happy-cracking math lcm 12 18
```

## primes

`primes` works on whole numbers from 0 to 2^128 - 1 written in decimal, and a number that does not parse fails with `Invalid number`.

- `primes factorize N` prints the prime factors of `N`, each as `p` or `p^e`, joined by ` × `, smallest first. 0 and 1 print `1`.
- `primes isprime N` prints `N is prime` or `N is not prime`.

```sh
# Prime factorization
happy-cracking primes factorize 84      # 2^2 × 3 × 7
happy-cracking primes isprime 104729
```

## str

- `str reverse INPUT` prints the characters of the input in reverse order. A character of several bytes stays whole.
- `str ord INPUT` prints each character as the character, `=`, and its code point in decimal, separated by spaces.
- `str chr CODES` prints the characters of decimal code points separated by whitespace. A part that is not a number fails with `Invalid code point:` and the part, and a number that is not a Unicode scalar value, such as 55296, fails with `Invalid Unicode code point:` and the number.

```sh
# String tools
happy-cracking str reverse "flag{hello}"
happy-cracking str ord "ABC"                    # A=65 B=66 C=67
happy-cracking str chr "72 101 108 108 111"     # Hello
```

## wordgen

`wordgen` writes candidate strings to standard output, one per line, for a wordlist or a pipe into another program. It exits with status 0 when the program that reads its output stops early, such as `head`.

A character set, given with `--charset`, lists the characters to use and takes these tokens. Repeated characters count once, in the order they first appear, and a set may hold at most 256 different characters.

| Token | Characters |
| --- | --- |
| `?d` | `0` to `9` |
| `?l` | `a` to `z` |
| `?u` | `A` to `Z` |
| `?w` | `A` to `Z`, `a` to `z`, `0` to `9`, and `_` |
| `?a` | every printable ASCII character, the space included |
| `??` | `?` |
| `\` and a character | that character |
| any other character | itself |

A set with a carriage return or a line feed fails with `--charset must not contain a line break`, an unknown token with `Unknown charset token '?x'`, a `?` or a `\` at the end with `--charset ends with a dangling '?'` or `--charset ends with a dangling '\'`, more than 256 different characters with `--charset contains more than 256 unique characters`, and an empty set with `--charset must not be empty`.

A line may be 1 to 4096 characters long. The command counts the lines first, and more than 1,000,000,000 fail with `Generation requires N candidates, exceeding the limit of 1,000,000,000; pass --force to continue`. A count too large to compute fails with `Candidate count overflowed`, even with `--force`.

### random

`wordgen random --length N` writes strings of random characters.

- `--length N` is the length of each string. It is required. 0 fails with `--length must be at least 1`, and a value above 4096 with `--length (N) exceeds the limit of 4096`.
- `-n`, `--count N` is the number of strings. The default is 1, and 0 fails with `--count must be at least 1`.
- `-c`, `--charset CHARS` is the character set. The default is `abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789`.
- `--force` allows more than 1,000,000,000 strings.

### enumerate

`wordgen enumerate --charset CHARS` writes every string of the character set from a minimum to a maximum length. Shorter strings come first, and within a length the last character changes fastest, so `--charset ab --min-len 1 --max-len 2` writes `a`, `b`, `aa`, `ab`, `ba`, and `bb`.

- `-c`, `--charset CHARS` is the character set. It is required.
- `--min-len N` is the shortest length. The default is 1, and 0 fails with `--min-len must be at least 1`.
- `--max-len N` is the longest length. The default is 4. A value below `--min-len` fails with `--max-len (N) must be >= --min-len (M)`, and a value above 4096 with `--max-len (N) exceeds the limit of 4096`.
- `--force` allows more than 1,000,000,000 strings.

### mask

`wordgen mask MASK` writes every string that a mask describes, in the same order as `enumerate`. A mask holds literal characters and these tokens, and writes `AB00Z`, `AB01Z`, `AB10Z`, and `AB11Z` for `AB?c?cZ` with `--charset 01`.

| Token | Characters |
| --- | --- |
| `?d`, `?l`, `?u`, `?w`, `?a` | the classes of the character set table |
| `?c` | the characters of `--charset` |
| `??` or `\?` | a literal `?` |
| `\` and a character | that character as a literal |
| any other character | itself as a literal |

- `-c`, `--charset CHARS` is the character set of the `?c` positions. The default is empty, and a mask with `?c` fails with `Mask uses '?c' but --charset is empty` without it.
- `--force` allows more than 1,000,000,000 strings.

An empty mask fails with `Mask must not be empty`, a line break in it with `Mask literals must not contain a line break`, an unknown token with `Unknown mask token '?x'`, a `?` or a `\` at the end with `Mask ends with a dangling '?'` or `Mask ends with a dangling '\'`, and a mask of more than 4096 positions with `Mask output length exceeds the limit of 4096 characters`. These tokens differ from those of `hashcrack mask`, which [Cracking](cracking.md) lists.

```sh
# String generation
happy-cracking wordgen random --length 16 --count 1000
happy-cracking wordgen random --length 12 --count 100 --charset abc123
happy-cracking wordgen enumerate --charset abc --min-len 2 --max-len 4
happy-cracking wordgen mask 'AB?c?cZ' --charset 01

# Character sets and fixed mask text cannot contain CR/LF line breaks.
# More than one billion outputs require an explicit --force.
```

## numconv

`numconv convert NUMBER` converts a whole number from one base to another and prints it with the digits `0` to `9` and the lowercase letters `a` to `z`. The number may be up to 2^128 - 1.

- `--from BASE` is the base of `NUMBER`, from 2 to 36. The default is 10.
- `--to BASE` is the base of the result, from 2 to 36. The default is 16.

A base outside 2 to 36 fails with `Source base must be between 2 and 36, got N` or `Target base must be between 2 and 36, got N`, a blank number with `Input cannot be empty`, and a number that does not parse in its base with `Failed to parse input number`.

```sh
# Number base conversion
happy-cracking numconv convert 255 --from 10 --to 16   # ff
happy-cracking numconv convert ff --from 16 --to 2      # 11111111
```

## hexdump

`hexdump dump INPUT` prints the UTF-8 bytes of the input in the layout of `xxd`: an offset of 8 hex digits, a colon, 16 bytes in 8 groups of 4 hex digits, and the bytes as text, with `.` for each byte outside space to `~`. An input larger than 16 MiB fails with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

`hexdump reverse DUMP` turns such a dump back into its bytes and prints them as text without a newline. It reads each line that has a `:`, takes the hex digits after the first `:` up to the first two spaces in a row, and skips other lines. A line with an odd number of hex digits fails with `Failed to decode hex in dump` and the reason `odd number of hex digits`, bytes that are not UTF-8 fail with `Reversed data is not valid UTF-8`, and a dump of more than 16 MiB of data fails with the size message of `dump`.

```sh
# Hexdump and bit rotation
happy-cracking hexdump dump "Hello"
happy-cracking hexdump reverse "00000000: 4865 6c6c 6f20 576f 726c 64              Hello World"
```

## bitrot

`bitrot rotl HEX` and `bitrot rotr HEX` rotate the bits of hex data to the left or the right and print the result as hex.

- `-b`, `--bits N` is the number of bits to rotate. The default is 1.
- `-w`, `--width 8|16|32` rotates each byte, each 16-bit word, or each 32-bit word, with the words read big-endian. The default is 8.

Another width fails with `Unsupported bit width: N (must be 8, 16, or 32)`. With width 16 the data must have an even number of bytes, and with width 32 a multiple of 4, or the command fails with `Data length must be a multiple of 2 for 16-bit rotation` or `Data length must be a multiple of 4 for 32-bit rotation`. Hex that does not decode fails with `Failed to decode hex input`, and data larger than 16 MiB with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

```sh
# Hexdump and bit rotation
happy-cracking bitrot rotl "deadbeef" --bits 1 --width 32
happy-cracking bitrot rotr "deadbeef" --bits 1 --width 32
```

## padding

`padding` adds or removes the padding of hex data and prints the result as hex. Data larger than 16 MiB fails with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`, and hex that does not decode fails with `Failed to decode input hex`.

- `padding pkcs7-pad HEX` appends `n` bytes of value `n` to reach the next multiple of the block size, a whole block when the data already fills its last block.
- `padding pkcs7-unpad HEX` checks and removes that padding. Empty data fails with `Input data is empty`, a length that is not a multiple of the block size with `Input length is not a multiple of block size`, a last byte of 0 or above the block size with `Invalid PKCS7 padding value: N`, and padding bytes that differ from the last byte with `Invalid PKCS7 padding bytes`.
- `padding zero-pad HEX` appends zero bytes up to the next multiple of the block size. Data that fills its last block, empty data, and a block size of 0 come back unchanged, and a block size above 16777216 fails with `Block size N exceeds maximum of 16777216 to prevent excessive memory allocation`.
- `padding zero-unpad HEX` removes every zero byte at the end.

`pkcs7-pad`, `pkcs7-unpad`, and `zero-pad` take `--block-size N`, whose default is 16. For `pkcs7-pad` and `pkcs7-unpad` it must be from 1 to 255, or the command fails with `Block size must be between 1 and 255`.

```sh
# Padding
happy-cracking padding pkcs7-pad "deadbeef"
happy-cracking padding pkcs7-unpad "646561646265656604040404" --block-size 8
happy-cracking padding zero-pad "deadbeef" --block-size 8
happy-cracking padding zero-unpad "64656164626565660000000000000000"
```
