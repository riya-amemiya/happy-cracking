# hc-par

Parallel loops from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It searches and maps index ranges and slices on helper threads that `std::thread::scope` starts and joins for each loop, so the closures borrow the data of the caller, and runs a loop on the calling thread alone when fewer than 2 helpers are free. The crate has no dependencies and no `unsafe`.

## Installation

```bash
cargo add hc-par
```

## Usage

```rust
let words = ["alpha", "beta", "flag{par}", "gamma"];
let found = hc_par::find_map_chunks(&words, 2, |chunk| {
    chunk.iter().find(|word| word.starts_with("flag")).copied()
});
assert_eq!(found, Some("flag{par}"));

let squares = hc_par::map(1000, |i| i * i);
assert_eq!(squares[999], 998_001);

let first = hc_par::find_map_any(1u128 << 70, |i| (i == 12_345).then_some(i));
assert_eq!(first, Some(12_345));
```

## Contents

| Item                                      | Contents                                                                                                                    |
| ----------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `threads`                                 | The thread count of the machine, read once                                                                                  |
| `find_map_any`, `find_map_any_init`       | A value that a closure returns for some index of `0..len`, with one state per thread for the second, and `None` when none does |
| `find_map_chunks`                         | The same search over the chunks of a slice                                                                                  |
| `map`, `map_init`                         | The values of a closure for `0..len` in index order                                                                         |
| `run`                                     | One closure called on the calling thread and on helper threads                                                              |
| `scope`, `Scope`                          | Scoped threads that are marked as helpers                                                                                   |
| `on_helper`                               | Whether the current thread is a helper                                                                                      |
| `lease`, `Lease`                          | Helper threads taken from one count of the process, which never exceeds `threads`, and given back on drop                    |
| `Index`                                   | The index types of the searches, `usize`, `u64`, and `u128`                                                                  |

A search cuts the range into one part per thread and each part into at most 1024 blocks. Each thread starts on its own part and then takes the blocks left in the other parts, and every thread stops at its next index once one of them finds a value, so the value is some match and not necessarily the one at the lowest index.

## Related crates

- [`hc-grep`](https://crates.io/crates/hc-grep): line searcher that splits large buffers with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::par`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
