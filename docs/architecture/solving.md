# Solving

`hc-solve`, in `crates/tools/solve`, holds three modules that turn an unknown
text into readable candidates. `autodecode` tries the decoders of
`hc-encoding` on a text and can follow the decoded text further, `chain`
applies a list of operations that the user names, and `solve` runs the
decoders and the classic cipher attacks together and ranks every result.
`UtilitiesCommands` in `main.rs` calls `autodecode` as the command `auto` and
`chain` as `chain`, and `AttackReconCommands` calls `solve`. The crate depends
on `hc-encoding` for the decoders, on `hc-cipher` for `baconian`, `rot`,
`atbash`, `railfence`, `affine`, `vigenere`, and `substitution`, on
`hc-analysis` for `cipherid`, `frequency`, and `strtools`, and on `hc-par`
for the parallel classic-cipher trials of `solve`. The options and
messages of the commands are in the user guides
[Utilities](../readme/utilities.md) and
[Attack and recon](../readme/attack-and-recon.md).

```mermaid
flowchart LR
    auto["auto"] --> detect["autodecode::detect_and_decode"]
    auto --> recursive["decode_recursive_with_limit"]
    auto --> tree["autodecode::decode_tree"]
    recursive --> detect
    tree --> detect
    detect --> encoding["hc-encoding decoders, hc-cipher baconian"]
    chainrun["chain"] --> ops["hc-encoding, hc-cipher rot, strtools::reverse"]
    solverun["solve"] --> cipherid["hc-analysis cipherid"]
    solverun --> detect
    solverun --> tree
    solverun --> classic["hc-cipher classic ciphers"]
    classic --> par["hc-par map of rot, Caesar, rail fence, affine"]
    solverun --> chi["frequency::chi_squared"]
```

## One decoding pass

`autodecode::detect_and_decode` trims its input and runs 21 detectors in a
fixed order. A detector first checks the shape of the text with a
`looks_like_*` function, then calls the decoder, and keeps the result only
when the decoder succeeds and the result passes a check. `is_printable`
accepts any text without control characters other than `\n`, `\t`, and `\r`.
`is_printable_ascii` also requires a non-empty text of ASCII graphic
characters, spaces, `\n`, `\t`, and `\r`. The shape checks keep the decoders
off text they cannot fit, and the result checks drop decodings that produce
garbage, so `test_plain_text_not_detected` finds nothing for `Hello`,
`Khoor`, `flag{hello}`, `hello world`, and `password123`.

| Name | Shape | Decoder | Result check |
| --- | --- | --- | --- |
| `Base64` | 2 or more letters, digits, `+`, `/`, and `=`, a length that is a multiple of 4 or ends in `=` | `base64::decode` | `is_printable` |
| `Base32` | 2 or more letters, `2` to `7`, and `=`, a length that is a multiple of 8 | `base32::decode` | `is_printable` |
| `Base58` | 2 or more ASCII letters and digits without `0`, `O`, `I`, and `l` | `base58::decode` | `is_printable` |
| `Base62` | 2 or more ASCII letters and digits | `base62::decode` | `is_printable_ascii` |
| `Base45` | 2 or more digits, uppercase letters, and ` $%*+-./:`, a length that is not 1 more than a multiple of 3 | `base45::decode`, then UTF-8 | `is_printable_ascii` |
| `Base85` | 4 or more bytes from `!` to `u`, or `z` | `base85::decode` | `is_printable_ascii` |
| `Base91` | 4 or more ASCII graphic bytes other than `-`, `'`, and `\` | `base91::decode` | `is_printable_ascii` |
| `Hex` | 2 or more hex digits, even length | `hex::decode` | `is_printable` |
| `URL` | holds `%` | `url::decode` | differs from the input |
| `Binary` | 8 or more `0` and `1`, whitespace allowed | `binary::decode` | `is_printable` |
| `Morse` | 2 or more of `.`, `-`, space, and `/` | `morse::decode` | none |
| `Tap code` | a space, and only `.`, space, and `/` | `tapcode::decode` | `is_printable_ascii` |
| `Baudot` | tokens of five `0` and `1` | `baudot::decode` | `is_printable_ascii` |
| `Baconian` | 5 or more `A`, `B`, `a`, and `b`, a multiple of 5, whitespace allowed | `baconian::decode` of `hc-cipher` | `is_printable_ascii` |
| `A1Z26` | digits with `-`, space, or `,`, and not the shape of semaphore | `a1z26::decode` | `is_printable_ascii` |
| `Phone keypad` | digits with one from `2` to `9`, `-`, and space | `phone::decode` | `is_printable_ascii` |
| `Semaphore` | tokens of a digit, `-`, and a digit | `semaphore::decode` | `is_printable_ascii` |
| `NATO` | 2 or more tokens of letters and `-` | `nato::decode` | `is_printable_ascii` |
| `Braille` | a character from U+2801 to U+28FF, and only U+2800 to U+28FF and space | `braille::decode` | `is_printable_ascii` |
| `UUencode` | starts with `begin ` | `uuencode::decode`, then UTF-8 | `is_printable`, not empty |
| `Quoted-Printable` | `=` and two hex digits | `quotedprintable::decode`, then UTF-8 | `is_printable`, differs from the input |

A text can match several shapes, and the function returns every decoding
that passes, as `(name, text)` pairs in the order of the table. `A1Z26`
skips a text that has the shape of semaphore, so `2-3 1-6 3-2 3-2 3-6` is
not decoded as `A1Z26`, which `test_semaphore_not_detected_as_a1z26` pins.
The
decoded text keeps its control characters, which
`detect_and_decode_keeps_raw_control_characters` checks, and `auto` escapes
them when it prints through `display_autodecode_text`.

## Recursive decoding

`auto decode --recursive` first calls `check_decode_depth`, which refuses a
`--max-depth` above `MAX_DECODE_DEPTH`, 12, with an error. It then calls
`decode_recursive_with_limit` with the node cap `MAX_TREE_NODES`, 256, and
`--max-nodes` has no effect in this mode. The walk is depth first. A node
whose text was seen before is skipped, each node that runs
`detect_and_decode` counts against the cap, and each result prints as
`[Name] text`, indented by two spaces for each level, before the walk enters
the decoded text when it is not empty and differs from its parent. A branch
that reaches the depth limit prints `[Max depth reached]`, and one that finds
the cap used up prints `[Max nodes reached]`. `No encoding detected` prints
only when the input itself has no decoding.
`recursive_node_cap_clamps_to_max_tree_nodes` passes `usize::MAX` as the cap
to the library function and expects at most 256 nodes in under a second.

## Aggressive decoding

`auto decode --aggressive` calls `decode_tree`, a breadth-first search over
decodings. It clamps `--max-depth` to `MAX_DECODE_DEPTH` and `--max-nodes`
to the range from 1 to `MAX_TREE_NODES` without an error, and the
`--aggressive` branch of `run` comes before the `--recursive` one.

```mermaid
stateDiagram-v2
    [*] --> Queued: trimmed input at depth 0
    Queued --> Expanded: popped while fewer than max_nodes expanded
    Queued --> Done: max_nodes reached
    Expanded --> Leaf: no decoding, or depth reached max_depth
    Expanded --> Children: new decoded texts
    Children --> Leaf: each child is recorded with its path
    Children --> Queued: children below max_depth
    Expanded --> Leaf: every decoding seen before
    Leaf --> Done: sort by score, keep the best path of each text
    Done --> [*]
```

The queue holds the path, the text, and the depth. A child is a decoding that
is not empty, differs from its parent, is at most `MAX_OUTPUT_CHARS`,
1,000,000 bytes, and was not seen anywhere in the tree. Every child becomes a
leaf with the path of decoder names joined by `->`, such as `Hex->Base64`,
and enters the queue when its depth is below the limit. A node without a new
child becomes a leaf itself, and the root as a leaf is called `identity`.
The leaves are sorted by score, highest first, and by path among equal
scores, and only the best path of each text is kept.

`score_decode_candidate` gives a text above 1,000,000 bytes, or an empty one,
negative infinity, and otherwise adds the following.

| Part | Points |
| --- | --- |
| the text looks like a flag | 500 |
| characters that are not control characters, or are `\n`, `\t`, `\r`, divided by the byte length | up to 40 |
| the text is ASCII | 5 |
| spaces divided by the byte length, times 30 | up to 10 |

`looks_like_flag` of `autodecode` accepts a text whose lowercase form holds
`flag{`, `ctf{`, or `picoctf{`, or any text from 8 to 200 bytes with a `{`
and a `}`. `run` prints each leaf as `[path] text`, with ` [FLAG?]` after the
path when the text looks like a flag, and `No encoding path found` when the
list is empty. The fuzz target `fuzz/fuzz_targets/autodecode.rs` calls
`detect_and_decode` and `decode_tree` with depth 3 and 16 nodes on UTF-8
inputs of up to 65,536 bytes.

## chain

`chain run --ops` applies a comma-separated list of operations in order.

| Operation | Function |
| --- | --- |
| `base64-encode`, `base64-decode` | `hc_encoding::base64::encode`, `decode` |
| `base32-encode`, `base32-decode` | `hc_encoding::base32::encode`, `decode` |
| `hex-encode`, `hex-decode` | `hc_encoding::hex::encode`, `decode` |
| `url-encode`, `url-decode` | `hc_encoding::url::encode`, `decode` |
| `binary-encode`, `binary-decode` | `hc_encoding::binary::encode`, `decode` |
| `rot13`, `rot47` | `hc_cipher::rot::rot13`, `rot47` |
| `reverse` | `hc_analysis::strtools::reverse` |
| `upper`, `lower` | `str::to_uppercase`, `to_lowercase` |

`chain_with_limit` returns the input unchanged when the list is blank. It
counts the comma-separated parts and refuses more than `MAX_OPERATIONS`, 50,
before it runs any operation. Each part is trimmed and applied, and the
length of the text is checked against `MAX_OUTPUT_SIZE`, 50 MiB, before and
after each operation, so an encoder that grows the text, such as
`binary-encode`, cannot multiply it past the limit over 50 steps, and an
input above the limit is refused before the first step. A failing operation
is reported as `Failed at operation '<op>'` with the reason under it, and an
unknown name as `Unknown operation: <op>`. `chain_test.rs` pins the operation
count, both size checks, and the unknown name. `run` prints the result with
`println!` and does not escape it. The fuzz target
`fuzz/fuzz_targets/chain.rs` builds lists of 1 to 8 of the 15 operations and
runs them on UTF-8 payloads of up to 65,536 bytes.

## solve

`solve::run` checks its limits before any work. The input may hold at most
`MAX_SOLVE_BYTES`, 64 KiB, `--top` at most `MAX_SOLVE_TOP`, 32, and
`--substitution-iters` at most `substitution::MAX_SOLVE_ITERATIONS` of
`hc-cipher`, 1,000,000. `solve_run_rejects_excessive_substitution_iters`
expects the refusal within 100 ms.

```mermaid
flowchart TD
    input["input, trimmed"] --> identity["identity"]
    input --> cid["cipherid::analyze, confidence 0.3 or more"]
    input --> dec["detect_and_decode"]
    input --> agg["decode_tree with 64 nodes, with --aggressive"]
    input --> classic["try_classic_ciphers on the input"]
    dec --> layers["first 12 decode and aggressive texts"]
    agg --> layers
    layers --> classic2["try_classic_ciphers on each layer"]
    identity --> push["push_candidate: score and flag"]
    cid --> push
    dec --> push
    agg --> push
    classic --> push
    classic2 --> push
    push --> sort["flags first, then score, then method"]
    sort --> print["print_results with --top"]
```

`solve::solve` trims the input and returns nothing for a blank one. It then
collects candidates, each with a `method` and a `plaintext`.

| Method | Plaintext |
| --- | --- |
| `identity` | the trimmed input |
| `cipherid:<name>` | the reason and the confidence of a `cipherid` candidate of 0.3 or more |
| `decode:<name>` | a result of `detect_and_decode` |
| `aggressive:<path>` | a leaf of `decode_tree` with `--max-depth` and 64 nodes, with `--aggressive` |
| `rot13`, `rot47`, `atbash` | the text through that cipher |
| `caesar:shift=<n>` | the text rotated back by `n`, for `n` from 0 to 25 |
| `railfence:rails=<n>` | the rail fence decryption for 2 to `--max-rails` rails, clamped to 2 to 20 |
| `affine:a=<a>,b=<b>` | the affine decryption for the 12 values of `a` coprime to 26 and every `b` from 0 to 25 |
| `vigenere:key=<key>` | with 20 or more letters, the decryption with the key that `vigenere::recover_key` finds for each of the 3 best lengths of `vigenere::estimate_key_length` up to 16 |
| `substitution:key=<key>` | with 40 or more letters and `--substitution-iters` above 0, the result of `substitution::solve` |

`try_classic_ciphers` skips a text with fewer than 3 ASCII letters. It runs
on the input and then on the first 12 candidates whose method starts with
`decode:` or `aggressive:`, so a cipher hidden under one encoding is found,
while the count of 12 bounds the work. The rot, Caesar, rail-fence, and
affine trials decrypt and score each candidate on `hc-par` when the text is
at least 512 bytes and the process has more than one thread; shorter texts
stay on one thread so the spawn does not dominate. The jobs keep the same
order as the sequential walk, and Vigenère recovery and substitution solving
stay sequential after that batch. `push_candidate` drops an empty
plaintext and a pair of method and plaintext that it has seen, and computes
the score and the flag mark of the rest.

`score_plaintext` gives an empty text negative infinity and otherwise adds
the following parts. An ASCII text counts printable bytes, spaces, and
letters in one byte walk. Each token of ASCII letters is compared only with
the `COMMON_WORDS` that share its first letter, ignoring case, so the scorer
does not lowercase a copy of the whole text.

| Part | Points |
| --- | --- |
| the text looks like a flag | 1000 |
| printable characters divided by the byte length | up to 50 |
| each word of `COMMON_WORDS` in `solve.rs` found once or more | 8 for each word |
| `200 / (1 + chi)` for a finite `frequency::chi_squared` score `chi` | up to 80 |
| spaces divided by ASCII letters, times 20 | up to 15 |
| the byte length minus the count of printable characters | minus 5 for each |

`looks_like_flag` of `solve` accepts a `{` that follows `flag`, `ctf`,
`picoctf`, or `hk`, ignoring ASCII case, or a text from 8 to 200 bytes with a
`{` and a `}`. `looks_like_flag_detects_flag_brace` pins `HK{x}` and `flag{`
as flags and `{x}` as none. The candidates are sorted with the flags first,
then by score, highest first, then by method.

`print_results` prints `No candidates produced` for an empty list. Otherwise
it prints `=== Flag-like hits ===` and up to `--top` flag candidates when
there is one, then `=== Top candidates ===` and the first `--top` candidates,
each as `[score] method => text` with the score to one decimal and ` FLAG`
after the score of a flag. `display_solve_text` escapes the control
characters of the text, and `solve::solve` returns them unescaped, which
`solve_keeps_raw_control_characters_in_candidates` checks.
