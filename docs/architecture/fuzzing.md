# Fuzzing

The fuzz targets live in `fuzz/`, a Cargo workspace of its own that the root
workspace does not list. Each file in `fuzz/fuzz_targets` is a
`libfuzzer-sys` target that turns the bytes of the fuzzer into the input of
functions of `happy-cracking`. ClusterFuzzLite builds the targets from the
files in `.clusterfuzzlite/` and runs them from three workflows: on pull
requests that touch the code, every 6 hours, and once a day for pruning and
coverage. The Mergify merge queue waits for the pull request run whenever a
pull request touches a path that starts it.
[The fuzzing rules](../claude/fuzzing.md) list the commands that build and
run a target locally.

```mermaid
flowchart LR
    pr["pull request on a listed path"] --> prwf["cflite_pr.yml, job PR"]
    six["schedule 0 0/6 * * *"] --> batch["cflite_batch.yml, job BatchFuzzing"]
    day["schedule 0 0 * * *"] --> cron["cflite_cron.yml"]
    cron --> prune["job Pruning"]
    cron --> cov["job Coverage"]
    prwf --> build["build_fuzzers with Dockerfile and build.sh"]
    batch --> build
    prune --> build
    cov --> build
    build --> out["8 target binaries and seed corpus zips in OUT"]
    out --> run["run_fuzzers in the mode of the job"]
    prwf --> check["check PR (address)"]
    check --> queue["queue_checks of .mergify.yml"]
```

## Targets

Every target starts with `#![no_main]`, wraps its body in `fuzz_target!` of
`libfuzzer-sys`, and reaches the library through the re-exports of
`happy_cracking::crypto` in `crates/app/happy-cracking/src/crypto/mod.rs`.
Each target discards every result with `let _ =`, so it asserts nothing about
the output.

| Target | Input it builds | Functions it drives | Crate of the module |
| --- | --- | --- | --- |
| `jwt_decode` | UTF-8 text | `jwt::decode`, and for a decoded token `jwt::extract_algorithm` and `jwt::find_vulnerabilities` on the header and `jwt::forge_none` on the payload | `hc-hash` |
| `autodecode` | UTF-8 text | `autodecode::detect_and_decode`, then `autodecode::decode_tree(s, 3, 16)` | `hc-solve` |
| `chain` | a count byte, one byte for each operation, and a UTF-8 payload | `chain::chain` with the operations joined by commas | `hc-solve` |
| `encodings_decode` | a selector byte and a UTF-8 payload | one of 12 `decode` functions | `hc-encoding` |
| `hexdump_reverse` | UTF-8 text | `hexdump::reverse` | `hc-analysis` |
| `padding` | a block size byte and a payload of any bytes, 2 bytes or more in all | `padding::pkcs7_pad`, `pkcs7_unpad`, and `zero_pad` with that block size, and `zero_unpad` | `hc-symmetric` |
| `hashid_identify` | UTF-8 text | `hashid::identify` | `hc-hash` |
| `filetype_identify` | any bytes | `filetype::identify` | `hc-analysis` |

```mermaid
flowchart LR
    subgraph chainin["chain"]
        c0["byte 0, count = byte % 8 + 1"] --> c1["count bytes, OPS index = byte % 15"] --> c2["UTF-8 payload"]
    end
    subgraph encin["encodings_decode"]
        e0["byte 0, decoder = byte % 12"] --> e1["UTF-8 payload"]
    end
    subgraph padin["padding"]
        p0["byte 0, block size = byte % 255 + 1"] --> p1["payload of any bytes"]
    end
```

Every target bounds its input, or the payload after its header bytes, at
65,536 bytes, written as the literal `65_536` in each file.
`filetype_identify` cuts longer input to that length, and the other targets
return without a call. The targets that read text also return when the bytes
are not UTF-8, so only `padding` and `filetype_identify` pass arbitrary bytes
to the library.

`chain` takes the number of operations from the first byte, 1 to 8, and
returns when the input is shorter than that header. Each following byte picks
one of the 15 names of `OPS` modulo its length: `base64-encode`,
`base64-decode`, `base32-encode`, `base32-decode`, `hex-encode`,
`hex-decode`, `url-encode`, `url-decode`, `binary-encode`, `binary-decode`,
`rot13`, `rot47`, `reverse`, `upper`, and `lower`. `chain::chain` runs
`chain_with_limit` with `MAX_OUTPUT_SIZE`, 50 MiB, and refuses more than
`MAX_OPERATIONS`, 50, operations, more than a target input can name.

`encodings_decode` takes the selector byte modulo 12 and calls the `decode` of
`hex` for 0, `base64` for 1, `base32` for 2, `base58` for 3, `base62` for 4,
`base85` for 5, `base91` for 6, `base45` for 7, `binary` for 8, `url` for 9,
`quotedprintable` for 10, and `uuencode` for 11.

`autodecode` passes a depth of 3 and a node count of 16 to `decode_tree`,
which clamps them to `MAX_DECODE_DEPTH`, 12, and `MAX_TREE_NODES`, 256. The
target keeps the tree that small so that the aggressive mode cannot take over
a time slice of ClusterFuzzLite, as the comment above the call says.
`hexdump::reverse` refuses a dump longer than 8 characters for each byte of
`MAX_HEXDUMP_BYTES`, 16 MiB, far above the bound of the target.

## Corpus

`fuzz/corpus` holds one directory of seed inputs for each target, named after
it.

| Directory | File | Bytes | Content |
| --- | --- | --- | --- |
| `autodecode` | `b64_hello` | 20 | `SGVsbG8sIFdvcmxkIQ==`, the base64 of `Hello, World!` |
| `autodecode` | `hex_flag` | 18 | `666c61677b6865787d`, the hex of `flag{hex}` |
| `chain` | `hex_then_reverse` | 6 | `0x00` for one operation, `0x05` for `hex-decode`, and the payload `4869` |
| `encodings_decode` | `b64_hello` | 21 | `0x01` for `base64`, then `SGVsbG8sIFdvcmxkIQ==` |
| `filetype_identify` | `png_magic` | 16 | the 8 bytes `89 50 4e 47 0d 0a 1a 0a`, the length 13, and `IHDR` |
| `hashid_identify` | `md5` | 32 | `5d41402abc4b2a76b9719d911017c592` |
| `hexdump_reverse` | `hello_dump` | 57 | one dump line, `00000000: 4865 6c6c 6f` padded with spaces, then `Hello` and a newline |
| `jwt_decode` | `jwt_hs256` | 155 | a token whose header is `{"alg":"HS256","typ":"JWT"}` |
| `jwt_decode` | `jwt_none` | 92 | a token whose header is `{"alg":"none","typ":"JWT"}` and whose signature is empty |
| `padding` | `pkcs7_hello` | 17 | `0x0f` for a block size of 16, then `HELLO WORLD!!!!` and `0x01` |

`build.sh` zips each directory that holds a file into
`$OUT/<target>_seed_corpus.zip` with `zip -j`, so the files sit at the root of
the archive. `.gitignore` lists `/fuzz/target`, `/fuzz/artifacts`, and
`/fuzz/coverage`, and not `fuzz/corpus`.

## Nested workspace

`fuzz/Cargo.toml` declares the package `happy-cracking-fuzz`, version
`0.0.0`, edition 2024, with `publish = false` and the metadata
`cargo-fuzz = true`. Its `[workspace]` table with `members = ["."]` makes
`fuzz/` the root of its own workspace, with its own `fuzz/Cargo.lock`, and the
`members` of the root `Cargo.toml` list only crates under `crates/`. So
`cargo build --workspace`, `cargo test --workspace`, and
`cargo clippy --workspace` at the root leave the targets out, and the one step
of `static-check.yml` that reads `fuzz/` is
`cargo +nightly fmt --manifest-path fuzz/Cargo.toml -- --check` in the `lint`
job.

```mermaid
flowchart LR
    subgraph fuzzws["fuzz workspace"]
        targets["fuzz_targets, 8 files"]
    end
    targets --> lib["libfuzzer-sys 0.4"]
    targets --> hc["happy-cracking, path ../crates/app/happy-cracking"]
    hc --> mod["happy_cracking::crypto"]
    mod --> solve["hc-solve: autodecode, chain"]
    mod --> encoding["hc-encoding: 12 decoders"]
    mod --> hash["hc-hash: jwt, hashid"]
    mod --> analysis["hc-analysis: hexdump, filetype"]
    mod --> symmetric["hc-symmetric: padding"]
```

The package depends on `libfuzzer-sys` `0.4` and on `happy-cracking` through
the path `../crates/app/happy-cracking`, so the targets build against the
crates of the working tree. Its release profile sets `debug = 1`. Each target
has a `[[bin]]` entry with `test = false`, `doc = false`, and `bench = false`,
in the order `jwt_decode`, `autodecode`, `chain`, `encodings_decode`,
`hexdump_reverse`, `padding`, `hashid_identify`, and `filetype_identify`.

## ClusterFuzzLite build

`.clusterfuzzlite/Dockerfile` starts from
`gcr.io/oss-fuzz-base/base-builder-rust`, copies the repository to
`$SRC/happy-cracking`, makes it the working directory, and copies
`.clusterfuzzlite/build.sh` to `$SRC/`. `.clusterfuzzlite/project.yaml` sets
`language: rust` with the homepage, the primary contact, and the main
repository of the project.

`build.sh` runs under `bash -eu`. From `$SRC/happy-cracking` it runs
`cargo fuzz build -O --debug-assertions` and passes no `-Z` sanitizer flags,
because cargo-fuzz takes the sanitizer and coverage flags from the
environment of ClusterFuzzLite, as its comment says. It copies the binaries
from `fuzz/target/x86_64-unknown-linux-gnu/release`, or from
`target/x86_64-unknown-linux-gnu/release` when the first directory is
missing. The loop names each binary after the stem of a file in
`fuzz/fuzz_targets`, so a file there needs a `[[bin]]` entry of the same name,
and a binary that `cp` cannot find stops the script.

## Workflows

Every job of the three workflows builds with
`google/clusterfuzzlite/actions/build_fuzzers@v1` and `language: rust` and
runs with `google/clusterfuzzlite/actions/run_fuzzers@v1`. Each workflow can
also start by `workflow_dispatch` and grants `contents: read`,
`actions: read`, and `security-events: write`.

| Workflow | Trigger | Job | Sanitizer | Mode | `fuzz-seconds` | `output-sarif` |
| --- | --- | --- | --- | --- | --- | --- |
| `cflite_pr.yml` | `pull_request` on the listed paths | `PR` | `address` | `code-change` | 600 | `true` |
| `cflite_batch.yml` | `schedule`, `0 0/6 * * *` | `BatchFuzzing` | `address` | `batch` | 3600 | `true` |
| `cflite_cron.yml` | `schedule`, `0 0 * * *` | `Pruning` | none given | `prune` | 600 | `true` |
| `cflite_cron.yml` | `schedule`, `0 0 * * *` | `Coverage` | `coverage` | `coverage` | 600 | not set |

`cflite_pr.yml` starts for a pull request that changes a path under
`crates/`, `fuzz/`, or `.clusterfuzzlite/`, the root `Cargo.toml` or
`Cargo.lock`, or a workflow named `.github/workflows/cflite_*.yml`. It also
grants `pull-requests: read`, and its job runs in the concurrency group
`${{ github.workflow }}-${{ matrix.sanitizer }}-${{ github.ref }}` with
`cancel-in-progress: true`. `PR` and `BatchFuzzing` take the sanitizer from a
matrix whose one entry is `address`, with `fail-fast: false`. `Pruning`
passes no sanitizer to either action, and `Coverage` builds and runs with
`coverage`. No workflow names the `undefined` or `memory` sanitizer, and [the
fuzzing rules](../claude/fuzzing.md) keep it that way.

## Merge gate

`.mergify.yml` defines `queue_checks` as `build`, `test`, `lint`,
`Analyze (actions)`, `Analyze (rust)`, `CodeQL` as a success or a neutral,
and one `or` condition: `check-success = PR (address)`, or no changed file
matching
`^(crates/|fuzz/|\.clusterfuzzlite/|Cargo\.toml$|Cargo\.lock$|\.github/workflows/cflite_.*\.yml$)`.
`PR (address)` is the `PR` job of `cflite_pr.yml` with its `address` matrix
entry, and the regular expression names the same paths as the `paths` filter
of that workflow. So the queue waits for the ClusterFuzzLite run exactly when
the pull request starts one, and a pull request outside those paths enters the
queue without it.

The two `Analyze` jobs are the languages of the CodeQL default setup of the
repository, and each uploads its own analysis. Code scanning reports the
`CodeQL` check as neutral with "1 configuration not found" after the
`actions` analysis arrives and while the `rust` analysis is still running,
and turns the same check into a success or a failure once the `rust`
analysis has been processed, a few seconds before `Analyze (rust)` ends. A
neutral counts as failed for `check-success`, so the queue waits for both
`Analyze` jobs and takes a neutral `CodeQL` as not failed, while a failure
from a new alert still holds the pull request out. The `default` queue rule uses `queue_checks` as both its
`queue_conditions` and its `merge_conditions` and merges with `squash`. The
`Main` merge protection for the base `main` asks only for `build`, `test`, and
`lint`, so the ClusterFuzzLite check gates the merge through the queue alone.
