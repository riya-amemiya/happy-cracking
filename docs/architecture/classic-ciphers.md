# Classic ciphers

`hc-cipher` in `crates/crypto/cipher` holds the classic ciphers. Of its 20
modules, `polybius_utils` and `shared` are helpers that other modules call,
and `rot` has no action enum. `ClassicCipherCommands` in
`crates/app/happy-cracking/src/main.rs` calls `rot::rot13` and `rot::rot47`
for the `rot13` and `rot47` commands and hands the action of the other 17
commands, `caesar`, `vigenere`, `beaufort`, `gronsfeld`, `atbash`,
`railfence`, `affine`, `playfair`, `foursquare`, `hill`, `bifid`, `adfgvx`,
`columnar`, `enigma`, `baconian`, `polybius`, and `substitution`, to the
`run` of their module. The same enum holds `xor`, `otp`, `aes`, `des`, and
`rc4`, which [Symmetric ciphers](symmetric-ciphers.md) covers.
[Classic ciphers](../readme/classic-ciphers.md) is the user guide of the
commands.

The crate depends on `hc-math` for the `gcd` that `affine` checks its key
with, and on `hc-par` for the parallel search of `enigma::crack`.

```mermaid
flowchart LR
    rotate["rot::rotate"] --> caesar["caesar"]
    rotate --> rot13["rot::rot13"]
    square["polybius_utils::build_polybius_square"] --> playfair["playfair"]
    square --> foursquare["foursquare"]
    square --> bifid["bifid"]
    order["shared::column_order"] --> columnar["columnar"]
    order --> adfgvx["adfgvx"]
    gcd["hc_math::mathtools::gcd"] --> affine["affine"]
    par["hc_par::map"] --> crack["enigma::crack"]
```

## Ciphers on single letters

`rot::rotate`, `caesar`, `atbash`, `affine`, `vigenere`, `beaufort`,
`gronsfeld`, and the `encode` and `decode` of `substitution` work on the
bytes of the input. They change ASCII letters only, keep their case, and copy
every other byte, so the bytes of a multibyte UTF-8 character pass through,
as the comment above `key_shifts` in `vigenere.rs` notes. `rot::rot47` maps
every byte from 33 to 126 to the byte 47 places further in that range,
wrapping by 94, and copies the other bytes.

`rotate`, `rot47`, and `atbash::transform` run one loop over the bytes with
signed compares and selects without branches, which LLVM vectorizes on its
own, so they have no SIMD intrinsics and no `unsafe`. `rotate` takes the
shift modulo 26.
`rotate_simd_tails_match_ref`, `rot47_simd_tails_match_ref`, and
`transform_simd_tails_match_ref` compare these paths with a byte-at-a-time
reference in the test file for every length from 0 to 40.

| Module | Key | Encrypt | Decrypt |
| --- | --- | --- | --- |
| `rot`, `caesar` | A shift, taken modulo 26 | `rotate(input, shift)` | `rotate(input, (26 - shift % 26) % 26)` |
| `atbash` | None | A to Z, B to Y, and so on | The same transform |
| `affine` | `a` coprime with 26 and `b`, both taken modulo 26 | `(a * x + b) % 26` | `a_inv * (y - b + 26) % 26` |
| `vigenere` | ASCII letters in either case | Letter plus key letter | Letter minus key letter |
| `beaufort` | ASCII letters in either case | Key letter minus letter | The same operation |
| `gronsfeld` | The digits 0 to 9 | Letter plus digit | Letter minus digit |
| `substitution` | 26 distinct letters in either case | A to Z mapped to the alphabet | The inverse mapping |

`affine` reduces `a` and `b` with `rem_euclid(26)` in `reduce_key` and
refuses an `a` whose `hc_math::mathtools::gcd` with 26 is not 1 with
`'a' must be coprime with 26. Valid values: [1, 3, 5, 7, 9, 11, 15, 17, 19, 21, 23, 25]`.
`mod_inverse` finds the inverse of `a` by trying 1 to 25. Because both
values are reduced first, `test_encrypt_equivalent_a_mod_26` passes
`i32::MAX` and gets the result of 23.

`vigenere`, `beaufort`, and `gronsfeld` move to the next key letter or digit
only after an ASCII letter, so spaces and punctuation do not use up the key.
`beaufort::encrypt` and `beaufort::decrypt` both call `cipher`, because
`(key - plaintext) % 26` is its own inverse. A key that is empty or holds
anything but ASCII letters is refused with
`Key must be non-empty and contain only alphabetic characters`, and the key
of `gronsfeld` with `Key must be non-empty` or
`Key must contain only digits (0-9)`.

`substitution` checks its alphabet in `validate_alphabet`, which uppercases
it and refuses it with `Alphabet must be exactly 26 characters, got N`,
`Alphabet must contain only letters`, or
`Alphabet must not contain duplicate letters`. `apply_letter_map` builds a
table of 256 bytes from the mapping, with the lowercase letters mapped to the
lowercase form of their image, and passes the input through it once.

## Polybius squares

`polybius_utils::build_polybius_square` uppercases the key, follows it with
`A` to `Z`, keeps the ASCII letters, reads J as I, and keeps the first
occurrence of each letter. J is marked as seen before the first letter is
read, so the square holds the 25 letters without J. `build_reverse_lookup`
turns the square into a table of 128 entries from character to cell, with
`0xFF` for a character outside the square, and `find_in_square_fast` turns a
cell into `(row, column)` as `(index / 5, index % 5)`. `find_in_square` gives
the same answer with a linear scan.

`playfair`, `foursquare`, and `bifid` take the square from their key, refuse
a key that is empty or holds anything but ASCII letters, keep only the
letters of the input, read J as I, and write uppercase letters.

- `playfair` cuts the letters into pairs. A pair of two equal letters becomes
  the first letter and X, and the second letter starts the next pair. An odd
  last letter is paired with X. Two letters in one row move to their right
  neighbours, two letters in one column move down, and other pairs swap
  columns, so each letter takes the column of the other. `decrypt` moves the
  other way, with a shift of 4 instead of 1, and refuses an odd count of
  letters with `Encrypted text must have even length`. ASCII input is read
  byte by byte in `encrypt_ascii`, and other input goes through
  `to_uppercase` in `encrypt_chars`, so `test_eszett_expands_like_ss` reads
  the sharp s as SS.
- `foursquare` looks the plaintext pair up in `STANDARD_SQUARE`, the alphabet
  without J, and takes the first output letter from the square of `--key1`
  at the row of the first letter and the column of the second, and the
  second output letter from the square of `--key2` at the row of the second
  letter and the column of the first. An odd count of letters gets an X on
  encryption and is refused on decryption.
- `bifid` writes the row and the column of every letter, reads all the rows
  and then all the columns as pairs, and turns each pair back into a letter.
  The whole message is one period. `decrypt` splits the coordinates of the
  ciphertext into a first half of rows and a second half of columns. ASCII
  input is read byte by byte, and other input goes through `to_uppercase`,
  so a sharp s is still read as SS.

`polybius` has its own fixed `GRID`, the alphabet without J, and no key. It
writes each letter as its row and column, both from 1 to 5, and separates
the pairs with spaces. `decrypt` refuses a token that is not two characters
with `Invalid Polybius pair:`, a token with a character that is not a digit
with `Invalid digit in pair:`, and a digit outside 1 to 5 with
`Polybius coordinates out of range (1-5):`.

## Hill cipher

`hill` reads `--key` as numbers separated by whitespace, takes each modulo 26
as it parses it, and refuses a count other than 4 or 9 with
`Key matrix must be 2x2 (4 values) or 3x3 (9 values)` and a token that is not
an `i64` with `Invalid number in key matrix`. The values are reduced before
any product, so `test_encrypt_equivalent_key_mod_26` and
`test_roundtrip_extreme_matrix_entries` pass entries near `i64::MAX` and
`i64::MIN`. The letters of the input become the numbers 0 to 25, the last
block is filled with X, and output letter `i` of a block is the sum of
`m[i][j] * v[j]` modulo 26. `encrypt` does not check that the matrix can be
inverted. `decrypt` inverts the determinant modulo 26 by trying 1 to 25,
builds the inverse from the adjugate, refuses a matrix without an inverse
with `Key matrix is not invertible mod 26`, and refuses a count of letters
that is not a multiple of the size with
`Ciphertext length must be a multiple of matrix dimension (N)`.

## Baconian cipher

`baconian` uses Bacon's alphabet of 24 letters, in which I and J share index
8 and U and V share index 19. A letter becomes the five bits of its index,
written with A for 0 and B for 1, so `BACON_PATTERNS` runs from `AAAAA` for A
to `BABBB` for Z. `encode` drops every other character and separates the
patterns with spaces. `decode` reads tokens separated by whitespace, takes A
and B in either case, refuses a token that is not five A and B or whose index
is above 23 with `Invalid Baconian pattern:`, and writes I for index 8 and U
for index 19. ASCII input is scanned as bytes; other input still splits on
Unicode whitespace.

## Transpositions

`shared::column_order(key)` uppercases the key and ranks its columns by
letter, with equal letters ranked by position, and returns the rank of each
column. `columnar` and `adfgvx` read the columns in the order of those ranks.

- `columnar::encrypt` fills every character of the input, letters or not,
  into rows of the key length, pads the last row with X, and writes the
  columns in rank order. `decrypt` refuses a length that is not a multiple of
  the key length with `Ciphertext length must be a multiple of key length`
  and keeps the padding X in its output. ASCII input is moved as bytes, and
  other input as `char` values, so `test_unicode_roundtrip_keeps_scalars`
  keeps an emoji whole.
- `adfgvx` takes a grid of 36 letters and digits from `--key`, or
  `DEFAULT_GRID`, `A` to `Z` and `0` to `9`, when the key is `default` in any
  case. It refuses a grid that is not 36 characters with
  `Grid key must be exactly 36 characters (A-Z and 0-9)` or that holds
  another character with
  `Grid key must contain only letters A-Z and digits 0-9`, and does not check
  the grid for repeated characters. `encrypt` uppercases
  the input, drops what is not a letter or a digit, refuses a character that
  the grid lacks with `Character 'C' not in grid`, and writes the row and the
  column of each character as two of `ADFGVX`. It then reads that text in
  columns of the transposition key, in rank order, without padding. `decrypt`
  keeps only the letters `ADFGVX`, refuses an odd count with
  `Invalid ciphertext: fractionated text has odd length`, and rebuilds the
  column lengths, in which the columns before position `total % tk_len` are
  one row longer than the others when that remainder is not 0.
- `railfence` visits the indices of the input rail by rail in
  `visit_zigzag_indices`. The first and the last rail step by
  `2 * (rails - 1)`, and a middle rail alternates steps of
  `2 * (rails - 1) - 2 * rail` and `2 * rail`. `encrypt` writes the input in
  that order, and `decrypt` puts each character back at the index it was
  visited from. Both refuse fewer than 2 rails with
  `Number of rails must be at least 2`, and both return the input unchanged
  when the rails are as many as its characters or more, which the comment in
  `encrypt_chars` gives as the guard against a massive allocation for 100
  million rails on 10 characters.

## Brute force and key recovery

| Command | Candidates | Ranking | Bounds |
| --- | --- | --- | --- |
| `caesar bruteforce` | The 26 shifts, printed as `Shift  N:` | None | Input of `MAX_BRUTEFORCE_BYTES`, 65536 bytes |
| `affine bruteforce` | The 12 values of `VALID_A` times the 26 values of `b`, printed as `a= A, b= B:` | None | Input of `MAX_BRUTEFORCE_BYTES`, 65536 bytes |
| `railfence bruteforce` | Rails from 2 to `--max-rails`, printed as `Rails N:` | None | `MAX_RAILS`, 10000, and input of `MAX_BRUTEFORCE_BYTES`, 65536 bytes |
| `vigenere key-length` | Key lengths from 1 to the smallest of `--max-length`, 256, and half the letters | Distance of the average index of coincidence from 0.0667, then Kasiski count | Input of `MAX_CRACK_BYTES`, 65536 bytes, and `MAX_KEY_LENGTH`, 256 |
| `vigenere crack` | One key per column | Chi-squared against `ENGLISH_FREQ` | The same as `key-length` |
| `substitution solve` | Swaps of two letters of the key | Sum of the bigram weights of `BIGRAM_HUNDREDTHS` | `MAX_SOLVE_ITERATIONS`, 1000000, and input of `MAX_SOLVE_BYTES`, 65536 bytes |
| `enigma crack` | Rotor orders, reflectors, rings, and positions | Exact match of the crib | `MAX_SCANS`, 20000000, `MAX_CRACK_LETTERS`, 4096, and `MAX_CRACK_HITS`, 256 |

The input limits are checked in `run`, so the library functions `rotate`,
`affine::decrypt`, `railfence::decrypt`, `vigenere::encrypt`, and
`substitution::solve` take longer input, as
`encrypt_decrypt_accept_input_beyond_bruteforce_cap`,
`encrypt_decrypt_accept_input_beyond_crack_cap`, and
`library_solve_stays_unbounded` require. The length checks
`check_bruteforce_input_len`, `check_crack_input_len`, and
`check_solve_input_len` take a limit and lower it to the constant of their
module, so a caller can tighten the limit and cannot raise it.

The candidates that these commands print go through
`display_caesar_text`, `display_affine_text`, `display_railfence_text`,
`display_vigenere_text`, and `display_substitution_text`, which write a line
feed, a tab, and a carriage return as `\n`, `\t`, and `\r` and every other
control character as `U+` and four hex digits. A candidate decryption of
hostile input therefore cannot reach the terminal as a control sequence. The
tests in `crates/app/happy-cracking/tests/` run the commands with an escape
sequence in the input and require that no raw carriage return or escape
character reaches standard output, and the library tests named
`decrypt_keeps_raw_control_characters` require the library functions to
return those characters unchanged.

`vigenere::estimate_key_length` keeps the ASCII letters of the input as 0 to
25 and returns nothing for fewer than 2 letters. For each key length it
averages, over the columns with at least 2 letters, the index of coincidence
`sum(c * (c - 1)) / (n * (n - 1))`. `kasiski_examination` finds every
repeated sequence of 3, 4, and 5 letters by sorting the sequences, encoded
as numbers in base 26, together with their positions, and adds one to each
factor from 2 to the key length limit that divides the distance between two
neighbouring repeats. The lengths are sorted by the distance of their index
from `ENGLISH_IOC`, 0.0667, and two equal distances by their Kasiski count,
the higher first, and the first 10 are kept. `vigenere crack` without
`--key-length` takes the first length that `estimate_key_length(input, 20)`
returns and stops with
`Could not determine key length. Try specifying --key-length` when there is
none. `recover_key` counts the letters of each column and picks the shift
whose chi-squared against `ENGLISH_FREQ` is lowest, and that shift is the key
letter. `test_crack_with_known_key_length` and `test_crack_longer_text`
recover `KEY` and `LEMON` this way.

`substitution::solve` starts from `frequency_based_initial_key`, which maps
the letters of the ciphertext, from the most frequent down, onto the English
letters of `ENGLISH_FREQ` in the same order. The score is the sum of
`BIGRAM_TABLE` over the neighbouring pairs of the letters of the text with
every other character removed, where `BIGRAM_HUNDREDTHS` gives 42 common
bigrams their frequency in hundredths of a percent. Each iteration draws two
letters from `SimpleRng`, a xorshift generator seeded with 42, and keeps the
swap only when it raises the score. The change in score is computed only for
the pairs around the positions of the two letters, which `pos` lists per
letter, and `stamp` marks each pair with the number of the iteration, so a
pair next to both letters counts once. The printed score is the total
divided by 100 and by the number of pairs, and the key lists, for each
ciphertext letter from A to Z, the plaintext letter it maps to. The seed is
fixed, so a run gives the same result every time, and
`test_solve_returns_result` pins the key `UCYLVMTNSDAGFKRJXIHPWEBQZO` after
10000 iterations.

## Enigma

`enigma` builds a `Machine` from three moving `Rotor` values, an optional
greek rotor for the M4, a reflector, and a plugboard. A `Rotor` keeps its
turnover positions, its ring setting, its window position, and the forward
and reverse maps of its wiring for every shift of the window minus the ring,
so a letter is one lookup in the map of the current shift.

| Rotor | Names accepted | Turnover |
| --- | --- | --- |
| I | `I`, `1` | Q |
| II | `II`, `2` | E |
| III | `III`, `3` | V |
| IV | `IV`, `4` | J |
| V | `V`, `5` | Z |
| VI, VII, VIII | `VI` to `VIII`, `6` to `8` | Z and M |
| BETA, GAMMA | `BETA`, `GAMMA`, U+0392, U+0393 | None |

The reflectors of the three-rotor machine are `A`, `B`, and `C`. With a
greek rotor, `B`, `B-THIN`, `BTHIN`, `THIN-B`, `THINB`, `BRUNO`, `UKW-B`, and
`UKWB` give the thin B reflector, the same names with C give the thin C
reflector, and any other name is refused.

```mermaid
flowchart LR
    key["Letter"] --> step["Machine::step"]
    step --> plugin["Plugboard"]
    plugin --> r["Right rotor"]
    r --> m["Middle rotor"]
    m --> l["Left rotor"]
    l --> g["Greek rotor, M4 only"]
    g --> ukw["Reflector"]
    ukw --> gi["Greek rotor backwards"]
    gi --> li["Left rotor backwards"]
    li --> mi["Middle rotor backwards"]
    mi --> ri["Right rotor backwards"]
    ri --> plugout["Plugboard"]
```

`Machine::step` runs before every letter. When the middle rotor stands at a
turnover, the left and the middle rotor step, which is the double step, and
otherwise the middle rotor steps when the right rotor stands at a turnover.
The right rotor always steps, and the greek rotor never does.
`right_notch_steps_middle`, `middle_notch_double_steps_left`, and
`rotor_vi_has_two_turnovers` pin this, `wikipedia_aaaaa_rings_a` pins
`AAAAA` to `BDZGO` on rotors I, II, and III with reflector B, and
`u264_m4_decrypts` decrypts a four-rotor message to text that starts with
`VONVONJLOOKS`. `run_machine` sends only the ASCII letters through the
machine, so only they step the rotors, keeps their case, and copies every
other byte. Encryption and decryption are the same `transform`.

The settings are split into tokens at commas and whitespace. `--rotors`
takes three distinct moving rotors, or a greek rotor and three, and refuses
anything else with
`Enigma needs three moving rotors, or BETA|GAMMA plus three` or
`rotors must be distinct`. `--rings` and `--position` take one word of 3
letters, or 4 with a greek rotor, or as many values that are each a letter
or a number from 1 to 26. With a greek rotor, three letters or three values
leave the greek rotor at A, as `m4_three_letter_settings_pad_greek_a`
requires. `--plugboard` takes
pairs of two letters, or one run of an even number of letters when no token
is two letters long, so `AB CD` and `ABCD` are equal. It refuses more than 13
pairs, a letter paired with itself, and a letter used twice.

```mermaid
flowchart TD
    start["crack"] --> letters["ASCII letters of the ciphertext and the crib"]
    letters --> checks{"Empty crib, shorter ciphertext, more than 4096 letters, or more than 256 hits"}
    checks -- yes --> refuse["Error"]
    checks -- no --> collide{"Crib shares a letter with the ciphertext at every offset"}
    collide -- yes --> none["No hits"]
    collide -- no --> pos{"--position given"}
    pos -- yes --> seq["One thread: every greek rotor, rotor order, reflector, and ring setting"]
    seq --> first["First setting whose output holds the crib"]
    pos -- no --> jobs["Jobs: greek rotor, rotor order, reflector, rings"]
    jobs --> bound{"Jobs times 26^3, or 26^4 for an M4, above MAX_SCANS"}
    bound -- yes --> space["search space N exceeds 20000000"]
    bound -- no --> par["hc_par::map, scan_job per job over every position"]
    par --> sort["Sort by offset, rotors, and position, keep --max-hits"]
```

`crack` has no score. A letter never leaves the machine as itself, so a crib
that shares a letter with the ciphertext at every offset cannot match, and
`crack` returns no hits before it builds the jobs. Otherwise it decodes all
the letters of the ciphertext for a setting and accepts the setting when the
crib appears in the result, at `--offset` when that option is given. The rotor orders are the fixed
`--rotors`, or every order of three distinct rotors from `ARMY`, I to V, or
from `NAVY`, I to VIII, with `--navy`, which gives 60 or 336 orders. The
reflectors are the fixed `--reflector`, or B and C, or the thin B and C for
an M4. The ring setting is the fixed `--rings` or AAA, and `--search-rings`
tries all 17576 settings and needs `--position`. An M4 search needs
`--rotors`, and fixed rotors with a greek rotor make the search an M4 search.

Without `--position`, each job scans the 17576 window positions, or 456976
for an M4, on a thread of `hc_par::map`, stops after `--max-hits` hits, and the
hits of all jobs are sorted and cut to `--max-hits`. The product of jobs and
positions must stay within `MAX_SCANS`, 20000000, and the navy pool with both
reflectors, the largest search the options allow, is 11811072 scans. With
`--position`, the loop runs on one thread, returns the first setting that
matches, and is not counted against `MAX_SCANS`.

## Limits and regression tests

| Constant | Module | Value | Guards |
| --- | --- | --- | --- |
| `MAX_BRUTEFORCE_BYTES` | `caesar`, `affine`, `railfence` | 65536 bytes | Input of `bruteforce` |
| `MAX_RAILS` | `railfence` | 10000 | `--max-rails` |
| `MAX_CRACK_BYTES` | `vigenere` | 65536 bytes | Input of `crack` and `key-length` |
| `MAX_KEY_LENGTH` | `vigenere` | 256 | `--key-length`, `--max-length`, and `recover_key` |
| `MAX_SOLVE_BYTES` | `substitution` | 65536 bytes | Input of `solve` in `run` |
| `MAX_SOLVE_ITERATIONS` | `substitution` | 1000000 | `--iterations`, in `solve` |
| `MAX_KEY_LEN` | `columnar` | 1000000 bytes | `--key` |
| `MAX_TRANSPOSITION_KEY_LEN` | `adfgvx` | 1000000 bytes | `--transposition-key`, checked before its characters are read |
| `MAX_CRACK_LETTERS` | `enigma` | 4096 letters | Ciphertext of `crack` |
| `MAX_CRACK_HITS` | `enigma` | 256 | `--max-hits` |
| `MAX_SCANS` | `enigma` | 20000000 | Jobs times window positions in `crack` |

Each refusal names its limit, and every refusal but the one of `MAX_SCANS`
ends with `to prevent Denial of Service`. These tests pin the behavior on
hostile input, and those of `railfence_dos.rs`, `columnar_dos.rs`, and
`adfgvx_test.rs` also require the answer within 100 ms.

- `crates/crypto/cipher/tests/railfence_dos.rs` encrypts and decrypts
  `Hello, World!` with 100000000 rails and gets it back unchanged, and runs
  `bruteforce` with 100000000 rails and with more than
  `MAX_BRUTEFORCE_BYTES` of input and gets a refusal.
- `crates/crypto/cipher/tests/columnar_dos.rs` encrypts and decrypts with a
  key of 10000000 letters and gets `exceeds maximum length`.
- `test_transposition_key_rejects_excessive_length` in `adfgvx_test.rs` does
  the same with a transposition key of 1000001 letters.
- `enigma_test.rs` refuses a ciphertext of 4097 letters and a hit limit of
  257, through `crack` and through `run`.
- `test_solve_rejects_excessive_iterations` and
  `run_rejects_oversized_solve_input` in `substitution_test.rs` refuse one
  iteration and one byte over the limits of `solve`.
- The `check_*` tests of `caesar_test.rs`, `affine_test.rs`,
  `railfence_test.rs`, and `vigenere_crack_test.rs` refuse one byte or one
  rail over each limit and accept the limit itself.
