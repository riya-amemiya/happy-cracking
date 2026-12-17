# hc-net

The network modules of the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) CTF toolkit, which builds its `httpload` and `portscan` commands on them.

## Installation

```bash
cargo add hc-net
```

## Modules

| Module     | Purpose                                                                       |
| ---------- | ----------------------------------------------------------------------------- |
| `httpload` | Concurrent HTTP and HTTPS load generation with latency histograms, with TLS from `hc-tls` |
| `portscan` | nmap output parsing and port scanning through nmap                            |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose `httpload` and `portscan` commands are built on this crate
- [`hc-tls`](https://crates.io/crates/hc-tls): TLS 1.3 and TLS 1.2 client that `httpload` uses for every TLS connection
- [`hc-roots`](https://crates.io/crates/hc-roots): root certificates that `httpload` trusts

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
