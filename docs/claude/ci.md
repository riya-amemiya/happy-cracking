# CI/CD Pipeline

The GitHub Actions workflow (`.github/workflows/static-check.yml`) runs on PRs and pushes to main:

1. **Build** - `cargo build --workspace --verbose`
2. **Test** - `cargo test --workspace --verbose`
3. **Lint** - `cargo +nightly fmt --all -- --check`, `cargo +nightly clippy --workspace -- -D warnings`, and `cargo +nightly fmt --manifest-path fuzz/Cargo.toml -- --check`

All checks must pass before merging. The Mergify merge queue in `.mergify.yml` also requires the `CodeQL` check, and the ClusterFuzzLite `PR (address)` check whenever the pull request touches a path that triggers `cflite_pr.yml`. `conflict_resolvers` with `auto: true` has Mergify merge `main` into a pull request that conflicts with it and push that merge commit to the branch of the pull request when its strategies settle every conflicting file. It pushes nothing to a draft, a queued pull request, or a Dependabot pull request.

`.github/workflows/release.yml` runs when a version tag such as `1.3.0` is pushed. It checks that the tag matches `version` in `[workspace.package]` of the root `Cargo.toml` and publishes every workspace member under `crates/` to crates.io with `cargo publish --workspace` through Trusted Publishing. The `cflite_*.yml` workflows run ClusterFuzzLite on pull requests and on a schedule.

`.github/workflows/pr-body.yml` runs when a pull request is opened, edited, reopened, or pushed to, whatever its base branch is, so a pull request that is based on the branch of another one is covered too. It removes the lines that match `.github/pr-body/attribution.jq` from the body with the token of the workflow, because the GitHub proxy of Claude Code appends the Claude Code footer to every body it sends. It is not a check that gates merging.

`.github/workflows/bench.yml` runs when the `benchmark` label is put on a pull request to `main`, and again on every push while the label stays. It checks out the head and the base commit of the pull request side by side. The `hc-re` job builds the `re` bench of `hc-re` for both and runs them in turn five times with `.github/bench/hc-re.py`, and the `tools` job builds `hrg` and `hfd` for both and times 23 commands over the Cargo registry sources nine times in turn with `.github/bench/tools.py`. The `hc-noise` job runs on `macos-latest`, so on aarch64, copies the program of `.github/bench/noise` from the head into both sides, builds it against the `hc-noise` of each side, and runs the two in turn nine times with `.github/bench/noise.py`; the program measures ChaCha20-Poly1305 sealing and opening, ChaCha20, and Poly1305 in MB/s, and BLAKE2s, X25519, and a whole Noise XX handshake in microseconds. Each job prints the best number of each side and their ratio as a table in its log and its job summary, and marks a command whose output differs. It is not a check that gates merging.
