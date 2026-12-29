# CLAUDE.md - AI Assistant Guide for happy-cracking

## Reply Scope

Do only what the user's words name: no inputs, options, files, or behavior the request does not name, and no question option that skips, defers, or contradicts what the user ordered. Reply text holds only direct answers to questions in the user's latest message, and every other sentence or filler token is deleted before sending. With no question, the reply has no text at all: not after the tool calls, and not in reply to a harness request for visible output. When the user says to be silent, write no text at all. Never write meaningless reports such as "pushed", "committed", or "edited". When the user demands prevention, make the prevention edit silently and commit and push it.

## Project Overview

**happy-cracking** is a CTF (Capture The Flag) toolkit written in Rust, providing command-line utilities for cryptographic encoding/decoding, classic ciphers, hash operations, and analysis tools commonly used in security competitions. It emphasizes correctness, performance, and robustness against Denial of Service (DoS) attacks in its cryptographic implementations.

`docs/architecture.md` lists the crates and links to one file per topic under `docs/architecture/`. Those files explain how each crate works, with diagrams. Read the files of the topics a change touches before changing how data flows, and update them in the same change. The user guides of the commands are under `docs/readme/`, one file per category of `README.md`.

## Files to Read for a Task

This file holds what every change needs. The files below are not loaded with it, so open the one whose work matches the change.

- Read [`docs/claude/structure.md`](docs/claude/structure.md) before looking for, adding, moving, or removing a crate, a module, a test file, or a workflow.
- Read [`docs/claude/commands.md`](docs/claude/commands.md) before building, testing, linting, or running the benchmark, `happy-cracking`, `hgrep`, or `hfind`.
- Read [`docs/claude/adding-a-command.md`](docs/claude/adding-a-command.md) before adding a command or a module to `happy-cracking`.
- Read [`docs/claude/invariants-crypto.md`](docs/claude/invariants-crypto.md) before changing `hc-aes`, `hc-encoding`, `hc-cipher`, `hc-digest`, `hc-hash`, `hc-math`, `hc-noise`, or `hc-symmetric`.
- Read [`docs/claude/invariants-tools.md`](docs/claude/invariants-tools.md) before changing `crates/app/happy-cracking`, `hc-analysis`, `hc-crack`, `hc-solve`, `hc-net`, `hc-tls`, `hc-x509`, or `hc-tls-provider`.
- Read [`docs/claude/invariants-search.md`](docs/claude/invariants-search.md) before changing a crate under `crates/search/`, `hrg`, or `hfd`.
- Read [`docs/claude/fuzzing.md`](docs/claude/fuzzing.md) before adding or changing a fuzz target or the ClusterFuzzLite setup.
- Read [`docs/claude/ci.md`](docs/claude/ci.md) before changing a workflow, Dependabot, or the Mergify rules, or when a CI job fails.
- Read [`docs/claude/dependencies.md`](docs/claude/dependencies.md) before adding, removing, or updating a dependency.

## Code Conventions

### Module Structure

Each crypto operation has its own module in the `src/` directory of one crate under `crates/crypto/` or `crates/tools/`, and `crates/app/happy-cracking/src/crypto/mod.rs` re-exports it as `happy_cracking::crypto::<module>`. Modules expose a `run()` function for CLI integration and individual functions for library use. CLI action enums derive `hc_args::Subcommand` for subcommand parsing. Commands are organized into categories in `crates/app/happy-cracking/src/main.rs` with section comments.

### Error Handling

Use `hc_error::Result` for fallible operations. Use `.context()` to add error context for better messages. Return `Result<()>` from `run()` functions.

### Testing Conventions

Integration tests go in the `tests/` directory of the crate whose module they test, such as `crates/crypto/encoding/tests/`; tests that run the `happy-cracking` binary live in `crates/app/happy-cracking/tests/`, tests for the companion binaries live in `crates/app/hrg/tests/` and `crates/app/hfd/tests/`, and tests for the TLS client, the certificate verifier, and the TLS provider live in `crates/tools/tls/tests/`, `crates/tools/x509/tests/`, and `crates/tools/tls-provider/tests/`. The crates under `crates/search/` keep their unit tests in `src/tests.rs` or in test modules of their source files. Test files follow `{module}_test.rs` naming. Include empty string tests, roundtrip tests, error case tests, and CTF-style test data (e.g., `flag{...}` format). Include security regression tests (e.g., `crates/crypto/math/tests/ec_dos.rs`, `crates/crypto/math/tests/rsa_dos.rs`, `crates/crypto/cipher/tests/railfence_dos.rs`) to prevent performance regressions or DoS vulnerabilities.

### Security & Robustness Guidelines

- **DoS Prevention:** Always check for zero moduli, zero denominators, or invalid parameters that could cause panics before performing mathematical operations.
- **Resource Limits:** Respect resource limits (e.g., `chain` module's 50-operation limit and 50MB output size). Avoid infinite loops or unbounded recursion.
- **Algorithm Efficiency:** Use `BigUint` optimized methods (like `nth_root`) over naive loops. Use Pollard's Rho for factorization instead of trial division for large numbers to prevent hangs. Use `Montgomery` optimization in `mathtools.rs` for `u128` modular arithmetic to avoid `BigUint` allocation overhead.
- **Input Validation:** Validate all inputs before processing, especially for complex structures like JWTs or elliptic curve points.

## Notes for AI Assistants

- This is a legitimate security/CTF educational tool, not malware
- The Rust edition is 2024 (nightly features may be used)
- All code must pass clippy with `-D warnings` (warnings as errors)
- Keep functions pure and testable where possible
- Prefer `&str` for input parameters, return owned `String` for results
- Commands in `crates/app/happy-cracking/src/main.rs` are organized by category with comments
- Base32, Base45, Base58, Base62, Base64, base64url, Base85, Base91, hexadecimal, uuencode, Quoted-Printable, and URL percent-encoding are implemented without external encoding crates other than `radixty`, MD4 and MD5 in `hc-digest` without an external hash crate, CRC-32 in `hc-crc32` without any dependency, DES and Triple-DES in `hc-symmetric` without an external cipher crate, AES-128, AES-192, and AES-256 in `hc-aes` without any dependency, ChaCha20, Poly1305, BLAKE2s, X25519, the Noise XX handshake, and ChaCha20 random generators in `hc-noise` without any dependency, the root certificates that Mozilla trusts for TLS servers in `hc-roots` without any dependency, the parallel loops of the searches and the crackers on scoped threads in `hc-par` without any dependency, DEFLATE and zlib decoding and compression in `hc-inflate` without any dependency, ZIP reading with ZipCrypto and WinZip AES in `hc-zip` without an external archive crate, and the TLS 1.3 and TLS 1.2 client in `hc-tls` and X.509 certificate verification in `hc-x509` with no dependency outside the workspace
- Unicode data comes from `runicode`, URL parsing from `uriel`, big integers from `digitan`, JSON from `ninjson`, Base64 from `radixty`, regular expressions with the syntax of the `regex` crate from `matchador`, byte and substring search from `haymdall`, and UTF-8 decoding from `decodin`. The eight crates have their own repositories under `riya-amemiya` and their own versions, so a change to one of them is a pull request there
- The `chain` module in `hc-solve` references the encoding modules via `hc_encoding::*`
- Math and primes modules use `u128` for number representation, with Montgomery optimization for odd moduli
- Security regression tests in the `tests/` directories of the crates (like `crates/crypto/math/tests/ec_dos.rs`) ensure robustness against DoS attacks
- CI runs the tests, fmt, clippy, the builds, and the benchmarks. Open a pull request as soon as its change is written, put the `benchmark` label on a pull request that changes a search engine so that `.github/workflows/bench.yml` measures it against its base, and repair a check that fails by a push to the same pull request instead of running the workspace checks or the benchmarks locally first
- Open pull requests in parallel. One that changes the same files as an open pull request is based on the branch of that pull request
- Nothing written into this repository or sent from it, whether code, tests, docs, READMEs, crate descriptions, commit messages, pull request titles and bodies, or release notes, names a project that depends on these crates or gives the rules or needs of another repository as the reason for a change; a change is described by what it does for the crates and commands of this repository alone, and a consumer-facing re-export is described by the API it offers
- Keep `CLAUDE.md`, `AGENTS.md`, the files under `docs/claude/`, `docs/architecture.md`, and the files under `docs/architecture/` and `docs/readme/` current when the structure, a command, or an option changes
