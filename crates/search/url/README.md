# hc-url

URL parser from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. It parses a URL as the [URL Standard](https://url.spec.whatwg.org/) describes, resolves a relative reference against a base, and keeps the URL in its serialized form. Its only dependency is [`hc-ucd`](https://crates.io/crates/hc-ucd), which holds the Unicode 17.0.0 data of international domain names.

## Installation

```bash
cargo add hc-url
```

## Usage

```rust
use hc_url::{Host, ParseError, Url};

fn main() -> Result<(), ParseError> {
    let url = Url::parse("HTTPS://user@B\u{fc}cher.example:443/a/../b c?q#top")?;
    assert_eq!(url.as_str(), "https://user@xn--bcher-kva.example/b%20c?q#top");
    assert_eq!(url.host(), Some(Host::Domain("xn--bcher-kva.example")));
    assert_eq!(url.port_or_known_default(), Some(443));

    let next = url.join("../c?page=2")?;
    assert_eq!(next.as_str(), "https://user@xn--bcher-kva.example/c?page=2");
    Ok(())
}
```

## Contents

| Item                                                                 | Contents                                                                          |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `Url::parse`                                                         | Parses an absolute URL                                                            |
| `Url::join`                                                          | Resolves a relative reference against the URL                                     |
| `as_str`, `scheme`, `username`, `password`, `host_str`, `host`, `port`, `port_or_known_default`, `path`, `query`, `fragment` | The serialized URL and its components, as slices of one string |
| `set_username`, `set_password`                                       | Replace the credentials, and return `false` for a URL that cannot hold them       |
| `Host`                                                               | The host as a domain, an IPv4 address, or an IPv6 address                         |
| `ParseError`                                                         | The reason for which a URL is refused                                             |

A domain under `http`, `https`, `ws`, `wss`, `ftp`, or `file` is percent-decoded, mapped and checked as [UTS #46](https://www.unicode.org/reports/tr46/) describes, and written in ASCII with Punycode. An IPv4 address is read in decimal, octal, or hexadecimal with one to four parts, and an IPv6 address is written in lowercase with its longest run of zeros compressed. The path, the query, the fragment, and the credentials are percent-encoded each with its own set of characters.

## Related crates

- [`hc-ucd`](https://crates.io/crates/hc-ucd): Unicode character data, from which this crate reads the IDNA mapping, the bidi classes, the joining types, and Normalization Form C
- [`hc-internal`](https://crates.io/crates/hc-internal): re-exports this crate as `hc_internal::url`

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
