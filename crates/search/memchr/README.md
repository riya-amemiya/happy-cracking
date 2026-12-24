# hc-memchr

Byte and substring search from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It finds the first or the last place of one, two, or three bytes, counts the places of a byte, and finds a substring. The crate has no dependencies. It reads short haystacks as 64-bit words and longer ones as blocks of bytes. On x86_64 it compares the blocks with AVX2 instructions when the processor has them and with SSE2 instructions otherwise, and the choice at run time is the only `unsafe` code of the crate. On other targets it reads the blocks with loops that the compiler turns into vector instructions.

`count` is a loop that the compiler turns into vector instructions on every target, so on x86_64 it uses AVX2 only when the build targets an x86-64-v3 CPU, for example with `RUSTFLAGS="-C target-cpu=x86-64-v3"`.

## Installation

```bash
cargo add hc-memchr
```

## Usage

```rust
use hc_memchr::memmem::Finder;

fn main() {
    let text = b"user=ctf\nflag{h3ll0}\n";
    assert_eq!(hc_memchr::memchr(b'\n', text), Some(8));
    assert_eq!(hc_memchr::memrchr(b'\n', text), Some(20));
    assert_eq!(hc_memchr::memchr2(b'{', b'}', text), Some(13));
    assert_eq!(hc_memchr::count(b'\n', text), 2);

    let finder = Finder::new(b"flag{");
    assert_eq!(finder.find(text), Some(9));
    assert_eq!(finder.find(b"no flags here"), None);
}
```

## Contents

| Item                          | Contents                                                                                              |
| ----------------------------- | ----------------------------------------------------------------------------------------------------- |
| `memchr`, `memchr2`, `memchr3` | The first place of one, two, or three bytes                                                          |
| `memrchr`                     | The last place of a byte                                                                              |
| `count`                       | The number of places of a byte                                                                        |
| `frequency`                   | A rank of how often a byte occurs in text and source code, higher for more common bytes               |
| `memmem::Finder`              | A substring finder that owns its needle, with `find`, `needle`, and `find_many`, which writes many places of the needle into a slice at once |

An empty needle matches at 0, and a needle longer than the haystack matches nowhere.

## Related crates

- [`hc-re`](https://crates.io/crates/hc-re): regular expression engine whose literal prefilters search with this crate
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::memchr`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
