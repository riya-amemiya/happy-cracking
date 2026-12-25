# hc-internal

`hc-internal` in `crates/search/internal` is the public library through
which `hrg` and `hfd` take the search crates of the workspace. Its README
describes it as the shared walker, search, printer, regex, encoding, and
filesystem library behind those two tools, and says that other crates can
depend on it directly. The crate is imported as `hc_internal`. It has no
code of its own. `crates/search/internal/src/lib.rs` holds one doc comment
and the `pub use` lines of the modules in the table below, and the crate has
no tests.

```mermaid
flowchart LR
    hrg["hrg"] --> internal["hc-internal"]
    hfd["hfd"] --> internal
    internal --> args["hc-args as args"]
    internal --> base64["hc-base64 as base64"]
    internal --> charset["hc-charset as encoding"]
    internal --> crc32["hc-crc32 as crc32"]
    internal --> find["hc-find as find"]
    internal --> fs["hc-fs as gitconfig, ignore, nfc, unixhome"]
    internal --> gnu["hc-gnu as gnu"]
    internal --> grep["hc-grep as grep"]
    internal --> inflate["hc-inflate as inflate"]
    internal --> json["hc-json as json"]
    internal --> memchr["hc-memchr as memchr"]
    internal --> par["hc-par as par"]
    internal --> pcre["hc-pcre as pcre"]
    internal --> noise["hc-noise as noise"]
    internal --> re["hc-re as re"]
    internal --> ucd["hc-ucd as ucd"]
    internal --> url["hc-url as url"]
    internal --> walker["hc-walker as walker"]
    find --> args
    find --> fs
    find --> gnu
    find --> re
    find --> walker
    fs --> memchr
    fs --> re
    fs --> ucd
    gnu --> memchr
    gnu --> re
    grep --> memchr
    grep --> re
    grep --> json
    grep --> par
    walker --> memchr
    walker --> re
    pcre --> memchr
    pcre --> re
    pcre --> ucd
    re --> memchr
    re --> ucd
    url --> ucd
```

Each arrow is a dependency in a `Cargo.toml`. `hc-args`, `hc-base64`, `hc-charset`, `hc-crc32`,
`hc-inflate`, `hc-json`, `hc-memchr`, `hc-noise`, `hc-par`, and `hc-ucd` depend on no other crate of the workspace. `hc-internal` re-exports
`hc-ucd` as `hc_internal::ucd`, and `hc-pcre`
also re-exports it as `hc_internal::pcre::ucd` and its `charset` module as
`hc_internal::pcre::charset`.

## Modules

| Module | Crate and path | Main items | Topic |
| --- | --- | --- | --- |
| `args` | `hc-args`, `crates/search/args` | `Command`, `Spec`, `Group`, `Choice`, `Kind`, `Action`, `parse`, `Matches`, `Value`, `Stop`, and the `help` and `complete` modules, the table driven command line parser of `hc_internal::find` | [Command line parser](args.md) |
| `base64` | `hc-base64`, `crates/search/base64` | `encode`, `decode`, `encode_url_safe`, `decode_url_safe`, and `Error` | [Encodings](encodings.md) |
| `crc32` | `hc-crc32`, `crates/search/crc32` | `checksum`, `fold_byte`, and `fold_chunk8` | [Hashes and JWT](hashes-and-jwt.md) |
| `encoding` | `hc-charset`, `crates/search/charset` | `Encoding`, `Decoder`, `DecodeOptions`, `DecodeReader`, `decode_all`, and `CoderResult` | [Charset](charset.md) |
| `find` | `hc-find`, `crates/search/find` | `run`, `main`, and `Positionals`, the find and fd command lines of `hfd` and `hfind` | [hfind](hfind.md) |
| `gitconfig` | `hc-fs`, `crates/search/fs/src/gitconfig.rs` | `RepoOpts`, `repo_sources`, `read_config_file_with_limit`, and `MAX_GITCONFIG_FILE_BYTES` (16 MiB) | [Filesystem helpers](filesystem-helpers.md) |
| `gnu` | `hc-gnu`, `crates/search/gnu` | The `colors`, `exclude`, `locale`, `output`, and `regex` modules | [GNU grep compatibility](gnu-grep-compatibility.md) |
| `grep` | `hc-grep`, `crates/search/grep` | The `bytes`, `matcher`, `regex`, `searcher`, and `printer` modules, and `Flags` | [Searcher and printer](searcher-and-printer.md) |
| `ignore` | `hc-fs`, `crates/search/fs/src/ignore.rs` | `Ignore`, `load_ignore`, `glob_to_regex`, `read_ignore_file_with_limit`, and `MAX_IGNORE_FILE_BYTES` (16 MiB) | [Filesystem helpers](filesystem-helpers.md) |
| `inflate` | `hc-inflate`, `crates/search/inflate` | `inflate`, `zlib`, `inflate_prefix`, `Prefix`, `inflate_pieces`, `deflate`, and `zlib_deflate` | [ZIP reader](zip.md) |
| `json` | `hc-json`, `crates/search/json` | `ToJson`, `Key`, `Out`, `Object`, `Array`, `append`, `append_pretty`, `to_string`, `to_string_pretty`, `parse`, `to_value`, `Value`, `Number`, and `Error` | [JSON](json.md) |
| `memchr` | `hc-memchr`, `crates/search/memchr` | `memchr`, `memchr2`, `memchr3`, `memrchr`, `count`, `frequency`, and `memmem::Finder` | [Byte search](memchr.md) |
| `nfc` | `hc-fs`, `crates/search/fs/src/nfc.rs` | `precomposed` | [Filesystem helpers](filesystem-helpers.md) |
| `noise` | `hc-noise`, `crates/crypto/noise` | ChaCha20-Poly1305, BLAKE2s, X25519, Edwards25519 points, and the `Noise_XX_25519_ChaChaPoly_BLAKE2s` handshake | [Noise](noise.md) |
| `par` | `hc-par`, `crates/search/par` | `threads`, `on_helper`, `lease`, `Lease`, `scope`, `Scope`, `run`, `find_map_any`, `find_map_any_init`, `find_map_chunks`, `map`, `map_init`, and `Index` | [Parallel loops](parallel.md) |
| `pcre` | `hc-pcre`, `crates/search/pcre` | `Regex`, `Config`, `MatchOptions`, `CaptureLocations`, `escape`, `Error`, `ucd`, and `charset` | [PCRE](pcre.md) |
| `re` | `hc-re`, `crates/search/re` | `Regex`, `RegexBuilder`, `RegexSet`, `RegexSetBuilder`, `SetMatches`, `Match`, `Matches`, `CaptureLocations`, `escape`, and `Error` | [Regex engine](regex-engine.md) |
| `ucd` | `hc-ucd`, `crates/search/ucd` | `general_category`, `grapheme_break`, the `GB_*` values, `decompose`, `Decomposition`, `compose`, `nfc`, `is_nfc`, `bidi_class`, `joining_type`, `idna`, and `Idna` | [Unicode data](unicode-data.md) |
| `unixhome` | `hc-fs`, `crates/search/fs/src/unixhome.rs`, Unix only | `home_of`, `home_from_passwd_bytes`, `read_passwd_with_limit`, `read_passwd_file_with_limit`, and `MAX_PASSWD_FILE_BYTES` (16 MiB) | [Filesystem helpers](filesystem-helpers.md) |
| `url` | `hc-url`, `crates/search/url` | `Url`, `Host`, and `ParseError` | [URL parser](url.md) |
| `walker` | `hc-walker`, `crates/search/walker` | `WalkBuilder`, `DirEntry`, `WalkState`, `ParallelVisitor`, `ParallelVisitorBuilder`, `tree_threads`, `FileType`, `Error`, `Match`, and the `gitignore`, `glob`, `overrides`, and `types` modules | [Walker](walker.md) |

`unixhome` sits behind `#[cfg(unix)]`, so `hc_internal::unixhome` does not
exist on other targets. `hc-fs` declares it the same way, and its
`gitconfig` module calls `unixhome::home_of` itself.

## Dependents

`hrg` and `hfd` are the only workspace packages whose `Cargo.toml` lists
`hc-internal`. `happy-cracking` and the crates under `crates/crypto/` and
`crates/tools/` do not depend on it, and neither does the nested workspace
in `fuzz/`, which depends on `crates/app/happy-cracking`. `hc-net` under
`crates/tools/` takes `hc-url` and `hc-json` as direct dependencies for
`httpload`, `hc-zip` under `crates/tools/` takes `hc-inflate` for the
Deflate entries of `zipcrack`, and `hc-hash` under `crates/crypto/` takes
`hc-json` for `jwt`. `hc-encoding` under `crates/crypto/` takes `hc-base64`
for its `base64` module. `hc-hash` and `hc-zip` take `hc-crc32` for their
CRC-32.
`hc-hash` and `hc-cipher` under `crates/crypto/` and `hc-crack` under
`crates/tools/` take `hc-par` as a direct dependency for their parallel
searches.

| Package | Modules it imports | Files |
| --- | --- | --- |
| `hrg` | `encoding`, `gitconfig`, `gnu`, `grep`, `ignore`, `json`, `nfc`, `par`, `pcre`, and `walker` | `crates/app/hrg/src/*.rs` |
| `hfd` | `find` | `crates/app/hfd/src/bin/hfd.rs` and `crates/app/hfd/src/bin/hfind.rs` |

Neither package imports `hc_internal::unixhome`. `hrg` searches with `grep`,
`gnu`, and `pcre`, and `hfd` runs `find`, which takes `hc-fs`, `hc-gnu` for
`output::strerror`, `hc-re`, and `hc-walker` as direct dependencies, because
`hc-find` sits under `hc-internal` and cannot import it. [hgrep](hgrep.md) and
[hfind](hfind.md) explain how each tool uses the modules.

## Versions and releases

Every package of the workspace takes its version from `[workspace.package]`
in the root `Cargo.toml`, which is `2.2.0`. `[workspace.dependencies]` lists
every `hc-*` crate with its path and an `=` requirement on that version, for
example `hc-internal = { path = "crates/search/internal", version =
"=2.2.0" }`. `hc-internal` names its seventeen crates with
`workspace = true`, so a release of `hc-internal` depends on the crates of
the same release. A version change edits `[workspace.package]` and every `=`
requirement together, and the README of `hc-internal` shows the version in
its `[dependencies]` example.

`.github/workflows/release.yml` runs when a tag that matches `*.*.*` is
pushed, and from a manual dispatch that defaults to a dry run. It checks
that the tag, without a leading `v`, equals the first `version = ` line of
the root `Cargo.toml`. Unless the run is a dry run, it authenticates with
crates.io through `rust-lang/crates-io-auth-action` for Trusted Publishing.
It then runs `cargo publish --workspace --locked`, so `hc-internal` is
published in the same run as `hrg`, `hfd`, `happy-cracking`, and every other
member under `crates/`, with the same version.
