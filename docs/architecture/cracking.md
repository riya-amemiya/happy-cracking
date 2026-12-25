# Cracking

`hc-crack`, in `crates/tools/crack`, holds three modules. `hashcrack`
searches for the input of a hash, `zipcrack` searches for the password of a
ZIP archive, and `wordgen` writes candidate strings. `hashcrack` and
`zipcrack` are commands of `HashCryptoCommands` in `main.rs`, and `wordgen`
is a command of `UtilitiesCommands`. `wordgen` is also the candidate source of
`zipcrack`, which takes its character sets, enumeration order, masks, and
random sampling from it, and `hashcrack brute` reads its character set
through `wordgen::normalize_charset`. Every search runs on `hc-par`. The crate
depends on `hc-digest` for the digests, of which `hashcrack` computes MD4
and MD5, and SHA-1, SHA-256, and SHA-512 on a CPU without a fast path for
them, eight candidates at a time with `Digest::digest_lanes`, `hc-zip` for
the archives, `hc-noise` for the random indices,
`hc-par` for the parallel searches, and `hc-encoding` for hex. The options and messages of the commands are in the user
guides [Cracking](../readme/cracking.md) and
[Utilities](../readme/utilities.md).

```mermaid
flowchart LR
    hashcrack["hashcrack"] --> normalize["wordgen::normalize_charset"]
    zipcrack["zipcrack"] --> normalize
    zipcrack --> enum["wordgen::candidate_from_index"]
    zipcrack --> plan["wordgen::mask_plan"]
    zipcrack --> random["wordgen::append_random"]
    wordgen["wordgen::run"] --> normalize
    wordgen --> plan
    hashcrack --> par["hc_par::find_map_any"]
    zipcrack --> par
    zipcrack --> zip["hc_zip::Archive"]
```

## Limits

Every input that a user controls has a bound. A message ends in
`to prevent Denial of Service` when it refuses a file or an entry for its
size.

| Constant | Value | Bounds |
| --- | --- | --- |
| `hashcrack::MAX_TARGET_HASH_HEX_LEN` | 128 | the target hash after trimming, in every `hashcrack` mode |
| `hashcrack::MAX_SALT_LEN` | 1,024 | the salt of `dict` and `brute`, in bytes |
| `hashcrack::MAX_WORDLIST_BYTES` | 256 MiB | a wordlist or a table file of `hashcrack` |
| `zipcrack::MAX_WORDLIST_BYTES` | 256 MiB | a wordlist of `zipcrack dict` |
| `hashcrack::MAX_WORD_LEN`, `zipcrack::MAX_WORD_LEN` | 64 KiB | one wordlist entry or one table line |
| `hashcrack::MAX_RULE_FILE_BYTES` | 16 MiB | a rules file |
| `hashcrack::MAX_RULES` | 250,000 | the rules of `rule` |
| `hashcrack::MAX_RULE_LEN` | 1,024 | one rule, in bytes |
| `hashcrack::MAX_RULE_CANDIDATE_LEN` | 256 | a candidate that `d`, `$`, or `^` grows |
| `MAX_BRUTE_SPACE` in `hashcrack.rs` and `zipcrack.rs` | 1,000,000,000 | the candidates of `brute`, `mask`, and `hybrid`, and of `zipcrack brute`, `mask`, and `random` |
| `hashcrack::MAX_BRUTE_LEN`, `zipcrack::MAX_BRUTE_LEN` | 32 | the length of a brute force or mask candidate |
| `max_digits` in `hybrid_attack` | 6 | the digits of a `hybrid` affix |
| `wordgen::MAX_CANDIDATES` | 1,000,000,000 | the lines of `wordgen` without `--force` |
| `wordgen::MAX_CHARSET_LEN` | 256 | the unique characters of a character set |
| `wordgen::MAX_OUTPUT_LEN` | 4,096 | the length of a `wordgen` line and the positions of a mask |
| `zipcrack::MAX_ZIP_BYTES` | 64 MiB | the archive |
| `MAX_VERIFY_UNCOMPRESSED` in `zipcrack.rs` | 16 MiB | the decompressed bytes of one password check |
| `zipcrack::MAX_ZIP_ENTRIES` | 10,000 | the entries of an archive |

Files are read through `take` with one byte more than the limit and refused
when that byte arrives, so a device without an end, such as `/dev/zero`,
fails instead of filling memory.
`read_wordlist_buf_with_limit_bounds_device_without_eof`,
`lookup_in_table_file_with_limit_bounds_device_without_eof`, and
`read_zipcrack_bytes_with_limit_bounds_device_without_eof` pin it.

## hashcrack

`hashcrack::run` takes the target hash out of any action and refuses one
longer than `MAX_TARGET_HASH_HEX_LEN` characters after trimming, before a
file is opened. A mode then trims and lowercases the hash, and
`decode_target_digest` decodes it from hex once. The candidates go through a
`Batch`, which compares their digests with the decoded bytes, so no candidate
is formatted as hex. A target that is not hex decodes to nothing,
and the search reports `Not found`. `brute_force`, `mask_attack`, and
`hybrid_attack` decode the target only after they have checked their
parameters, so a malformed target cannot hide a bad character set, mask, or
digit range behind `Not found`.
`test_brute_force_invalid_hex_still_validates_charset`,
`mask_attack_invalid_hex_still_validates_mask`, and
`hybrid_attack_invalid_hex_still_validates_digit_range` pin the order.

```mermaid
flowchart TD
    run["hashcrack::run"] --> len{"target hash 128 characters or fewer"}
    len -- no --> refuse["error"]
    len -- yes --> mode{"mode"}
    mode -- dict --> words["read wordlist, check entry lengths"]
    mode -- rule --> rules["read rules, check count and lengths"]
    rules --> words
    mode -- hybrid --> words
    mode -- brute --> space["check charset, lengths, search space"]
    mode -- mask --> space
    mode -- lookup --> table["stream the table"]
    words --> algos["algorithms from --algo or the hash length"]
    algos --> search["parallel search, one algorithm after another"]
    space --> decode["decode target"]
    decode --> search
    search --> found{"match"}
    found -- yes --> printfound["Found: candidate"]
    found -- no --> printnone["Not found"]
    table --> found
```

### Algorithms

| `--algo` | Digest | Hex length |
| --- | --- | --- |
| `md5` | MD5 of the bytes | 32 |
| `md4` | MD4 of the bytes | 32 |
| `ntlm` | MD4 of the UTF-16 code units in little-endian order | 32 |
| `sha1` | SHA-1 of the bytes | 40 |
| `sha256` | SHA-256 of the bytes | 64 |
| `sha512` | SHA-512 of the bytes | 128 |

`dict`, `rule`, and `hybrid` take `--algo` as an option. Without it,
`algos_for_hex_len` keeps the algorithms of the list `md5`, `md4`, `ntlm`,
`sha1`, `sha256`, `sha512` whose hex length equals the length of the target,
and the mode tries them in that order and stops at the first match, so a
32-character hash is tried as MD5, then MD4, then NTLM. A length that no
algorithm has fails with `Could not auto-detect an algorithm for a
<n>-character hash; pass --algo explicitly`. `brute` and `mask` require
`--algo`.

`dict` and `brute` take a salt. `Batch::push` puts it before the candidate
with `--salt-position prefix` or after it with `suffix`, the default, and the
digest covers the joined bytes. `require_salt_len` refuses a salt longer
than `MAX_SALT_LEN` bytes.

### Batches

`Batch` holds `LANES`, 8, input buffers. `Batch::push` writes the next
candidate with its salt into the next buffer. `Batch::new` reads
`Digest::batched` of the algorithm, which is `true` for `md5`, `md4`, and
`ntlm`, and for `sha1`, `sha256`, and `sha512` on a CPU where the SHA
compression has no fast path, as [digests.md](digests.md) describes. When
it is `false`, `push` hashes that buffer at once with `Digest::digest` and
compares the digest with the target. When it is `true`, so that
`digest_lanes` computes eight messages together, it records where the
candidate starts and ends and hashes the eight buffers with one call of
`Digest::digest_lanes` once all are filled. `Batch::flush` hashes a batch
that holds fewer and fills the empty lanes with the input of the first lane.
`matching` returns the first lane whose digest equals the target, so a
filled lane is never reported, and the batch returns that candidate without
its salt. For `ntlm`, `flush` turns each input into UTF-16 code units in
little-endian order before MD4. Each mode splits its work into chunks, gives
every chunk its own `Batch`, and flushes the batch at the end of the chunk.
`dict`, `rule`, `brute`, and `mask` hand a finished candidate to
`Batch::check`, which hashes an unsalted `sha1`, `sha256`, or `sha512`
candidate where it lies, without copying it into a buffer, when `batched`
is `false`, and passes every other candidate to `Batch::push`. The unit
tests of `hashcrack.rs` run a `Batch` with `batched` set for the three SHA
algorithms, with and without a salt, so the path is tested on a CPU that
does not take it.

### Wordlists

`read_capped_text_file` reads a wordlist up to `MAX_WORDLIST_BYTES` and
replaces bytes that are not UTF-8 with U+FFFD. `check_wordlist_entry_lens`
then refuses any entry longer than `MAX_WORD_LEN` before a candidate is
built, and `wordlist_lines` splits the text at `\n`, removes one `\r` at the
end of a line, and drops empty lines. Spaces stay part of a candidate.
`test_dict_cli_wordlist_skips_blank_and_strips_crlf` runs the binary with
`nope\r\n\nhello\r\n` and finds `hello`.

### Modes

`dict` hands the lines to `find_in_candidates`, which splits them into
chunks of `WORD_CHUNK`, 1,024 lines.

`brute` takes its character set from `--preset` when given and from
`--charset` otherwise, and `wordgen::normalize_charset` expands its tokens,
drops repeated characters, and refuses line breaks, as the `wordgen` section
below describes. `brute_force` checks that `--min-len` is at least 1, that
`--max-len` is not below it, and that `--max-len` is at most
`MAX_BRUTE_LEN`, 32, and sums `base^len` over the lengths with checked
arithmetic, refusing a sum above `MAX_BRUTE_SPACE`. The search then runs one
length after another, so a shorter match is reported before a longer one.
Within a length, `search_positions` splits the index range `0..base^len`
into chunks of `INDEX_CHUNK`, 4,096 indexes. `search_range` writes the first
index of its chunk in base `base`, most significant digit first, and then
counts like an odometer whose last position turns fastest. `Symbols` holds
the UTF-8 bytes of each character, and the candidate is one byte buffer in
which a step rewrites only the positions that changed, so a character set
of any characters builds its candidates without an allocation for each.

`mask` reads the mask with `expand_mask` into a list of positions, each a
list of characters.

| Token | Characters |
| --- | --- |
| `?l` | `a` to `z` |
| `?u` | `A` to `Z` |
| `?d` | `0` to `9` |
| `?s` | space and the ASCII punctuation |
| `?a` | every byte from 0x20 to 0x7E |
| `?h` | `0` to `9` and `a` to `f` |
| `??` | `?` |
| any other character | itself |

A `?` at the end fails with `Mask ends with dangling '?'`, an unknown class
with `Unknown mask class '?x'`, and an empty mask with `Mask is empty`.
`expand_mask` stops with an error when a 33rd position starts, so a long mask
is refused while it is read. `mask_attack` multiplies the sizes of the
positions with checked arithmetic and refuses a product above
`MAX_BRUTE_SPACE`. It then builds one `Symbols` for each position and hands
them to `search_positions`, so a mask runs on the chunks and the odometer of
`brute`, and a literal is a position of one character.

`rule` reads the rules file, or takes `BUILTIN_RULES` when `--rules` is
absent, and checks the rule count against `MAX_RULES` and each rule against
`MAX_RULE_LEN` before it opens the wordlist.
`run_rule_rejects_too_many_rules_before_wordlist` passes a wordlist path
that does not exist and expects the rule count error within 2 seconds.
`rule_attack` splits the words into chunks of `RULE_WORD_CHUNK`, 16 words,
and applies every rule to each word in turn. `apply_rule_into` writes each
candidate into one `String` that the chunk reuses, and `apply_rule` returns
it as a new `String`. Both read a rule one character at a time.

| Rule | Effect |
| --- | --- |
| `:` | nothing |
| `l` | ASCII lowercase |
| `u` | ASCII uppercase |
| `c` | ASCII lowercase, then the first byte uppercase |
| `t` | swap the case of every ASCII letter |
| `r` | reverse |
| `d` | append a copy of the word |
| `$X` | append `X` |
| `^X` | prepend `X` |
| any other character | nothing |

`d` does nothing when the result would pass `MAX_RULE_CANDIDATE_LEN`, 256
bytes, and `$` and `^` do nothing once the word has reached it, so a rule of
1,024 bytes cannot grow a candidate without end. The built-in rules are `:`,
`l`, `u`, `c`, `r`, `d`, `$1`, `$2`, `$!`, `$1$2$3`, `^!`, `c$1`, `c$!`,
`u$1`, `l$1`, and `l$2$0$2$4`.

`hybrid` appends numbers to each word. `hybrid_attack` refuses
`--max-digits` above 6 and `--min-digits` above `--max-digits`, and refuses a
search space above `MAX_BRUTE_SPACE`, counted as the word count times the
sum of `10^d` over the digit widths, doubled with `--also-prefix`. It splits
the words into chunks of `HYBRID_WORD_CHUNK`, 4 words, and for each word,
width, and number, it tries the word followed by the number padded
with zeros to the width, and with `--also-prefix` also the padded number
followed by the word. A width of 0 tries the bare word once.

`lookup` reads a table of `hash` and `plaintext` pairs and does no hashing.
`lookup_in_table_file_with_limit` reads one line at a time through `take`
with `MAX_WORD_LEN` plus 2 bytes, so a line without a newline cannot fill
memory, refuses a line longer than `MAX_WORD_LEN` after its `\n` and `\r`,
and refuses the file once the bytes read pass `MAX_WORDLIST_BYTES`. A line
splits at its first `:`, or at its first whitespace when it has no `:`, both
parts are trimmed, and a line with an empty hash is skipped. The first line
whose hash equals the trimmed target, ignoring ASCII case, gives the answer,
so the target need not be hex.

### Parallel search

`dict`, `rule`, `hybrid`, `brute`, and `mask` search with `find_map_chunks`
and `find_map_any` of `hc-par` over the chunks of a slice or of an index
range. As [parallel.md](parallel.md) describes, the search returns some match
and not necessarily the first, and the other threads stop at their next index
after a match. So when two candidates of one length, or two words, match in
different chunks, either can be printed, while a chunk keeps the order of its
candidates, and lengths and algorithms, which run one after another, keep
their order. Each search runs on as many helper threads as `hc_par::threads`,
which it starts and joins while the calling thread waits.

## wordgen

`wordgen` writes candidates, one per line, to any `Write`. `wordgen::run`
wraps the locked standard output in a `BufWriter` of 64 KiB and treats a
broken pipe as success.

`normalize_charset` reads a character set through `expand_charset_tokens`.
`?d`, `?l`, `?u`, `?w`, and `?a` expand to classes, `??` is `?`, and a
backslash makes the next character literal, so `\?d` is `?` and `d`, which
`charset_expands_class_and_backslash_escape` checks. A carriage return or a
line feed is refused, escaped or not, and so is one among the literals of a
mask. Repeated characters are dropped in first-seen order, more than
`MAX_CHARSET_LEN` unique characters are refused, and so is an empty set.

| Generator | Lines | Count |
| --- | --- | --- |
| `write_enumerated` | every string of the character set from `--min-len` to `--max-len`, shorter lengths first | the sum of `base^len` |
| `write_masked` | every string that the mask describes | the product of the sizes of the variable positions |
| `write_random` | `--count` strings of `--length` characters, whose indices `Below::fill` of `hc_noise::random` draws from one `Rng` | `--count` |

Lengths go from 1 to `MAX_OUTPUT_LEN`, 4,096. The count is computed with
checked arithmetic first, and a count above `MAX_CANDIDATES` is refused
unless `--force` is given. An overflow of `u128` is refused even with
`--force`, which `forced_generation_still_rejects_candidate_count_overflow`
checks with 256 characters and length 16.

Within a length, `write_enumerated` counts like an odometer whose last
position turns fastest, so `ab` with lengths 1 and 2 gives `a`, `b`, `aa`,
`ab`, `ba`, `bb`. `mask_plan` reads a mask into `MaskPosition::Literal` and
`MaskPosition::Variable` positions. `?c` takes the characters of `--charset`,
normalized like any character set, and fails when `--charset` is empty, and
the odometer of `write_masked` turns only the variable positions. An ASCII
character set or mask writes bytes into a batch of `OUTPUT_BATCH`, 64 KiB,
that is written when full, and other sets build each line as a `String`.

`candidate_from_index` and `MaskPlan::candidate` compute the candidate at an
index without walking the odometer, which lets `zipcrack` split a key space
over the threads of `hc-par`. The unit tests
`candidate_from_index_matches_enumerated_order` and
`mask_candidate_matches_masked_order` in `wordgen.rs` check that both
produce the lines of the writers in the same order.

`wordgen` masks and `hashcrack` masks are two parsers with different tokens.

| Token | `wordgen` and `zipcrack` | `hashcrack mask` |
| --- | --- | --- |
| `?d`, `?l`, `?u`, `?a` | the class | the class |
| `?w` | `A` to `Z`, `a` to `z`, `0` to `9`, and `_` | refused |
| `?s`, `?h` | refused | the class |
| `?c` | the characters of `--charset` | refused |
| `??` | `?` | `?` |
| `\` | makes the next character literal | a literal backslash |

## zipcrack

`zipcrack` reads the archive into memory with `read_zipcrack_bytes_with_limit`
up to `MAX_ZIP_BYTES`, 64 MiB, and reads it with `hc-zip`, whose reader and
decryption [zip.md](zip.md) describes. `dict`, `brute`, `mask`, and
`random` parse the archive once with `open`, which keeps it only when it
holds 10,000 entries or fewer and the data of every entry can be read, and
check the candidates against that `Archive` in groups of `LANES`, 8, with
`verify_group`. It passes the group to `Entry::check_lanes` of the first
encrypted entry, which for WinZip AES derives the eight password verifiers
together on a CPU without SHA instructions, as [zip.md](zip.md) describes,
and calls `verify` in order for each candidate that passes. `dict` cuts the
wordlist into groups with `find_map_chunks`, `brute` and `mask` build the
candidates of a group from eight consecutive indices, and `random` draws
eight candidates for each group and fewer for the last, so the number of
attempts stays `--count`.
`verify_password_with_limit` parses the bytes itself on each call. The
tests build their archives with `AesMode::Aes256` of the `zip` crate, a
dev-dependency.

```mermaid
flowchart TD
    group["group of up to 8 candidates"] --> screen{"Entry::check_lanes of the first encrypted entry"}
    screen -- "no encrypted entry, or the candidate fails" --> reject
    screen -- "the candidate passes" --> candidate
    candidate["candidate password"] --> enc{"an encrypted entry"}
    enc -- no --> reject["false"]
    enc -- yes --> check{"Entry::check passes on every encrypted entry"}
    check -- no --> reject
    check -- yes --> entry["next encrypted entry"]
    entry --> decrypt["Entry::decrypt with the budget left of 16 MiB"]
    decrypt -- None --> reject
    decrypt --> budget["subtract the output from the budget"]
    budget --> entry
    entry -- no entry left --> accept["true"]
```

A candidate first has to pass `Entry::check` on every encrypted entry, which
reads only the ZipCrypto header or derives the WinZip password verifier,
and refuses all but one in 256 or one in 65,536 wrong passwords without
touching the rest of the data. Only then is each encrypted entry decrypted
and decompressed, and a password counts only when every one of them passes
its authentication code, its Deflate stream, and its CRC-32. An archive
without an encrypted entry never yields a password. The output limit of
each entry is what is left of `MAX_VERIFY_UNCOMPRESSED`, 16 MiB, after the
entries before it, which bounds a ZIP bomb. `verify_rejects_when_decompressed_member_exceeds_byte_cap`,
`verify_rejects_when_total_uncompressed_exceeds_cap`, and
`verify_rejects_when_entry_count_exceeds_cap` pin the three bounds.

| Subcommand | Candidates | Bounds |
| --- | --- | --- |
| `dict` | the lines of the wordlist, each trimmed of whitespace, blank lines skipped | `MAX_WORDLIST_BYTES` and `MAX_WORD_LEN` |
| `brute` | `wordgen::candidate_from_index` for each index of each length, shorter lengths first | length 1 to 32, key space up to `MAX_BRUTE_SPACE` unless `--force` |
| `mask` | `MaskPlan::candidate` for each index | 32 characters and `MAX_BRUTE_SPACE`, with no `--force` |
| `random` | `--count` samples of `wordgen::append_random` | length 1 to 32, count 1 to `MAX_BRUTE_SPACE` |
| `info` | none, it lists the entries | `MAX_ZIP_ENTRIES` |

`dict` trims each line with `str::trim`, unlike `hashcrack`, which removes
only a trailing `\r`. `dict` searches the indices of the words, and `brute`,
`mask`, and `random` search an index range, with `find_map_any` of `hc-par`,
so the notes on the parallel search above hold here as well. `random` seeds
one `Rng` of `hc_noise::random` and gives each thread of
`find_map_any_init` a generator that `fork` takes from it under a `Mutex`,
and it can try a password twice.

`info` calls `list_entries`, which reads each entry of `Archive::entries`
without a password and reports its name, its size, whether it is encrypted,
and its compression method in the `Debug` form of `hc_zip::Method`, which
is `Stored`, `Deflated`, `Aes`, or `Unsupported` with the method number. The name
is printed through `display_entry_name`, which escapes control characters,
and `list_entries` itself keeps them, which
`list_entries_keeps_raw_control_characters_in_names` checks.
