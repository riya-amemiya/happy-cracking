# hc-walker

Parallel directory walker from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `hrg` and `hfd` commands walk directories with this crate, and `hc-internal` re-exports it as `hc_internal::walker`.

## Installation

```bash
cargo add hc-walker
```

## Modules

| Module      | Contents                                                                     |
| ----------- | ---------------------------------------------------------------------------- |
| crate root  | `WalkBuilder`, `DirEntry`, `WalkState`, parallel visitors, and `tree_threads` |
| `gitignore` | Matchers for `.gitignore`, `.ignore`, and git exclude files                  |
| `glob`      | Glob patterns and glob sets compiled to regular expressions                  |
| `overrides` | Include and exclude globs that take precedence over ignore rules             |
| `types`     | File type definitions and their selection and negation                       |

## Related crates

- [`hc-internal`](https://crates.io/crates/hc-internal): shared search helpers that re-export this crate as `walker`
- [`hrg`](https://crates.io/crates/hrg): GNU grep and ripgrep compatible searcher built on this crate
- [`hfd`](https://crates.io/crates/hfd): find and fd compatible walker built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
