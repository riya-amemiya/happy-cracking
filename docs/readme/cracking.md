# Cracking

`hashcrack` recovers the input of a hash from a wordlist, a wordlist with rules, a mask, a wordlist with numbers added, every string of a character set, or a precomputed table. `zipcrack` recovers the password of an encrypted ZIP archive from a wordlist, every string of a character set, a mask, or random strings, and lists the entries of an archive. Both commands search in parallel. [Cracking](../architecture/cracking.md) explains how they work.

```sh
happy-cracking hashcrack dict HASH --wordlist FILE [--algo ALGO] [--salt SALT] [--salt-position prefix|suffix]
happy-cracking hashcrack brute HASH --algo ALGO [--charset CHARS] [--preset NAME] [--min-len N] [--max-len N] [--salt SALT] [--salt-position prefix|suffix]
happy-cracking hashcrack lookup HASH --table FILE
happy-cracking hashcrack rule HASH --wordlist FILE [--rules FILE] [--algo ALGO]
happy-cracking hashcrack mask HASH --mask MASK --algo ALGO
happy-cracking hashcrack hybrid HASH --wordlist FILE [--algo ALGO] [--min-digits N] [--max-digits N] [--also-prefix]
happy-cracking zipcrack dict --file ZIP --wordlist FILE
happy-cracking zipcrack brute --file ZIP [--charset CHARS] [--min-len N] [--max-len N] [--force]
happy-cracking zipcrack mask --file ZIP --mask MASK [--charset CHARS]
happy-cracking zipcrack random --file ZIP --length N [--count N] [--charset CHARS]
happy-cracking zipcrack info --file ZIP
```

## hashcrack

Every subcommand takes the target hash as its first argument. Leading and trailing whitespace is removed and case does not matter. A hash longer than 128 characters is refused with `Target hash exceeds maximum length of 128` before any file is opened.

The command prints `Found: ` and the recovered input, or `Not found`. A hash that is not valid hex is never found, except by `lookup`, which compares text and does not decode the hash.

`--algo` takes one of these values.

| Value | Digest | Hex length |
| --- | --- | --- |
| `md5` | MD5 | 32 |
| `md4` | MD4 | 32 |
| `ntlm` | MD4 of the input in UTF-16LE | 32 |
| `sha1` | SHA-1 | 40 |
| `sha256` | SHA-256 | 64 |
| `sha512` | SHA-512 | 128 |

`dict`, `rule`, and `hybrid` pick the algorithm from the length of the hash when `--algo` is omitted, and try every algorithm of that length in the order of the table. A 32-character hash is tried as MD5, then MD4, then NTLM. A length that no algorithm has fails with `Could not auto-detect an algorithm for a <n>-character hash; pass --algo explicitly`. `brute` and `mask` require `--algo`.

A wordlist has one candidate per line. A line ends at a line feed, one carriage return before it is removed, and empty lines are skipped, while spaces stay part of the candidate. A wordlist larger than 268435456 bytes, 256 MiB, fails with `Wordlist exceeds maximum size of 268435456 bytes to prevent Denial of Service`, and a line longer than 65536 bytes fails with `Wordlist entry exceeds maximum length of 65536 bytes to prevent Denial of Service`. A file that cannot be opened fails with `Failed to read Wordlist:` and its path. Bytes that are not UTF-8 are replaced with U+FFFD.

When more than one candidate matches, any of them can be printed, because the candidates are hashed in parallel.

### dict

`hashcrack dict HASH --wordlist FILE` hashes every line of the wordlist.

- `-w`, `--wordlist FILE` names the wordlist. It is required.
- `-a`, `--algo ALGO` names the algorithm.
- `-s`, `--salt SALT` adds a salt to each candidate before hashing. A salt longer than 1024 bytes fails with `Salt exceeds maximum length of 1024`.
- `--salt-position prefix|suffix` puts the salt before or after the candidate. The default is `suffix`.

```sh
# Hash cracking with a wordlist (algorithm auto-detected from length)
happy-cracking hashcrack dict "5d41402abc4b2a76b9719d911017c592" --wordlist words.txt
happy-cracking hashcrack dict "<hash>" --wordlist words.txt --algo ntlm --salt "s4lt" --salt-position prefix
```

### brute

`hashcrack brute HASH --algo ALGO` hashes every string of a character set from a minimum to a maximum length. Shorter strings come first, so a shorter match is found before a longer one.

- `-a`, `--algo ALGO` names the algorithm. It is required.
- `-c`, `--charset CHARS` lists the characters to try. The default is `abcdefghijklmnopqrstuvwxyz0123456789`. The set takes the tokens of `wordgen`: `?d`, `?l`, `?u`, `?w`, and `?a` add a class, `??` adds `?`, and a backslash adds the next character as it is. Repeated characters count once.
- `-p`, `--preset NAME` replaces `--charset` with a fixed set: `lower` for `a` to `z`, `upper` for `A` to `Z`, `digits` for `0` to `9`, `alnum` for all three, and `all` for those and the space and the ASCII punctuation.
- `--min-len N` is the shortest length. The default is 1, and 0 fails with `--min-len must be at least 1`.
- `--max-len N` is the longest length. The default is 4, and it may be at most 32. A smaller value than `--min-len` fails with `--max-len (N) must be >= --min-len (M)`, and a larger value than 32 with `Maximum candidate length N exceeds the limit of 32`.
- `-s`, `--salt SALT` and `--salt-position prefix|suffix` work as in `dict`.

The command counts the candidates of all lengths first and refuses more than 1,000,000,000 with `Search space exceeds the limit of 1000000000 candidates; narrow the charset or length range`. A character set with a line break fails with `--charset must not contain a line break`, an unknown token with `Unknown charset token '?x'`, more than 256 different characters with `--charset contains more than 256 unique characters`, and an empty set with `--charset must not be empty`.

```sh
# Incremental brute-force over a charset (bounded search space)
happy-cracking hashcrack brute "<hash>" --algo md5 --preset alnum --min-len 1 --max-len 4
```

### lookup

`hashcrack lookup HASH --table FILE` looks the hash up in a table of hashes and their inputs and does no hashing.

- `-t`, `--table FILE` names the table. It is required.

A line of the table holds a hash and its input, separated by the first `:`, or by the first whitespace when the line has no `:`. Both parts are trimmed, empty lines are skipped, and hashes compare without regard to ASCII case. The first matching line wins. A table larger than 256 MiB fails with `Table exceeds maximum size of 268435456 bytes to prevent Denial of Service`, a line longer than 65536 bytes with `Table entry exceeds maximum length of 65536 bytes to prevent Denial of Service`, and a file that cannot be opened with `Failed to open table:` and its path.

```sh
# Reverse lookup against a precomputed "hash:plaintext" table
happy-cracking hashcrack lookup "5d41402abc4b2a76b9719d911017c592" --table rainbow.txt
```

### rule

`hashcrack rule HASH --wordlist FILE` applies every rule to every word of the wordlist and hashes the results.

- `-w`, `--wordlist FILE` names the wordlist. It is required.
- `-r`, `--rules FILE` names a rules file with one rule per line, read like a wordlist. Without it, the built-in rules `:`, `l`, `u`, `c`, `r`, `d`, `$1`, `$2`, `$!`, `$1$2$3`, `^!`, `c$1`, `c$!`, `u$1`, `l$1`, and `l$2$0$2$4` are used.
- `-a`, `--algo ALGO` names the algorithm.

A rule is a sequence of these steps, applied from left to right. Other characters do nothing.

| Step | Effect |
| --- | --- |
| `:` | keeps the word |
| `l` | lowercases the ASCII letters |
| `u` | uppercases the ASCII letters |
| `c` | lowercases the ASCII letters and uppercases the first character |
| `t` | swaps the case of every ASCII letter |
| `r` | reverses the word |
| `d` | doubles the word, unless the result would pass 256 bytes |
| `$X` | appends `X`, unless the word has reached 256 bytes |
| `^X` | prepends `X`, unless the word has reached 256 bytes |

The rules are read and checked before the wordlist. A rules file larger than 16777216 bytes, 16 MiB, fails with `Rules file exceeds maximum size of 16777216 bytes to prevent Denial of Service`, more than 250000 rules with `Rules file exceeds maximum of 250000 rules to prevent Denial of Service`, and a rule longer than 1024 bytes with `Rule exceeds maximum length of 1024 bytes to prevent Denial of Service`.

```sh
# Wordlist with hashcat-style rules (built-in rules when --rules is omitted)
happy-cracking hashcrack rule "<hash>" --wordlist words.txt --rules rules.txt
```

### mask

`hashcrack mask HASH --mask MASK --algo ALGO` hashes every string that a mask describes.

- `-m`, `--mask MASK` is the mask. It is required.
- `-a`, `--algo ALGO` names the algorithm. It is required.

| Token | Characters |
| --- | --- |
| `?l` | `a` to `z` |
| `?u` | `A` to `Z` |
| `?d` | `0` to `9` |
| `?s` | the space and the ASCII punctuation |
| `?a` | every printable ASCII character, the space included |
| `?h` | `0` to `9` and `a` to `f` |
| `??` | `?` |
| any other character | itself |

A mask may describe strings of at most 32 characters and at most 1,000,000,000 strings. A longer mask fails with `Maximum candidate length 33 exceeds the limit of 32`, a larger one with `Mask search space exceeds the limit of 1000000000 candidates`, a `?` at the end with `Mask ends with dangling '?'`, an unknown token with `Unknown mask class '?x'`, and an empty mask with `Mask is empty`. These tokens differ from the masks of `wordgen` and `zipcrack`, which [Utilities](utilities.md) lists.

```sh
# Mask attack (?l ?u ?d ?s ?a and literals)
happy-cracking hashcrack mask "<hash>" --mask 'flag{?d?d?d}' --algo md5
```

### hybrid

`hashcrack hybrid HASH --wordlist FILE` adds numbers to every word of the wordlist. For each word and each width from `--min-digits` to `--max-digits`, it tries the word followed by every number of that width, padded with leading zeros, so width 2 tries `word00` to `word99`. Width 0 tries the word alone.

- `-w`, `--wordlist FILE` names the wordlist. It is required.
- `-a`, `--algo ALGO` names the algorithm.
- `--min-digits N` is the smallest width. The default is 0.
- `--max-digits N` is the largest width. The default is 2, and it may be at most 6.
- `--also-prefix` also puts each number before the word.

A width above 6 fails with `--max-digits must be <= 6 (got N)`, a smallest width above the largest with `--min-digits must be <= --max-digits`, and more than 1,000,000,000 candidates, counted as the words times the numbers, twice with `--also-prefix`, with `Hybrid search space exceeds the limit of 1000000000 candidates`.

```sh
# Wordlist candidates with numeric suffixes
happy-cracking hashcrack hybrid "<hash>" --wordlist words.txt --max-digits 4
```

## zipcrack

Every subcommand takes the archive as `-f`, `--file ZIP`, which is required. The archive is read into memory, and one larger than 67108864 bytes, 64 MiB, fails with `Input exceeds maximum size of 67108864 bytes to prevent Denial of Service`. A file that cannot be opened fails with `Failed to open file:` and its path.

The attacks print `Found password: ` and the password, or `Not found`. A password counts only when every encrypted entry of the archive decrypts with it and decompresses without an error, so an archive without an encrypted entry gives `Not found`. A password is not accepted when the encrypted entries decompress to more than 16 MiB together or when the archive has more than 10000 entries. When more than one candidate matches, any of them can be printed.

The character sets and masks of `brute`, `mask`, and `random` follow the rules of `wordgen`, which [Utilities](utilities.md) describes, and a set with a line break, an unknown token, more than 256 different characters, or no character fails with the same messages as there.

```sh
# Crack a password-protected zip (ZipCrypto or WinZip AES).
# brute, mask, and random use wordgen's charset, enumeration, ?c mask, and sampling.
happy-cracking zipcrack dict --file secret.zip --wordlist words.txt
happy-cracking zipcrack brute --file secret.zip --charset "0123456789" --min-len 1 --max-len 6
happy-cracking zipcrack mask --file secret.zip --mask 'AB?c?cZ' --charset 01
happy-cracking zipcrack random --file secret.zip --length 4 --count 1000 --charset 0123456789
happy-cracking zipcrack info --file secret.zip
```

### dict

`zipcrack dict --file ZIP --wordlist FILE` tries every line of a wordlist.

- `-w`, `--wordlist FILE` names the wordlist. It is required.

Each line is trimmed of leading and trailing whitespace, so a password that starts or ends with a space cannot be found this way, and blank lines are skipped. A wordlist larger than 256 MiB fails with `Input exceeds maximum size of 268435456 bytes to prevent Denial of Service`, and a line longer than 65536 bytes with `Wordlist entry exceeds maximum length of 65536 bytes to prevent Denial of Service`.

### brute

`zipcrack brute --file ZIP` tries every string of a character set from a minimum to a maximum length, shorter strings first.

- `-c`, `--charset CHARS` lists the characters. The default is `abcdefghijklmnopqrstuvwxyz0123456789`.
- `--min-len N` is the shortest length. The default is 1, and 0 fails with `min-len must be at least 1`.
- `--max-len N` is the longest length. The default is 4, and it may be at most 32. A smaller value than `--min-len` fails with `max-len (N) must be >= min-len (M)`, and a value above 32 with `Maximum password length N exceeds the limit of 32`.
- `--force` runs even when there are more than 1,000,000,000 candidates.

Without `--force`, more than 1,000,000,000 candidates fail with `Brute-force keyspace (N) exceeds the limit of 1000000000; pass --force to run anyway`. A count too large to compute fails with `Candidate count overflowed`, even with `--force`.

### mask

`zipcrack mask --file ZIP --mask MASK` tries every string that a mask describes.

- `--mask MASK` is the mask. It is required and has no short form.
- `-c`, `--charset CHARS` lists the characters of the `?c` positions. The default is empty, and a mask with `?c` fails with `Mask uses '?c' but --charset is empty` without it.

The mask takes the tokens of `wordgen mask`. It may describe passwords of at most 32 characters, and a longer one fails with `Maximum password length N exceeds the limit of 32`. More than 1,000,000,000 candidates fail with `Mask keyspace (N) exceeds the limit of 1000000000`, and `mask` has no `--force`.

### random

`zipcrack random --file ZIP --length N` tries random strings of one length.

- `--length N` is the length of each string, from 1 to 32. It is required. 0 fails with `length must be at least 1`, and a value above 32 with `Maximum password length N exceeds the limit of 32`.
- `-n`, `--count N` is the number of strings to try. The default is 1. 0 fails with `count must be at least 1`, and a value above 1,000,000,000 with `Random attempt count (N) exceeds the limit of 1000000000`.
- `-c`, `--charset CHARS` lists the characters to draw from. The default is `abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789`.

Each string is drawn on its own, so a string can be tried twice.

### info

`zipcrack info --file ZIP` prints one line for each entry of the archive, with its name, `size=` and its size, `encrypted=true` or `encrypted=false`, and `method=` and the name of its compression method, separated by two spaces. It needs no password. Control characters in a name are printed as `\n`, `\t`, `\r`, or `U+` and four hex digits. An archive that cannot be read fails with `Failed to open zip archive`, and one with more than 10000 entries with `Zip exceeds maximum of 10000 entries to prevent Denial of Service`.
