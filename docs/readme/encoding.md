# Encoding

The 20 encoding commands of `happy-cracking` turn the text of their argument into an encoding and back. Every command has an `encode` and a `decode` subcommand that read the text from one positional argument, never from standard input, and print the result on standard output followed by a newline. [Encodings](../architecture/encodings.md) explains how each encoder and decoder works.

```sh
happy-cracking base64 encode TEXT
happy-cracking base64 decode TEXT
happy-cracking base32 encode TEXT
happy-cracking base32 decode TEXT
happy-cracking base58 encode TEXT
happy-cracking base58 decode TEXT
happy-cracking base62 encode TEXT
happy-cracking base62 decode TEXT
happy-cracking base85 encode TEXT
happy-cracking base85 decode TEXT
happy-cracking base91 encode TEXT
happy-cracking base91 decode TEXT
happy-cracking base45 encode TEXT
happy-cracking base45 decode TEXT
happy-cracking hex encode TEXT
happy-cracking hex decode TEXT
happy-cracking url encode TEXT
happy-cracking url decode TEXT
happy-cracking binary encode TEXT
happy-cracking binary decode TEXT
happy-cracking morse encode TEXT
happy-cracking morse decode TEXT
happy-cracking uuencode encode TEXT [--filename NAME]
happy-cracking uuencode decode TEXT
happy-cracking qp encode TEXT
happy-cracking qp decode TEXT
happy-cracking a1z26 encode TEXT
happy-cracking a1z26 decode TEXT
happy-cracking baudot encode TEXT
happy-cracking baudot decode TEXT
happy-cracking braille encode TEXT
happy-cracking braille decode TEXT
happy-cracking nato encode TEXT
happy-cracking nato decode TEXT
happy-cracking phone encode TEXT
happy-cracking phone decode TEXT
happy-cracking semaphore encode TEXT
happy-cracking semaphore decode TEXT
happy-cracking tapcode encode TEXT
happy-cracking tapcode decode TEXT
```

Every encoder reads the UTF-8 bytes of TEXT. Every decoder of the base-N and byte encodings removes whitespace around TEXT before it reads it, except `binary`, `uuencode`, and `qp`, which read the text as it is.

## base64

`happy-cracking base64 encode TEXT` prints the Base64 form of TEXT in the alphabet `A` to `Z`, `a` to `z`, `0` to `9`, `+`, and `/`, padded with `=` to a multiple of 4 characters. `Hello` gives `SGVsbG8=`.

`happy-cracking base64 decode TEXT` prints the decoded text. Input whose length is not a multiple of 4, which has `=` anywhere but at the end, a character outside the alphabet, bits after the last byte that are not zero, or bytes that are not UTF-8 is reported as `Failed to decode Base64`.

```sh
happy-cracking base64 encode "Hello, World!"
happy-cracking base64 decode "SGVsbG8sIFdvcmxkIQ=="
```

## base32

`happy-cracking base32 encode TEXT` writes 5 bits per character in the alphabet `A` to `Z` and `2` to `7`, and pads the output with `=` to a multiple of 8 characters.

`happy-cracking base32 decode TEXT` skips every `=` and reads the uppercase alphabet only.

- A character outside the alphabet, a lowercase letter included, is refused with `Failed to decode Base32`, caused by `Invalid base32 character:` and the character.
- Bits left over after the last whole byte are dropped.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking base32 encode "Hello"       # JBSWY3DP
happy-cracking base32 decode "JBSWY3DP"    # Hello
```

## base58

`happy-cracking base58 encode TEXT` reads TEXT as one big number and writes it in the Bitcoin alphabet, the digits `1` to `9` and the letters without `I`, `O`, and `l`. Each leading zero byte becomes a leading `1`.

`happy-cracking base58 decode TEXT` reverses it and turns each leading `1` back into a zero byte.

- TEXT longer than 65536 bytes is refused with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`, before any conversion. Decode measures TEXT after removing the whitespace around it.
- A character outside the alphabet, such as `0`, `O`, `I`, or `l`, is refused with `Invalid base58 character:` and the character.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking base58 encode "Hello"       # 9Ajdvzr
happy-cracking base58 decode "9Ajdvzr"     # Hello
```

## base62

`happy-cracking base62 encode TEXT` reads TEXT as one big number and writes it in the alphabet `0` to `9`, `A` to `Z`, and `a` to `z`, so the output holds only letters and digits. Each leading zero byte becomes a leading `0`.

`happy-cracking base62 decode TEXT` reverses it and turns each leading `0` back into a zero byte.

- TEXT longer than 65536 bytes is refused with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`, before any conversion. Decode measures TEXT after removing the whitespace around it.
- A character outside the alphabet is refused with `Invalid Base62 character:` and the character.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking base62 encode "Hello"     # 5TP3P3v
happy-cracking base62 decode "5TP3P3v"
```

## base85

`happy-cracking base85 encode TEXT` writes Ascii85. Each group of 4 bytes becomes 5 characters from `!` to `u`, a group of four zero bytes becomes `z`, and a last group of 1 to 3 bytes becomes 2 to 4 characters. The output has no `<~` and `~>` delimiters.

`happy-cracking base85 decode TEXT` reads characters from `!` to `u` and `z`.

- Any other character, such as the `~` of a delimiter, is refused with `Invalid Base85 character:` and the character.
- A last group of one character is refused with `Invalid Base85 input: incomplete block`, and a group whose value does not fit in 32 bits with `Invalid Base85 input: block value overflow`.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking base85 encode "Hello"
happy-cracking base85 decode "87cURDZ"
```

## base91

`happy-cracking base91 encode TEXT` writes Base91, 13 or 14 bits per pair of characters, in an alphabet of the letters, the digits, and the characters ``!#$%&()*+,./:;<=>?@[]^_`{|}~"``.

`happy-cracking base91 decode TEXT` reverses it.

- A character outside the alphabet is refused with `Invalid Base91 character:` and the character.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking base91 encode "flag{base91_is_compact}"
happy-cracking base91 decode "$(happy-cracking base91 encode 'flag{base91_is_compact}')"    # flag{base91_is_compact}
```

## base45

`happy-cracking base45 encode TEXT` writes Base45 as RFC 9285 defines it. Each pair of bytes becomes 3 characters and a last single byte becomes 2, in the alphabet `0` to `9`, `A` to `Z`, space, and `$%*+-./:`.

`happy-cracking base45 decode TEXT` reverses it. Decoded bytes that are not UTF-8 are printed through `String::from_utf8_lossy`, after `(lossy) `.

- A character outside the alphabet is refused with `Invalid Base45 character:` and the character.
- A group of 3 characters worth more than `0xFFFF` and a last group of 2 worth more than `0xFF` are refused with `Invalid Base45 group:` and the value.
- A last group of one character is refused with `Invalid Base45 length: trailing group must be 2 characters`.
- Space is a Base45 digit, and decode removes the whitespace around TEXT first, so an encoded text that starts or ends with a space does not decode to its input.

```sh
happy-cracking base45 encode "AB"        # BB8
happy-cracking base45 decode "BB8"       # AB
```

## hex

`happy-cracking hex encode TEXT` writes two lowercase hex digits per byte.

`happy-cracking hex decode TEXT` reads hex digits of either case.

- TEXT longer than 33554432 characters, 16 MiB of data, is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`, before anything is decoded.
- An odd number of digits or a character that is not a hex digit is refused with `Failed to decode hex`.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking hex encode "flag{hex}"              # 666c61677b6865787d
happy-cracking hex decode "666c61677b6865787d"     # flag{hex}
```

## url

`happy-cracking url encode TEXT` percent-encodes every byte of TEXT other than the ASCII letters, the digits, `-`, `.`, `_`, and `~`, with uppercase hex digits. A space becomes `%20`, `=` becomes `%3D`, and `&` becomes `%26`.

`happy-cracking url decode TEXT` decodes the percent escapes, with hex digits of either case, and keeps `+` and a `%` that is not followed by two hex digits as they are. When the decoded bytes are not UTF-8, the error is reported as `Failed to decode URL:` followed by the error.

```sh
happy-cracking url encode "hello world"      # hello%20world
happy-cracking url decode "a%3D1%26b%3D2"    # a=1&b=2
```

## binary

`happy-cracking binary encode TEXT` writes 8 binary digits per byte, the most significant bit first, with one space between bytes.

`happy-cracking binary decode TEXT` reads groups of 8 digits separated by single spaces, or compact digits. Any other text is read digit by digit, and every character that is not `0` or `1`, such as a newline, is skipped.

- A count of digits that is not a multiple of 8 is refused with `Binary string length must be a multiple of 8`.
- Decoded bytes that are not UTF-8 are refused with `Decoded data is not valid UTF-8`.

```sh
happy-cracking binary encode "Hi"                  # 01001000 01101001
happy-cracking binary decode "0100100001101001"    # Hi
```

## morse

`happy-cracking morse encode TEXT` writes International Morse code for the letters in either case, the digits, and the marks `.,?!/()&:;=+-_"'$@`. Codes are separated by a space and words by ` / `. Other characters are dropped.

`happy-cracking morse decode TEXT` splits the text into words at ` / ` and into codes at whitespace, and prints the characters, with the letters in uppercase and one space between words. A code that is not in the table, or that holds a character other than `.` and `-`, is refused with `Unknown Morse code:` and the code.

```sh
happy-cracking morse encode "HI THERE"       # .... .. / - .... . .-. .
happy-cracking morse decode "... --- ..."    # SOS
```

## uuencode

`happy-cracking uuencode encode TEXT` writes the line `begin 644` and a file name, one line per 45 bytes of TEXT, a line holding a backtick, and `end`, followed by an empty line.

- `--filename NAME` sets the file name of the `begin` line, `data` by default. The name cannot carry a path or a line break. An empty name is refused with `uuencode filename must not be empty`, a name longer than 255 bytes with `uuencode filename exceeds maximum length of 255`, `.` and `..` with `uuencode filename must not be '.' or '..'`, and a name with a character other than an ASCII letter, a digit, `.`, `-`, and `_` with `uuencode filename contains invalid characters`.

`happy-cracking uuencode decode TEXT` reads the lines after the first line that starts with `begin ` and stops at the first line that starts with `end`. It reads both a backtick and a space as zero. Decoded bytes that are not UTF-8 are printed through `String::from_utf8_lossy`.

- Text without a `begin ` line is refused with `Missing uuencode 'begin' header`, and text without an `end` line with `Missing uuencode 'end' footer`.
- A character outside the uuencode range is refused with `Failed to decode uuencode data` or `Failed to read uuencode line length`, caused by `Invalid uuencode character:` and the character.
- A line that declares more bytes than it holds is refused with `uuencode line declares more bytes than it contains`.

```sh
happy-cracking uuencode encode "flag{uu}"
happy-cracking uuencode decode "$(happy-cracking uuencode encode 'flag{uu}')"
```

## qp

`happy-cracking qp encode TEXT` writes Quoted-Printable as RFC 2045 defines it.

- The printable ASCII characters other than `=` stay as they are, and `=` becomes `=3D`.
- A space or a tab before a newline or at the end of TEXT becomes `=20` or `=09`.
- Every other byte becomes `=` and two uppercase hex digits, so `é` becomes `=C3=A9`.
- A line that would pass 75 characters is broken with `=` and a newline, so no line is longer than 76 characters.

`happy-cracking qp decode TEXT` removes the soft line breaks `=` plus a newline or `=` plus a carriage return and a newline, turns `=` and two hex digits of either case into a byte, and keeps every other character. Decoded bytes that are not UTF-8 are printed through `String::from_utf8_lossy`.

- A `=` followed by fewer than two characters is refused with `Truncated '=' escape sequence`.
- A `=` followed by a character that is not a hex digit is refused with `Failed to decode Quoted-Printable`, caused by `Invalid hex digit in '=' escape:` and the character.

```sh
happy-cracking qp encode "café="        # caf=C3=A9=3D
happy-cracking qp decode "caf=C3=A9=3D"
```

## a1z26

`happy-cracking a1z26 encode TEXT` writes each letter, in either case, as its number from 1 for A to 26 for Z. The numbers of neighbouring letters are joined with `-`, and every other character is copied, so `HI THERE` gives `8-9 20-8-5-18-5` and `A1B2` gives `1122`.

`happy-cracking a1z26 decode TEXT` reads numbers of one or two digits and prints the uppercase letters. `-`, space, and `,` between numbers are dropped, and every other character is copied, so `6-12-1-7{20-5-19-20}` gives `FLAG{TEST}`.

- A number outside 1 to 26 is refused with `Number N is out of range (1-26)`. A leading zero is allowed, so `01` is A.
- A third digit in a row is refused as soon as it is read, with `A1Z26 number exceeds maximum of 2 digits to prevent Denial of Service`.

```sh
happy-cracking a1z26 encode "HELLO"        # 8-5-12-12-15
happy-cracking a1z26 decode "8-5-12-12-15"  # HELLO
```

## baudot

`happy-cracking baudot encode TEXT` writes the ITA2 telegraph code as 5-digit binary codes separated by spaces. The letters, in either case, are in the letters column, and the digits and the marks `-'$,!:("#)?&./;` in the figures column. The code starts in the letters column. The figures shift `11011` comes before a figure while the code is in the letters column, and the letters shift `11111` before a character of the letters column while it is in the figures column, except a space, which has the same code in both. Other characters are dropped.

`happy-cracking baudot decode TEXT` reads codes separated by whitespace, starts in the letters column, and switches column at `11011` and `11111`. A token that is not five `0` and `1` digits is refused with `Invalid Baudot code:` and the token.

```sh
happy-cracking baudot encode "hello"
happy-cracking baudot decode "10100 00001 10010 10010 11000"    # HELLO
```

## braille

`happy-cracking braille encode TEXT` writes each letter, in either case, as its cell of the Unicode Braille block, from U+2801 for A. Each digit becomes the number sign U+283C followed by the cell of A to J, with 1 for A and 0 for J. A space becomes the blank cell U+2800, and other characters are dropped.

`happy-cracking braille decode TEXT` reads one cell per character and prints uppercase letters, digits, and spaces. The number sign applies to the next cell only.

- A character that is not a letter cell, the number sign, or the blank cell is refused with `Unknown Braille character:` and the character.
- A cell after the number sign that is not one of A to J is refused with `Invalid Braille number character:` and the character.

```sh
happy-cracking braille encode "Hello"
happy-cracking braille decode "⠓⠑⠇⠇⠕"    # HELLO
```

## nato

`happy-cracking nato encode TEXT` writes the NATO phonetic word of each letter, in either case, and of each digit, separated by spaces, with the spellings `ALFA`, `JULIET`, and `XRAY`. Other characters, spaces included, are dropped, so `SOS` gives `SIERRA OSCAR SIERRA`.

`happy-cracking nato decode TEXT` reads words separated by whitespace in any case and prints one letter or digit per word. A word that is not in the table is refused with `Unknown NATO word:` and the word.

```sh
happy-cracking nato encode "hello"
happy-cracking nato decode "HOTEL ECHO LIMA LIMA OSCAR"    # HELLO
```

## phone

`happy-cracking phone encode TEXT` writes each letter, in either case, as the presses of the phone keypad key that carries it, from `2` for A to `9999` for Z. Letters on the same key are joined with `-`, letters on different keys are separated by a space, and a space becomes `0`. Other characters are dropped. Both `hello` and `HELLO` give `44 33 555-555 666`.

`happy-cracking phone decode TEXT` reads groups separated by whitespace and presses separated by `-` inside a group, and prints uppercase letters. A group `0`, or any run of `0`, is a space.

- A run that mixes digits is refused with `Mixed digits in press sequence:` and the run, and an empty run between two `-` with `Empty press sequence`.
- A run on key `1`, or longer than its key has letters, is refused with `Invalid press count N for key K`.

```sh
happy-cracking phone encode "hello"
happy-cracking phone decode "44 33 555-555 666"    # HELLO
```

## semaphore

`happy-cracking semaphore encode TEXT` writes each letter, in either case, as the positions of the two flags, `X-Y`, separated by spaces. The positions run from 1 for S, 2 for SW, 3 for W, 4 for NW, 5 for N, and 6 for NE to 7 for E and 8 for SE. Other characters are dropped.

`happy-cracking semaphore decode TEXT` reads pairs separated by whitespace and prints uppercase letters. The order of the flags counts, so `1-3` is B and `3-1` is K. A pair that is not in the table is refused with `Unknown semaphore code:` and the pair.

```sh
happy-cracking semaphore encode "hello"
happy-cracking semaphore decode "2-3 1-6 3-2 3-2 3-6"    # HELLO
```

## tapcode

`happy-cracking tapcode encode TEXT` writes each letter, in either case, as its row and its column in the 5 by 5 tap code square, as that many dots with a space between them. The square has no K, so K is written as C. Letters are separated by three spaces and words by ` / `, and other characters are dropped.

`happy-cracking tapcode decode TEXT` splits the text into words at ` / `, into letters at three spaces, and each letter into a row and a column at one space, and prints uppercase letters with one space between words.

- A letter that is not two groups separated by a space is refused with `Invalid tap code pair:` and the letter.
- A row or a column longer than 5 characters is refused with `Tap code values out of range (1-5):`, and one with a character other than `.` with `Invalid tap code characters:`.

```sh
happy-cracking tapcode encode "hello"
happy-cracking tapcode decode ".. ...   . .....   ... .   ... .   ... ...."    # HELLO
```

## Errors

Every refusal above ends the command through the `hc_error::Result` that `main` returns, with the message quoted above and nothing on standard output.
