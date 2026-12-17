# Classic ciphers

The classic cipher commands of `happy-cracking` encrypt, decrypt, and attack the ciphers met in CTF challenges, from ROT13 to Enigma, and the commands `otp`, `aes`, `des`, `rc4`, and `xor` work on bytes written as hex. Every command reads its data and keys from its arguments, never from standard input, and prints its result on standard output. [Classic ciphers](../architecture/classic-ciphers.md) and [Symmetric ciphers](../architecture/symmetric-ciphers.md) explain how they work.

```sh
happy-cracking rot13 TEXT
happy-cracking rot47 TEXT
happy-cracking caesar encrypt TEXT --shift N
happy-cracking caesar decrypt TEXT --shift N
happy-cracking caesar bruteforce TEXT
happy-cracking vigenere encrypt TEXT --key KEY
happy-cracking vigenere decrypt TEXT --key KEY
happy-cracking vigenere crack TEXT [--key-length N]
happy-cracking vigenere key-length TEXT [--max-length N]
happy-cracking beaufort encrypt TEXT --key KEY
happy-cracking beaufort decrypt TEXT --key KEY
happy-cracking gronsfeld encrypt TEXT --key DIGITS
happy-cracking gronsfeld decrypt TEXT --key DIGITS
happy-cracking atbash transform TEXT
happy-cracking affine encrypt TEXT --a A --b B
happy-cracking affine decrypt TEXT --a A --b B
happy-cracking affine bruteforce TEXT
happy-cracking railfence encrypt TEXT [--rails N]
happy-cracking railfence decrypt TEXT [--rails N]
happy-cracking railfence bruteforce TEXT [--max-rails N]
happy-cracking playfair encrypt TEXT --key KEY
happy-cracking playfair decrypt TEXT --key KEY
happy-cracking foursquare encrypt TEXT --key1 KEY --key2 KEY
happy-cracking foursquare decrypt TEXT --key1 KEY --key2 KEY
happy-cracking hill encrypt TEXT --key MATRIX
happy-cracking hill decrypt TEXT --key MATRIX
happy-cracking bifid encrypt TEXT --key KEY
happy-cracking bifid decrypt TEXT --key KEY
happy-cracking adfgvx encrypt TEXT --key GRID --transposition-key KEY
happy-cracking adfgvx decrypt TEXT --key GRID --transposition-key KEY
happy-cracking columnar encrypt TEXT --key KEY
happy-cracking columnar decrypt TEXT --key KEY
happy-cracking enigma encrypt TEXT [--rotors R] [--reflector U] [--rings S] [--position P] [--plugboard PAIRS]
happy-cracking enigma decrypt TEXT [--rotors R] [--reflector U] [--rings S] [--position P] [--plugboard PAIRS]
happy-cracking enigma crack TEXT --crib CRIB [--rotors R] [--reflector U] [--rings S] [--position P] [--plugboard PAIRS] [--navy] [--m4] [--search-rings] [--offset N] [--max-hits N]
happy-cracking baconian encode TEXT
happy-cracking baconian decode TEXT
happy-cracking polybius encrypt TEXT
happy-cracking polybius decrypt TEXT
happy-cracking otp encrypt TEXT --key HEX
happy-cracking otp decrypt HEX --key HEX
happy-cracking otp generate LENGTH
happy-cracking aes ecb-encrypt HEX --key HEX
happy-cracking aes ecb-decrypt HEX --key HEX
happy-cracking aes cbc-encrypt HEX --key HEX --iv HEX
happy-cracking aes cbc-decrypt HEX --key HEX --iv HEX
happy-cracking aes ecb-detect HEX
happy-cracking des encrypt HEX --key HEX
happy-cracking des decrypt HEX --key HEX
happy-cracking des tdes-encrypt HEX --key HEX
happy-cracking des tdes-decrypt HEX --key HEX
happy-cracking rc4 cipher HEX --key HEX
happy-cracking rc4 cipher-ascii TEXT --key TEXT
happy-cracking rc4 sbox HEX
happy-cracking substitution encode TEXT --alphabet ALPHABET
happy-cracking substitution decode TEXT --alphabet ALPHABET
happy-cracking substitution solve TEXT [--iterations N]
happy-cracking xor cipher HEX --key KEY [--ascii]
happy-cracking xor bruteforce HEX [--printable]
happy-cracking xor keylength HEX [--max-len N] [--top N]
happy-cracking xor crack HEX [--max-len N] [--top N] [--key-length N]
happy-cracking xor crib HEX --crib TEXT [--limit N]
```

The letter ciphers work on the ASCII letters of TEXT. `rot13`, `caesar`, `vigenere`, `beaufort`, `gronsfeld`, `atbash`, `affine`, `enigma`, and `substitution` keep the case of each letter and copy every other character, so spaces, punctuation, and characters outside ASCII stay in place. `playfair`, `foursquare`, `hill`, `bifid`, `adfgvx`, `baconian`, and `polybius` read only the letters of TEXT, and the digits for `adfgvx`, drop every other character, and print their letters in uppercase. `railfence` and `columnar` move every character, spaces included.

The `bruteforce`, `crack`, and `solve` subcommands and the `ASCII:` lines of `rc4` and `xor` print each text with a line feed, a tab, and a carriage return written as `\n`, `\t`, and `\r`, and every other control character written as `U+` and four hex digits, so a candidate cannot send a control sequence to the terminal. `xor crib` prints its key fragments and windows quoted, as the `{:?}` format of Rust writes them. The other commands print their result as it is.

## rot13

`happy-cracking rot13 TEXT` replaces each letter by the letter 13 places further in the alphabet. Running it on its own output gives TEXT back.

```sh
happy-cracking rot13 "Hello"    # Uryyb
```

## rot47

`happy-cracking rot47 TEXT` replaces each ASCII character from `!` to `~` by the character 47 places further in that range of 94 characters, so digits and symbols change as well as letters. Spaces and every other character stay as they are. Running it on its own output gives TEXT back.

```sh
happy-cracking rot47 "Hello, World! 123"
```

## caesar

`happy-cracking caesar encrypt TEXT --shift N` shifts each letter N places forward. `-s` is the short form of `--shift`, which is required and takes a whole number from 0 to 255, used modulo 26.

`happy-cracking caesar decrypt TEXT --shift N` shifts each letter N places back.

`happy-cracking caesar bruteforce TEXT` prints 26 lines, `Shift  0:` to `Shift 25:`, each followed by TEXT shifted that many places forward, so `Khoor` gives the line `Shift 23: Hello`. TEXT longer than 65536 bytes is refused with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`.

```sh
happy-cracking caesar encrypt "Hello" --shift 3
happy-cracking caesar decrypt "Khoor" --shift 3    # Hello
happy-cracking caesar bruteforce "Khoor"
```

## vigenere

`happy-cracking vigenere encrypt TEXT --key KEY` adds the letters of KEY to the letters of TEXT in turn, with A adding 0. `-k` is the short form of `--key`. KEY is read in either case, and a character of TEXT that is not a letter uses up no letter of KEY. A KEY that is empty or holds anything but ASCII letters is refused with `Key must be non-empty and contain only alphabetic characters`.

`happy-cracking vigenere decrypt TEXT --key KEY` subtracts the letters of KEY.

`happy-cracking vigenere crack TEXT` recovers the key by frequency analysis and prints `Key:` and the key, then `Plaintext:` and TEXT decrypted with it.

- `--key-length N`, or `-k N`, gives the length of the key, from 1 to 256. Without it, the length is the first candidate of the estimate that `key-length` prints, tried up to 20. When no candidate exists, the command stops with `Could not determine key length. Try specifying --key-length`.
- Each letter of the key is the shift whose letter counts in its column come closest to English by chi-squared. `vigenere_crack_cli_prints_plain_ascii` recovers `KEY` from 105 letters with `--key-length 3`.
- A length of 0 is refused with `Key length must be at least 1`, and a length above 256 with `Key length N exceeds the maximum allowed of 256 to prevent Denial of Service`.

`happy-cracking vigenere key-length TEXT` prints the line `Key length candidates (by Index of Coincidence):`, a header of `Length` and `IoC`, a rule of 20 dashes, and up to 10 lines of a key length and its average index of coincidence with 6 decimals, then an empty line and `Most likely key length:` followed by the first length. The lengths come in order of how close their index is to 0.0667, the index of English text, and when two indexes are equally close, the length that the distances between repeated runs of 3 to 5 letters point to more often comes first.

- `--max-length N`, or `-m N`, is the longest length tried, 20 by default and at most half the letters of TEXT. A value above 256 is refused with `Key length N exceeds the maximum allowed of 256 to prevent Denial of Service`.

Both `crack` and `key-length` refuse TEXT longer than 65536 bytes with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`.

```sh
happy-cracking vigenere encrypt "HELLO" --key "KEY"
happy-cracking vigenere decrypt "RIJVS" --key "KEY"
happy-cracking vigenere crack "RIJVSRIJVSRIJVS"
happy-cracking vigenere key-length "RIJVSRIJVSRIJVS"
```

## beaufort

`happy-cracking beaufort encrypt TEXT --key KEY` replaces each letter by the key letter minus the letter. The operation is its own inverse, so `decrypt` does the same. `-k` is the short form of `--key`, and KEY follows the rules of `vigenere`.

```sh
happy-cracking beaufort encrypt "HELLO" --key "KEY"
happy-cracking beaufort decrypt "DANZQ" --key "KEY"    # HELLO
```

## gronsfeld

`happy-cracking gronsfeld encrypt TEXT --key DIGITS` shifts the letters of TEXT forward by the digits of DIGITS in turn, so it is Vigenere with the shifts 0 to 9. `-k` is the short form of `--key`. `decrypt` shifts them back.

- An empty key is refused with `Key must be non-empty`, and a key with a character other than a digit with `Key must contain only digits (0-9)`.

```sh
happy-cracking gronsfeld encrypt "HELLO" --key "123"
happy-cracking gronsfeld decrypt "JSSOXIFPE" --key "31415"    # GRONSFELD
```

## atbash

`happy-cracking atbash transform TEXT` replaces A by Z, B by Y, and so on. Running it on its own output gives TEXT back.

```sh
happy-cracking atbash transform "HELLO"
```

## affine

`happy-cracking affine encrypt TEXT --a A --b B` replaces each letter x, counted from 0 for A, by `(A * x + B) mod 26`. `-a` and `-b` are the short forms. Both take a whole number, used modulo 26. A must be coprime with 26, so it is one of 1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, and 25 after the reduction, and any other A is refused with `'a' must be coprime with 26. Valid values: [1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, 25]`.

`happy-cracking affine decrypt TEXT --a A --b B` reverses it.

`happy-cracking affine bruteforce TEXT` decrypts TEXT with each of the 12 values of A and the 26 values of B and prints 312 lines that start with `a=` and `b=`, such as `a= 5, b= 8: HELLO` for `RCLLA`. TEXT longer than 65536 bytes is refused with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`.

```sh
happy-cracking affine encrypt "HELLO" --a 5 --b 8    # RCLLA
happy-cracking affine decrypt "RCLLA" --a 5 --b 8    # HELLO
happy-cracking affine bruteforce "RCLLA"
```

## railfence

`happy-cracking railfence encrypt TEXT` writes TEXT in a zigzag over the rails and reads the rails one after another. `--rails N`, or `-r N`, is the number of rails, 3 by default and at least 2. When N is as large as the number of characters of TEXT or larger, TEXT comes back unchanged.

`happy-cracking railfence decrypt TEXT` reverses it with the same `--rails`.

`happy-cracking railfence bruteforce TEXT` decrypts TEXT with every number of rails from 2 to `--max-rails N`, or `-m N`, 10 by default, and prints one line per number, `Rails 2:` and onwards. `HOREL OLLWD` gives the line `Rails 3: HELLO WORLD`.

- Fewer than 2 rails are refused with `Number of rails must be at least 2`.
- `--max-rails` above 10000 is refused with `Maximum rails N exceeds the maximum allowed of 10000 to prevent Denial of Service`, and TEXT longer than 65536 bytes with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`.

```sh
happy-cracking railfence encrypt "HELLO WORLD" --rails 3    # HOREL OLLWD
happy-cracking railfence decrypt "HOREL OLLWD" --rails 3    # HELLO WORLD
happy-cracking railfence bruteforce "HOREL OLLWD"
```

## playfair

`happy-cracking playfair encrypt TEXT --key KEY` builds a 5 by 5 square from the letters of KEY followed by the rest of the alphabet, with J read as I, and encrypts the letters of TEXT in pairs. `-k` is the short form of `--key`, and KEY must be ASCII letters.

- J is read as I, two equal letters of a pair are split by an X, and an odd last letter gets an X.
- Two letters in one row take their right neighbours, two letters in one column take the letters below them, and other pairs take the letters at the other corners of their rectangle.

`happy-cracking playfair decrypt TEXT --key KEY` reverses each pair and keeps the X letters that encryption added. An odd number of letters is refused with `Encrypted text must have even length`.

- A KEY that is empty or holds anything but ASCII letters is refused with `Key must be non-empty and contain only alphabetic characters`.

```sh
happy-cracking playfair encrypt "HELLO WORLD" --key "MONARCHY"
happy-cracking playfair decrypt "$(happy-cracking playfair encrypt 'FLAGSECRET' --key CIPHER)" --key CIPHER    # FLAGSECRET
```

## foursquare

`happy-cracking foursquare encrypt TEXT --key1 KEY --key2 KEY` encrypts the letters of TEXT in pairs with two plain squares of the alphabet without J and two squares built from `--key1` and `--key2`, which have no short forms. The first letter of each output pair comes from the square of `--key1` and the second from the square of `--key2`. J is read as I, and an odd last letter gets an X.

`happy-cracking foursquare decrypt TEXT --key1 KEY --key2 KEY` reverses it and keeps the X that encryption added.

- A key that is empty or holds anything but ASCII letters is refused with `Key1 must be non-empty and contain only alphabetic characters` or the same message for `Key2`.
- `decrypt` refuses an odd number of letters with `Encrypted text must have even length`.

```sh
happy-cracking foursquare encrypt "HELLO WORLD" --key1 "KEYONE" --key2 "KEYTWO"
happy-cracking foursquare decrypt "$(happy-cracking foursquare encrypt 'HELLOWORLD' --key1 ALPHA --key2 BRAVO)" --key1 ALPHA --key2 BRAVO    # HELLOWORLD
```

## hill

`happy-cracking hill encrypt TEXT --key MATRIX` multiplies each block of 2 or 3 letters by a key matrix modulo 26. `-k` is the short form of `--key`. MATRIX holds 4 or 9 whole numbers separated by spaces, row by row, each used modulo 26. The letters of TEXT count from 0 for A, and the last block is filled with X.

`happy-cracking hill decrypt TEXT --key MATRIX` multiplies by the inverse matrix modulo 26 and keeps the X that encryption added.

- A MATRIX that is not 4 or 9 numbers is refused with `Key matrix must be 2x2 (4 values) or 3x3 (9 values)`, and a value that is not a number with `Invalid number in key matrix`.
- `decrypt` refuses a matrix without an inverse modulo 26 with `Key matrix is not invertible mod 26`, and a number of letters that is not a multiple of the size with `Ciphertext length must be a multiple of matrix dimension (N)`. `encrypt` does not check the inverse, so it accepts a matrix whose output cannot be decrypted.

```sh
happy-cracking hill encrypt "HELLO" --key "6 24 1 13 16 10 20 17 15"
happy-cracking hill decrypt "POH" --key "6 24 1 13 16 10 20 17 15"    # ACT
```

## bifid

`happy-cracking bifid encrypt TEXT --key KEY` writes the row and the column of each letter in the square of KEY, reads all the rows and then all the columns as pairs, and turns each pair back into a letter. The whole message is one period. `-k` is the short form of `--key`, J is read as I, and KEY follows the rules of `playfair`.

`happy-cracking bifid decrypt TEXT --key KEY` reverses it.

```sh
happy-cracking bifid encrypt "HELLO" --key "KEY"
happy-cracking bifid decrypt "FNNVD" --key "A"    # HELLO
```

## adfgvx

`happy-cracking adfgvx encrypt TEXT --key GRID --transposition-key KEY` writes each letter and digit of TEXT as its row and its column in a 6 by 6 grid, as two of the letters `ADFGVX`, and then transposes the result by columns in the alphabetical order of the letters of KEY. Other characters of TEXT are dropped.

- `--key GRID`, or `-k GRID`, is 36 letters and digits, read in either case, or `default` for `A` to `Z` followed by `0` to `9`. A GRID that is not 36 characters is refused with `Grid key must be exactly 36 characters (A-Z and 0-9)`, one with another character with `Grid key must contain only letters A-Z and digits 0-9`, and a character of TEXT that the grid lacks with `Character 'C' not in grid`.
- `--transposition-key KEY`, or `-t KEY`, must be ASCII letters and at most 1000000 bytes long. Otherwise it is refused with `Transposition key must be non-empty and contain only alphabetic characters` or `Transposition key exceeds maximum length of 1000000 to prevent Denial of Service`.

`happy-cracking adfgvx decrypt TEXT --key GRID --transposition-key KEY` reads only the letters `ADFGVX` of TEXT, in either case, and prints uppercase letters and digits. An odd number of them is refused with `Invalid ciphertext: fractionated text has odd length`.

```sh
happy-cracking adfgvx encrypt "HELLO" --key "default" --transposition-key "KEY"
happy-cracking adfgvx decrypt "$(happy-cracking adfgvx encrypt 'HELLOWORLD' --key default --transposition-key CARGO)" --key default --transposition-key CARGO    # HELLOWORLD
```

## columnar

`happy-cracking columnar encrypt TEXT --key KEY` writes every character of TEXT in rows as long as KEY, fills the last row with X, and reads the columns in the alphabetical order of the letters of KEY, with equal letters read left to right. `-k` is the short form of `--key`.

`happy-cracking columnar decrypt TEXT --key KEY` reverses it and keeps the X that encryption added.

- KEY must be ASCII letters and at most 1000000 bytes long. Otherwise it is refused with `Key must be non-empty and contain only alphabetic characters` or `Key exceeds maximum length of 1000000 to prevent Denial of Service`.
- `decrypt` refuses a TEXT whose length is not a multiple of the length of KEY with `Ciphertext length must be a multiple of key length`.

```sh
happy-cracking columnar encrypt "HELLO WORLD" --key "ZEBRA"
happy-cracking columnar decrypt "EWDLOXHOLLRX" --key "HACK"    # HELLOWORLDXX
```

## enigma

`happy-cracking enigma encrypt TEXT` runs TEXT through an Enigma I, M3, or M4. Only the ASCII letters go through the machine and move its rotors, and they keep their case. The machine is its own inverse, so `decrypt` does the same. With the default settings, `AAAAA` gives `BDZGO`.

- `--rotors R` names the moving rotors from left to right, `I II III` by default. It takes three distinct rotors from `I` to `VIII`, or `1` to `8`, separated by spaces or commas, or `BETA` or `GAMMA` followed by three moving rotors for an M4.
- `--reflector U` is `B` by default. It takes `A`, `B`, or `C`, and for an M4 the thin `B` or `C`, also written `B-THIN` or `C-THIN`.
- `--rings S` and `--position P` set the ring settings and the window positions, `AAA` by default. Each takes one word of letters such as `QWE`, or values separated by spaces or commas that are letters or numbers from 1 to 26, such as `1 1 22`. An M4 takes 4 values, and 3 values leave its greek rotor at A.
- `--plugboard PAIRS` swaps pairs of letters, none by default. It takes pairs such as `AB CD` or one run such as `ABCD`, at most 13 pairs, and refuses a letter paired with itself or used twice.

`happy-cracking enigma crack TEXT --crib CRIB` searches for the settings under which the letters of TEXT decrypt to text that holds the letters of CRIB, a known part of the plaintext. For each match it prints a line `rotors=R reflector=U rings=S position=P offset=N`, where N counts letters from 0, and then the decrypted letters in uppercase. The matches come in order of offset, rotors, and position. With no match, the command stops with `no settings matched the crib`.

- `--rotors`, `--reflector`, `--rings`, `--position`, and `--plugboard` take the forms of `encrypt` and fix that part of the search. Without them, every order of three distinct rotors from `I` to `V` is tried, both reflectors `B` and `C`, the ring settings `AAA`, every window position, and an empty plugboard.
- `--navy` adds the rotors `VI` to `VIII` to the rotors tried.
- `--m4` turns on the M4 search, which takes its greek rotor from `--rotors` and tries the thin reflectors. Without `--rotors` it is refused with `M4 search needs --rotors`. Fixed rotors that start with a greek rotor search the M4 without `--m4`.
- `--search-rings` tries all 17576 ring settings of the moving rotors and needs `--position`. Without it, the command stops with `--search-rings needs --position`.
- `--offset N` accepts the crib only at letter N of the decrypted letters.
- `--max-hits N` stops after N matches, 20 by default and at most 256.
- With `--position`, the search stops at the first match and prints that one. Without it, the settings are tried in parallel, and up to `--max-hits` matches are printed.

`crack` refuses a CRIB without letters with `crib must contain a letter`, a TEXT with fewer letters than CRIB with `ciphertext is shorter than the crib`, a TEXT of more than 4096 letters with `Enigma crack input exceeds maximum of 4096 letters to prevent Denial of Service`, a `--max-hits` above 256 with `Enigma crack hit limit N exceeds the maximum allowed of 256 to prevent Denial of Service`, and a search of more than 20000000 machine runs with `search space N exceeds 20000000`. A setting that is not valid is refused with the messages of `encrypt`, such as `rotors must be distinct`, `unknown rotor`, `unknown reflector`, `setting must be A-Z or 1-26`, or `plugboard letter used twice`.

```sh
happy-cracking enigma encrypt "HELLO"
happy-cracking enigma decrypt "ILBDA"
happy-cracking enigma crack "BDZGO" --crib "AAAAA"
```

## baconian

`happy-cracking baconian encode TEXT` writes each letter as five of `A` and `B`, separated by spaces, in Bacon's alphabet of 24 letters, in which I and J share `ABAAA` and U and V share `BAABB`. Other characters are dropped.

`happy-cracking baconian decode TEXT` reads groups of five `A` and `B` in either case, separated by whitespace, and prints I for `ABAAA` and U for `BAABB`. Any other group is refused with `Invalid Baconian pattern:` and the group.

```sh
happy-cracking baconian encode "HELLO"                            # AABBB AABAA ABABA ABABA ABBAB
happy-cracking baconian decode "AABBB AABAA ABABA ABABA ABBAB"    # HELLO
```

## polybius

`happy-cracking polybius encrypt TEXT` writes each letter as its row and its column, from 1 to 5, in the square `ABCDE`, `FGHIK`, `LMNOP`, `QRSTU`, `VWXYZ`, with J read as I, and separates the pairs with spaces. Other characters are dropped.

`happy-cracking polybius decrypt TEXT` reads the pairs separated by whitespace and prints uppercase letters.

- A pair that is not two characters is refused with `Invalid Polybius pair:`, a pair with a character that is not a digit with `Invalid digit in pair:`, and a digit outside 1 to 5 with `Polybius coordinates out of range (1-5):`, each followed by the pair.

```sh
happy-cracking polybius encrypt "HELLO"             # 23 15 31 31 34
happy-cracking polybius decrypt "23 15 31 31 34"    # HELLO
```

## otp

`happy-cracking otp encrypt TEXT --key HEX` XORs the UTF-8 bytes of TEXT with the bytes of the hex key and prints the result as lowercase hex. `-k` is the short form of `--key`. The key must have at least as many bytes as TEXT, and key bytes beyond TEXT are not used but must still be valid hex.

`happy-cracking otp decrypt HEX --key HEX` XORs the hex ciphertext with the hex key and prints the result as text.

`happy-cracking otp generate LENGTH` makes no key. It prints how many bytes and hex characters a key for LENGTH bytes needs and the command `head -c LENGTH /dev/urandom | xxd -p | tr -d '\n'`, with LENGTH filled in, that reads one.

- A key shorter than the data is refused with `Key length (N bytes) must be >= input length (M bytes)` or `Key length (N bytes) must be >= ciphertext length (M bytes)`.
- Text that is not hex is refused with `Failed to decode hex input`, and a decrypted result that is not UTF-8 with `Decrypted data is not valid UTF-8`.
- Hex longer than 16777216 bytes of data is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.
- A LENGTH whose number of hex characters overflows is refused with `OTP key length overflows hex character count`.

```sh
happy-cracking otp encrypt "Hello" --key "0102030405"
happy-cracking otp decrypt "4869" --key "0000"    # Hi
happy-cracking otp generate 16
```

## aes

`happy-cracking aes ecb-encrypt HEX --key HEX` encrypts each 16-byte block of the hex input alone with AES-128 and prints lowercase hex. `ecb-decrypt` decrypts the same way. `-k` is the short form of `--key`, which takes 16 bytes as 32 hex digits.

`happy-cracking aes cbc-encrypt HEX --key HEX --iv HEX` encrypts in CBC mode, with each plaintext block XORed with the previous ciphertext block, the IV for the first. `--iv` has no short form and takes 16 bytes as 32 hex digits. `cbc-decrypt` reverses it.

No mode adds or removes padding, so the input must be a whole number of 16-byte blocks. The `padding` command adds and removes PKCS#7 padding.

`happy-cracking aes ecb-detect HEX` cuts the hex input into 16-byte blocks and looks for repeated blocks. It prints `ECB mode detected! Found N duplicate block(s):` and `The ciphertext contains repeated 16-byte blocks, suggesting ECB mode.` when it finds some, and `No duplicate blocks found. Likely not ECB mode.` otherwise.

- An empty input is refused with `Input must not be empty`, and an input that is not a whole number of blocks with `Input length must be a multiple of 16 bytes, got N bytes`.
- A key or an IV of fewer than 16 bytes is refused with `AES-128 key must be exactly 16 bytes (32 hex chars), got N bytes` or `IV must be exactly 16 bytes (32 hex chars), got N bytes`, and one of more than 16 bytes with `Input exceeds maximum size of 16 bytes to prevent Denial of Service`.
- Text that is not hex is refused with `Failed to decode hex input`, and an input of more than 16777216 bytes with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

```sh
happy-cracking aes ecb-encrypt "00112233445566778899aabbccddeeff" --key "000102030405060708090a0b0c0d0e0f"
happy-cracking aes ecb-decrypt "3ad77bb40d7a3660a89ecaf32466ef97" --key "2b7e151628aed2a6abf7158809cf4f3c"    # 6bc1bee22e409f96e93d7e117393172a
happy-cracking aes cbc-encrypt "00112233445566778899aabbccddeeff" --key "00112233445566778899aabbccddeeff" --iv "00000000000000000000000000000000"
happy-cracking aes cbc-decrypt "$(happy-cracking aes cbc-encrypt 00112233445566778899aabbccddeeff --key 00112233445566778899aabbccddeeff --iv 00000000000000000000000000000000)" --key 00112233445566778899aabbccddeeff --iv 00000000000000000000000000000000    # 00112233445566778899aabbccddeeff
happy-cracking aes ecb-detect "00112233445566778899aabbccddeeff00112233445566778899AABBCCDDEEFF"    # ECB mode detected! Found 1 duplicate block(s):
```

## des

`happy-cracking des encrypt HEX --key HEX` encrypts each 8-byte block of the hex input alone with DES and prints lowercase hex. `decrypt` decrypts the same way. `-k` is the short form of `--key`, which takes 8 bytes as 16 hex digits.

`happy-cracking des tdes-encrypt HEX --key HEX` and `tdes-decrypt` do the same with Triple-DES in the EDE3 form, with a key of 24 bytes as 48 hex digits.

- An empty input is refused with `Input must not be empty`, and an input that is not a whole number of 8-byte blocks with `Input length must be a multiple of 8 bytes, got N bytes`.
- A short key is refused with `DES key must be exactly 8 bytes (16 hex chars), got N bytes` or `Triple-DES key must be exactly 24 bytes (48 hex chars), got N bytes`, and a longer one with `Input exceeds maximum size of 8 bytes to prevent Denial of Service` or the same message with 24 bytes.
- Text that is not hex is refused with `Failed to decode hex input`, and an input of more than 16777216 bytes with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

```sh
happy-cracking des encrypt "0123456789abcdef" --key "133457799bbcdff1"
happy-cracking des decrypt "$(happy-cracking des encrypt 4e6f772069732074 --key 0123456789abcdef)" --key 0123456789abcdef    # 4e6f772069732074
happy-cracking des tdes-decrypt "$(happy-cracking des tdes-encrypt 0123456789abcdef --key 0123456789abcdef0123456789abcdef0123456789abcdef)" --key 0123456789abcdef0123456789abcdef0123456789abcdef    # 0123456789abcdef
```

## rc4

`happy-cracking rc4 cipher HEX --key HEX` XORs the hex input with the RC4 keystream of the hex key. It prints `Hex:` and the result in lowercase hex, and `ASCII:` and the result as text when the result is UTF-8. `-k` is the short form of `--key`. RC4 is its own inverse, so the same command decrypts.

`happy-cracking rc4 cipher-ascii TEXT --key TEXT` does the same with the UTF-8 bytes of the input and of the key, and prints the same two lines.

`happy-cracking rc4 sbox HEX` prints `S-box state after KSA:`, a header of the column numbers `00` to `0F`, a rule, and the 256 bytes of the state after the key schedule of the hex key, in 16 rows labelled `00 |` to `F0 |`.

- An empty key is refused with `RC4 key must not be empty`.
- Text that is not hex is refused with `Failed to decode hex input`.
- An input or a key of more than 16777216 bytes is refused with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`.

```sh
happy-cracking rc4 cipher "506c61696e74657874" --key "4b6579"    # Hex: bbf316e8d940af0ad3
happy-cracking rc4 cipher-ascii "Hello" --key "Key"
happy-cracking rc4 sbox "4b6579"
```

## substitution

`happy-cracking substitution encode TEXT --alphabet ALPHABET` replaces A by the first letter of ALPHABET, B by the second, and so on. `-a` is the short form of `--alphabet`, which takes the 26 letters of the alphabet in any order and either case.

`happy-cracking substitution decode TEXT --alphabet ALPHABET` reverses the mapping.

- An ALPHABET of another length is refused with `Alphabet must be exactly 26 characters, got N`, one with a character that is not a letter with `Alphabet must contain only letters`, and one with a repeated letter with `Alphabet must not contain duplicate letters`.

`happy-cracking substitution solve TEXT` searches for the key that makes TEXT read most like English and prints `Best key:` and the plaintext letter of each ciphertext letter from A to Z, `Score:` and the average weight of the letter pairs with 2 decimals, and `Plaintext:` and TEXT decrypted. It starts from the key that matches the letter frequencies of TEXT to English and swaps two letters of the key at a time, keeping a swap when it makes common English letter pairs more frequent. The swaps come from a generator with a fixed seed, so the same TEXT and `--iterations` always give the same result.

- `--iterations N`, or `-i N`, is the number of swaps tried, 5000 by default and at most 1000000. More are refused with `Hill-climbing iterations N exceeds the maximum allowed limit of 1000000 to prevent Denial of Service`.
- TEXT longer than 65536 bytes is refused with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`.

```sh
happy-cracking substitution encode "HELLO" --alphabet "ZYXWVUTSRQPONMLKJIHGFEDCBA"    # SVOOL
happy-cracking substitution decode "SVOOL" --alphabet "ZYXWVUTSRQPONMLKJIHGFEDCBA"    # HELLO
happy-cracking substitution solve "Itssg"
```

## xor

`happy-cracking xor cipher HEX --key KEY` XORs the hex input with KEY, repeated over the input. It prints `Hex:` and the result in lowercase hex, and `ASCII:` and the result as text when the result is UTF-8. `-k` is the short form of `--key`, which is hex, or the bytes of the text with `--ascii`. An empty key leaves the input unchanged.

`happy-cracking xor bruteforce HEX` tries the 256 keys of one byte and prints `Key 0xNN:` and the result for each key whose result is UTF-8. With `--printable`, it prints only the keys whose result is all printable ASCII and spaces. The input can be at most 32768 bytes.

`happy-cracking xor keylength HEX` ranks the key lengths from 2 upwards by the normalized Hamming distance between neighbouring blocks of the input, the lowest first. It prints `Top N likely key lengths (lower distance = more likely):` and one numbered line per length with `length=` and `normalized distance=` with 4 decimals. When the input has fewer than 4 bytes, or `--max-len` is below 2, it prints `Input too short to detect key length`.

- `--max-len N` is the longest length tried, 40 by default and at most 256, and also at most half the input.
- `--top N` is the number of lengths printed, 5 by default.

`happy-cracking xor crack HEX` recovers a repeating key. It takes the best lengths of `keylength` and the length 1, finds for each byte of the key the value that makes its column read most like English, and prints the candidates, the best first. Each candidate is a line `=== Candidate N (score=S, key_len=L) ===`, `Key (hex):` and the key, `Key (ascii):` and the key when it is all ASCII graphic characters, `Plaintext:` and the decrypted text, or `Plaintext (hex):` when it is not UTF-8, and an empty line.

- `--max-len N` is the longest length tried, 40 by default and at most 256.
- `--top N` is the number of lengths tried, 3 by default and at most 32.
- `--key-length N` tries only that length, from 1 to 256.
- An empty input is refused with `Input is empty`.

`happy-cracking xor crib HEX --crib TEXT` slides TEXT, a known part of the plaintext, over the input. At each offset it XORs the input under TEXT with TEXT to get a key fragment, decrypts up to 8 bytes on each side with that fragment repeated, and prints the offset when at least 60 percent of that window is printable. Each line holds `offset=`, `key_frag(hex)=`, `key_frag(ascii)=`, and `window=`.

- `-c` is the short form of `--crib`. An empty crib is refused with `Crib must not be empty`, and a crib longer than the input with `Crib longer than ciphertext`.
- `--limit N` is the number of lines printed, 20 by default and at most 10000. When there are more, the last line is `... additional hits omitted (raise --limit)`. When there are none, the command prints `No crib positions produced printable key fragments`.

Every `xor` subcommand refuses text that is not hex with `Failed to decode input hex`, and an input or a key of more than 16777216 bytes with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`, or of more than 32768 bytes for `bruteforce`. A `--key-length` of 0 is refused with `Key length must be at least 1`, a `--max-len` or `--key-length` above 256 with `Key length N exceeds the maximum allowed of 256 to prevent Denial of Service`, a `--top` of `crack` above 32 with `Crack candidate limit N exceeds the maximum allowed of 32 to prevent Denial of Service`, a crib above 256 bytes with `Crib exceeds maximum length of 256 bytes to prevent Denial of Service`, and a `--limit` above 10000 with `Crib hit limit N exceeds the maximum allowed of 10000 to prevent Denial of Service`.

```sh
happy-cracking xor cipher "48656c6c6f" --key "41"
happy-cracking xor bruteforce "48656c6c6f" --printable
happy-cracking xor keylength "00112233445566778899aabbccddeeff" --max-len 40
happy-cracking xor crack "<hex>" --max-len 40
happy-cracking xor crib "<hex>" --crib "flag{"
```

## Errors

Every refusal above ends the command through the `hc_error::Result` that `main` returns, with the message quoted above and nothing on standard output.
