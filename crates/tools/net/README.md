# hc-net

The network modules of the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) CTF toolkit, which builds its `httpload` and `portscan` commands on them.

## Installation

```bash
cargo add hc-net
```

## Modules

| Module     | Purpose                                                                       |
| ---------- | ----------------------------------------------------------------------------- |
| `httpload` | Concurrent HTTP and HTTPS load generation with latency histograms, with TLS from `hc-tls-provider` |
| `portscan` | nmap output parsing and port scanning through nmap                            |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose `httpload` and `portscan` commands are built on this crate
- [`hc-tls-provider`](https://crates.io/crates/hc-tls-provider): rustls `CryptoProvider` that `httpload` uses for every TLS connection

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
