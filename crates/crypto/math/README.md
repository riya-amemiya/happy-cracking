# hc-math

Number theory and public key tools from the [happy-cracking](https://github.com/riya-amemiya/happy-cracking) project. The `happy-cracking` command line runs its `math`, `primes`, `numconv`, `rsa`, `dh`, and `ec` commands on this crate.

## Installation

```bash
cargo add hc-math
```

## Modules

| Module      | Contents                                                                             |
| ----------- | ------------------------------------------------------------------------------------ |
| `mathtools` | GCD, LCM, modular inverse, modular exponentiation, and Montgomery arithmetic          |
| `primes`    | Primality tests and factorization with Pollard's Rho                                 |
| `numbersys` | Conversion between number bases 2 to 36                                              |
| `rsa`       | RSA key computation, encryption, decryption, and attacks such as Wiener and Hastad   |
| `dh`        | Diffie-Hellman public keys, shared secrets, and discrete logarithms                   |
| `ec`        | Elliptic curve point arithmetic, point order, and Pohlig-Hellman                     |

## Related crates

- [`happy-cracking`](https://crates.io/crates/happy-cracking): CTF toolkit whose math, RSA, Diffie-Hellman, and elliptic curve commands are built on this crate

## License

[MIT](https://github.com/riya-amemiya/happy-cracking/blob/main/LICENSE)
