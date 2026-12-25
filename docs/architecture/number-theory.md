# Number theory

`hc-math` in `crates/crypto/math` holds six modules. Each one defines a
`hc_args::Subcommand` enum and a `run` function, and the private module
`euclid` holds the GCD and the extended GCD of big integers that they share.
The private modules `field`, `curve`, and `table` hold the arithmetic and
the search of [Baby steps on fixed limbs](#baby-steps-on-fixed-limbs), and
`ecm` the elliptic curve method of
[Primality and factorization](#primality-and-factorization).
`crates/app/happy-cracking/src/main.rs` wires `math`, `primes`, and
`numconv` in `UtilitiesCommands`, `rsa` in `HashCryptoCommands`, and `ec`
and `dh` in `AdvancedCryptoCommands`. The crate depends on `hc-encoding` of
the workspace for hex output, on `hc-bigint` of the workspace for its big
integers, the `BigUint` and `BigInt` that [Big integers](bigint.md)
describes, and on `hc-par` of the workspace for the curves that the
elliptic curve methods of `primes` try on several threads and for the
threads of `ec pohlig-hellman`. `euclid::gcd` is Stein's binary
GCD on `BigUint`, and `euclid::extended_gcd` runs the extended Euclidean
algorithm on `BigInt` and returns a non-negative GCD with its Bezout
coefficients. The options and the output of `rsa`
are in [Hash and crypto](../readme/hash-and-crypto.md), and those of `ec` and
`dh` in [Advanced crypto](../readme/advanced-crypto.md).

| Module      | Command   | Integers                                          | Work                                         |
| ----------- | --------- | ------------------------------------------------- | -------------------------------------------- |
| `mathtools` | `math`    | `u128`, `BigInt` in `modinv`, `BigUint` for even moduli above `u64::MAX` | GCD, LCM, inverse, power, Montgomery types |
| `primes`    | `primes`  | `u128`, `BigUint` in the `_biguint` functions     | Miller-Rabin, trial division, Pollard's Rho, elliptic curve method |
| `numbersys` | `numconv` | `u128`                                            | Conversion between bases 2 to 36             |
| `rsa`       | `rsa`     | `BigUint`, `BigInt` for signed Bezout terms       | RSA operations and attacks                   |
| `ec`        | `ec`      | `BigInt` coordinates, `BigUint` scalars and orders | Curve arithmetic, point order, Pohlig-Hellman |
| `dh`        | `dh`      | `BigUint`                                         | Public key, shared secret, discrete log      |

```mermaid
flowchart LR
    util["math, primes, numconv"] --> mt["mathtools"]
    util --> pr["primes"]
    util --> ns["numbersys"]
    rsaC["rsa"] --> rsa["rsa"]
    adv["ec, dh"] --> ec["ec"]
    adv --> dh["dh"]
    pr -- "Montgomery, Montgomery64" --> mt
    pr -- "find_map_any" --> par["hc-par"]
    rsa -- "pollard_rho_biguint, ecm_biguint" --> pr
    ec -- "factorize_biguint" --> pr
```

The commands parse their numbers from text. `math`, `primes`, and `numconv`
read `u128`, so they refuse a number above `u128::MAX` at the parse. `rsa`,
`ec`, and `dh` read big integers, and bound them twice. The trimmed decimal
text may hold at most 4933 digits, the length of the largest 16384-bit
number, and that check runs before the parse, so a long argument costs a
length comparison. Each operation then refuses any operand of more than
16384 bits. `test_parse_rsa_int_rejects_oversized_decimal`,
`test_parse_ec_int_rejects_oversized_decimal`, and
`test_parse_dh_int_rejects_oversized_decimal` require the decimal check to
answer within 100 ms.

| Constant               | Value        | Module | What it bounds                               |
| ---------------------- | ------------ | ------ | -------------------------------------------- |
| `MAX_RSA_DEC_LEN`      | 4933         | `rsa`  | Digits of a trimmed decimal argument         |
| `MAX_RSA_BITS`         | 16384        | `rsa`  | Bits of every operand                        |
| `MAX_HASTAD_E`         | 64           | `rsa`  | `e` of Hastad and the length of each list    |
| `MAX_FERMAT_ITERS`     | 10000000     | `rsa`  | Steps of Fermat's method                     |
| `MAX_POLLARD_P1_BOUND` | 10000000     | `rsa`  | Smoothness bound of Pollard's p - 1          |
| `MAX_EC_DEC_LEN`       | 4933         | `ec`   | Digits of a decimal argument after its sign  |
| `MAX_EC_BITS`          | 16384        | `ec`   | Bits of coordinates, parameters, scalars     |
| `MAX_BSGS_ITERATIONS`  | `1 << 22`    | `ec`   | Baby steps, `isqrt(order) + 1`               |
| `MAX_POINT_ORDER_ITERATIONS` | `1 << 22` | `ec` | Additions of the point order search         |
| `MAX_DH_DEC_LEN`       | 4933         | `dh`   | Digits of a trimmed decimal argument         |
| `MAX_DH_BITS`          | 16384        | `dh`   | Bits of every operand                        |
| `MAX_BSGS_ITERATIONS`  | `1 << 22`    | `dh`   | Baby steps, `isqrt(q) + 1` for each prime factor `q` of the order |

## Montgomery arithmetic

`mathtools::modpow` computes `base^exp mod m` for `u128` operands and picks
its arithmetic by the size and the parity of the modulus.

```mermaid
flowchart TD
    call["modpow(base, exp, m)"] --> zero{"m is 0"}
    zero -- yes --> err["Error: Modulus must be non-zero"]
    zero -- no --> one{"m is 1"}
    one -- yes --> r0["0"]
    one -- no --> small{"m at most u64::MAX"}
    small -- yes --> odd64{"m odd"}
    odd64 -- yes --> m64["Montgomery64, R = 2^64"]
    odd64 -- no --> sq["Square and multiply in u128"]
    small -- no --> odd128{"m odd"}
    odd128 -- yes --> m128["Montgomery, R = 2^128"]
    odd128 -- no --> big["BigUint::modpow"]
```

Montgomery form keeps a value `a` as `aR mod m`, and `reduce` turns a
double-width product `t` into `tR^-1 mod m` with two multiplications, an
addition, and a shift instead of a division. That needs `m_prime`, which is
`-m^-1 mod R` and exists only for an odd `m`, so `Montgomery64::new` and
`Montgomery::new` refuse an even modulus with an error instead of a panic.
`mathtools_security_test.rs` pins both messages.

- `Montgomery64` works with `R = 2^64`. `new` finds `m^-1 mod 2^64` with six
  Newton steps `x = x * (2 - m * x)` from 1, and `R^2 mod m` from the square
  of `R mod m` in `u128`. `reduce` takes a `u128`, and when the sum
  overflows, the lost carry is worth `2^64` in the quotient, so a wrapping
  subtraction of `m` corrects it.
- `Montgomery` works with `R = 2^128`. `new` uses seven Newton steps, and
  finds `R^2 mod m` by doubling `R mod m` 128 times. Each doubling keeps the
  top bit that the shift pushes out, and subtracts `m` with a wrapping
  subtraction when that bit was set or the shifted value reaches `m`, so a
  modulus above `2^127`, whose doubled value can reach `2^128`, gets the
  right `R^2 mod m` as well. `test_modpow_modulus_above_2_127` and
  `test_is_prime_composite_above_2_127` pin moduli above `2^127`.
  `modpow`, `miller_rabin`, `pollard_rho`, and the elliptic curve method of
  `primes` build a `Montgomery` for every odd modulus above `u64::MAX`.
- `widening_mul_u128` multiplies two `u128` values from their 64-bit halves
  into a low and a high `u128`, and `Montgomery::reduce` takes that pair.
- `transform` enters Montgomery form by multiplying with `r2`, `reduce_from`
  leaves it, and `pow` squares and multiplies from `transform(1)`.

An even modulus up to `u64::MAX` keeps the plain square and multiply in
`u128`, because both factors are below `2^64` and their product fits. An
even modulus above `u64::MAX` goes to `BigUint::modpow`, and
`test_modpow_overflow` pins that path with `3^100 mod 2^65`. `modinv` runs
the extended Euclidean algorithm on `BigInt`, because a `u128` above
`i128::MAX` does not fit the signed type, and `test_modinv_large_inputs`
pins the inverse of `u128::MAX - 2` modulo `u128::MAX`. `gcd` is Euclid's
algorithm on `u128`, and `lcm` returns 0 when either number is 0 and
otherwise refuses an overflow of `(a / gcd) * b` as `LCM overflow`.

## Primality and factorization

`primes::is_prime` runs Miller-Rabin in Montgomery form. A number up to
`u64::MAX` goes to `miller_rabin_u64` with the 12 prime bases from 2 to 37
and `Montgomery64`, and a larger one to `miller_rabin` with the 20 prime
bases from 2 to 71 and `Montgomery`. Both stop at the first base that is not
below the number. `test_is_prime_large_performance` requires `2^64 - 59` and
`2^127 - 1` to be found prime within 50 ms each.

```mermaid
flowchart TD
    n["factorize(n) on u128"] --> le1{"n at most 1"}
    le1 -- yes --> none["No factors"]
    le1 -- no --> trial["Divide out 2, 3, 5, 7, 11, 13"]
    trial --> rec["factor_recursive"]
    rec --> lt{"below 1000"}
    lt -- yes --> td["Trial division"]
    lt -- no --> mr{"is_prime"}
    mr -- yes --> push["Keep n as a prime"]
    mr -- no --> sq{"n is a square"}
    sq -- yes --> root["d = isqrt(n)"]
    sq -- no --> size{"n at most u64::MAX"}
    size -- yes --> rho64["pollard_rho_u64"]
    size -- no --> rho128["brent_u128, c = 1, r up to 1 << 12"]
    rho64 --> found{"divisor found"}
    rho128 --> found
    found -- no --> ecm["ecm"]
    found -- yes --> split["factor_recursive on d and n / d"]
    root --> split
    ecm --> split
```

`factor_recursive` keeps a number only when `is_prime` accepts it, and
otherwise splits it with `find_divisor`, which always returns a divisor
`d` with `1 < d < n`. A square gives its root from `isqrt`, Newton's method
on `u128` from an estimate in `f64` raised by 4096 so that it starts above
the root. A number up to `u64::MAX` goes to `pollard_rho_u64`, and a larger
one to a short run of Brent's walk with `c = 1` that stops once `r` passes
`1 << 12`, which finds the factors below about `2^24`. When either gives no
divisor, `ecm` finds one.

`pollard_rho` is Pollard's Rho with Brent's cycle detection. A number up to
`u64::MAX` goes to `pollard_rho_u64`, the same algorithm on `u64` and
`Montgomery64`, and an even number gives 2. A larger number runs
`brent_u128` with `c` taken in turn from 1, 3, 5, 7, 2, 4, 6, and 8. The walk
is `f(x) = x^2 + c` in Montgomery form from `y = 2`. The products of
`|x - y|` gather in `q` over batches of up to 100 steps, and one binary GCD
per batch tests them. When a batch gives `n` itself, the walk goes back to
the start of the batch and takes one GCD per step, and a walk that still
ends at `n` makes `pollard_rho` move to the next constant. The cycle length `r` doubles each round, and once it
passes `1 << 20` `pollard_rho` returns `n` at once, without trying the other
constants. `pollard_rho_biguint` reports that `n` as a failure for
`rsa pollard-rho` and `rsa auto`.

`ecm` is Lenstra's elliptic curve method on Montgomery curves
`By^2 = x^3 + Ax^2 + x` with Suyama's parametrization, which makes the
order of each curve a multiple of 12. Curve `sigma` starts from
`u = sigma^2 - 5` and `v = 4 sigma` at the point `(u^3 : v^3)`, and
`(A + 2) / 4 = (v - u)^3 (3u + v) / (16 u^3 v)` needs one inverse modulo
`n`, which `inverse_mod` computes with the binary extended Euclidean
algorithm. A denominator that shares a factor with `n` gives that factor at
once. The points keep only `X` and `Z`, a doubling costs 5 multiplications
and a differential addition 6, and the Montgomery ladder multiplies by a
scalar from both. Stage 1 multiplies the point by each prime power up to
`B1` and takes the GCD of `Z` with `n`. Stage 2 covers each prime `q` up to
`100 B1` as `q = mD ± j` with `D` of 210 for `B1` below 2000 and 2310 from
2000 on. The baby steps `jQ` for the odd `j` below `D / 2` that share no
factor with `D` get `Z = 1` through one inverse of the product of their `Z`,
the giant steps `mDQ` follow by differential additions, and each prime
multiplies `X_m - x_j Z_m` into a product whose GCD with `n` ends the
curve. A GCD of 1 or `n` gives no factor.

`ECM_LEVELS` lists the bound `B1` and the number of curves of each round:
8 curves with 150, 24 with 500, 64 with 2000, and 256 with 11000. The last
round repeats with new curves until a factor appears, and `sigma` counts
up from 6 across all rounds, so no curve runs twice. The curves of a round
run through `hc_par::find_map_any`, and the first factor stops the others.
`ecm_primes` sieves the primes up to 1100000, the largest `100 B1`, once per
process. The search has no step limit, because the smallest prime factor of
a composite `u128` is below `2^64` and each curve has the same chance to
find it. `primes_dos.rs` requires the factorization of
166153499473114561646947067345511247, the product of the primes after
`2^58` and `2^59`, into those two primes within 2 seconds.

`factorize_biguint` extends this to numbers above `u128::MAX`. A part that
fits in `u128` goes to `factorize`. A larger part goes to
`pollard_rho_biguint` and, when that fails, to `ecm_biguint`. A part that
neither splits is kept as one factor.
`test_factor_large_composite_dos_protection` in `ec_dos.rs` pins the split
of `(2^40 + 15) * (2^89 - 1)`, a number above `u128::MAX`, and
`test_factorize_biguint_48_bit_factor_above_u128` in `primes_test.rs` the
split of a 48-bit prime times `2^89 - 1`.

`pollard_rho_biguint` refuses `n <= 1`, gives 2 for an even `n`, and walks
`f(x) = x^2 + c` with `pollard_rho_brent` on the `Field` of
[Baby steps on fixed limbs](#baby-steps-on-fixed-limbs), so a step is one
Montgomery multiplication and one addition on limbs with no allocation. The
products of `x - y` gather in `q` over batches of up to 128 steps, and one
GCD per batch tests them. `c` starts at 1. A walk whose GCD is `n` even
step by step moves to the next `c`, up to 19, and a walk whose `r` passes
1000000 without a factor ends the search, because a walk with another
constant costs the same and finds a factor of that size no sooner.

`ecm_biguint` is the elliptic curve method, which finds a prime factor `p`
when the order of a curve modulo `p` is smooth, so its cost follows the
size of the smallest factor and not of `n`. It refuses `n <= 1`, gives 2
for an even `n`, and reports `The elliptic curve method failed to factor n`
after 64 curves. `ecm::factor` takes the curves from Suyama's
parametrization with `sigma` from 6 to 69, whose group order is a multiple
of 12, and keeps a point as the Montgomery pair `(X, Z)` on `Field`.

```mermaid
flowchart TD
    n["ecm::factor(n)"] --> batch["hc_par::map over the next threads() values of sigma"]
    batch --> curve["attempt: a24 and the start point from sigma"]
    curve --> inv{"gcd of the denominator of a24 and n"}
    inv -- "between 1 and n" --> out["Factor"]
    inv -- "1" --> s1["Stage 1: ladder by every prime power up to 10000"]
    s1 --> g1{"gcd(Z, n)"}
    g1 -- "between 1 and n" --> out
    g1 -- "n" --> slow["Stage 1 again with a GCD after every prime power"]
    slow --> g1
    g1 -- "1" --> s2["Stage 2: primes up to about 1050000"]
    s2 --> g2{"gcd of the product and n"}
    g2 -- "between 1 and n" --> out
    g2 -- "1 or n" --> next["Next curve"]
```

Stage 1 multiplies the point by the largest power up to 10000 of each prime
up to 10000 with the Montgomery ladder. Stage 2 finds a factor when the
order of the point left by stage 1 is one prime `q` up to about 1050000. It
writes `q` as `210 m + j` or `210 m - j` with `j` one of the 24 numbers
below 105 that are coprime to 210, keeps `jQ` for those `j`, steps `mQ'`
for `Q' = 210 Q` and `m` from 47 to 5000 with one differential addition
each, and multiplies `X(mQ') Z(jQ) - X(jQ) Z(mQ')` into one product, which
`q` divides exactly when `mQ' = jQ` or `mQ' = -jQ`. The curves run in
batches of `hc_par::threads()`, and a batch gives the factor of its lowest
`sigma`, so the answer is that of the lowest `sigma` that finds a factor,
on any number of threads.
`primes_test.rs` factors the product of two 48-bit primes with it.

`rsa pollard-rho` and `rsa auto` call both functions.

`format_factors` writes `p^e` for an exponent above 1, joins the factors
with ` × `, and writes `1` for an empty list.

## Base conversion

`numbersys::convert` trims the input, refuses a base outside 2 to 36 and an
empty input, parses the text with `u128::from_str_radix`, and writes the
value in the target base with the digits `0-9` and lowercase `a-z`. Zero is
written as `0`.

## RSA

Every `rsa` subcommand reads its numbers with `parse_rsa_int` and works on
`BigUint`. `big_modpow` refuses a zero modulus before it calls
`BigUint::modpow`, and `rsa_zero_mod_fix.rs` pins its message
`Modulus must be non-zero`. `compute_d` refuses `p = 0` and `q = 0` before it
subtracts 1 from them, because the subtraction would go below zero on
`BigUint`, which `rsa_compute_d_dos.rs` pins.

| Subcommand       | Function                | Method                                                    |
| ---------------- | ----------------------- | --------------------------------------------------------- |
| `compute-d`      | `compute_d`             | `e^-1 mod (p - 1)(q - 1)` by the extended Euclidean algorithm |
| `encrypt`        | `big_modpow`            | `m^e mod n`                                               |
| `decrypt`        | `big_modpow`            | `c^d mod n`                                               |
| `factorize-n`    | `fermat_factor`         | Fermat's method with 1000000 steps                        |
| `wiener`         | `wiener_attack`         | Continued fraction of `e / n`                             |
| `small-e`        | `BigUint::nth_root`     | Integer `e`-th root of `c`                                |
| `hastad`         | `hastad_broadcast`      | CRT of `e` ciphertexts, then the `e`-th root              |
| `common-modulus` | `common_modulus_attack` | `c1^s * c2^t mod n` with `e1 s + e2 t = 1`                |
| `pollard-p1`     | `pollard_p1`            | `a = a^k mod n` for `k` from 2 to `B`                     |
| `pollard-rho`    | `pollard_rho_biguint`, `ecm_biguint` | Pollard's Rho, Brent's variant, then the elliptic curve method |
| `auto`           | `auto_attack`           | The attacks in a fixed order                              |

- `fermat_factor` refuses more than `MAX_FERMAT_ITERS` steps and `n <= 1`,
  splits an even `n` as 2 and `n / 2`, and otherwise steps `a` up from the
  ceiling of `sqrt(n)` until `a^2 - n` is a square `b^2`. It returns
  `a - b` and `a + b` unless one of them is 1.
- `wiener_attack` takes each convergent `k / d` of the continued fraction of
  `e / n`. It needs `(e d - 1) / k` to divide exactly into a candidate
  `phi` below `n + 1`, `s = n - phi + 1` to be at least 3, and `s^2 - 4n` to
  be a perfect square. It then encrypts 2 with `e` and decrypts it with `d`,
  and returns `d` only when 2 comes back.
- `hastad_broadcast` takes `e` from 1 to `MAX_HASTAD_E`, needs at least `e`
  pairs, uses the first `e`, refuses a zero modulus, and combines them with
  the CRT through `big_modinv`. The `e`-th root of the result must be exact.
  The command also refuses a list of more than `MAX_HASTAD_E` values while it
  parses it.
- `common_modulus_attack` finds `s` and `t` with `euclid::extended_gcd` on
  `BigInt` and needs `gcd(e1, e2) = 1`. A negative coefficient raises the
  inverse of its ciphertext modulo `n` to the opposite power.
- `pollard_p1` refuses a bound above `MAX_POLLARD_P1_BOUND` and `n <= 1`,
  splits an even `n` as 2 and `n / 2`, and takes `gcd(a - 1, n)` after every
  power, so it stops at the first `k` that reveals a factor. A GCD equal to
  `n` is an error that suggests a smaller bound.

```mermaid
flowchart TD
    start["auto_attack(n, e, c, B, fermat_iters)"] --> guard["n and e non-zero, n, e, and c at most MAX_RSA_BITS"]
    guard --> se{"c given, e from 2 to 32, exact e-th root of c"}
    se -- yes --> r1["Method small-e (e=N), m"]
    se -- no --> w{"wiener_attack finds d"}
    w -- yes --> r2["Method wiener, d, m when c is given"]
    w -- no --> f{"fermat_factor with min(fermat_iters, MAX_FERMAT_ITERS)"}
    f -- yes --> r3["Method fermat"]
    f -- no --> p1{"pollard_p1 with min(B, MAX_POLLARD_P1_BOUND)"}
    p1 -- yes --> r4["Method pollard-p1"]
    p1 -- no --> rho{"pollard_rho_biguint"}
    rho -- yes --> r5["Method pollard-rho"]
    rho -- no --> ecm{"ecm_biguint"}
    ecm -- yes --> r6["Method ecm"]
    ecm -- no --> fail["Error: All automatic RSA attacks failed"]
```

`auto_attack` returns the first attack that succeeds as an `RsaAutoResult`
with the name of the method and the values it found. It clamps the number of
Fermat steps and the p - 1 bound to their limits, where the subcommands
`factorize-n` and `pollard-p1` would refuse a larger value. After a
factoring attack, `finish_with_factors` computes `d` with `compute_d` and
decrypts `c` when both are there, and leaves `d` out when `e` has no inverse.

`rsa_dos.rs` calls the common modulus attack, Hastad, Pollard's p - 1,
Pollard's Rho, the elliptic curve method, Fermat, and Wiener with a zero
modulus and requires an error
rather than a panic, and calls `fermat_factor` with `n = 1`. It also pins
every limit of `rsa` at one past its value, and the acceptance of a
16384-bit modulus and of a 4933-digit argument.

## Elliptic curves

`ec` works on the curve `y^2 = x^3 + ax + b` modulo `p`. `ECPoint` is either
`Infinity` or `Affine` with `BigInt` coordinates, and it derives `Hash` so
that baby steps can be keys of a `HashMap`. `parse_point` reads `x,y`, or
`inf`, `infinity` in any case, or `O` for the point at infinity.
`parse_ec_int` allows a sign and counts the 4933 digits after it, and
`parse_ec_uint` reads scalars and orders without a sign. Coordinates are
reduced with `modp`, `((a % p) + p) % p`, so a negative input is valid.

`ec::run` refuses `p = 0` and checks every point it was given with
`validate_point_on_curve`, which bounds the bits of `a`, `b`, `p`, and the
coordinates and then requires the point to satisfy the equation.
`is_on_curve` answers `false` for `p = 0` instead of panicking, and
`point_add` refuses it with `Modulus p must be non-zero`, which
`ec_security_test.rs` pins. The code does not test `p` for primality. A
denominator that shares a factor with `p` has no inverse, and `point_add`
reports `Modular inverse does not exist`.

- `point_add` returns the other point when one is the point at infinity,
  returns the point at infinity for `P + (-P)` and for doubling a point with
  `y = 0`, and otherwise uses the slope `(3x^2 + a) / 2y` for doubling and
  `(y2 - y1) / (x2 - x1)` for two distinct points.
- `scalar_multiply` doubles and adds over the bits of `n` from the top, so
  the 16384-bit limit of `n` bounds it to 16384 doublings.
- `point_order` adds the point to itself until it reaches the point at
  infinity. It gives up past the Hasse bound `p + 1 + 2 isqrt(p)` and past
  `MAX_POINT_ORDER_ITERATIONS` additions, so a curve over a large field is
  refused instead of searched. `test_point_order_dos_large_p` in `ec_dos.rs`
  pins the refusal for `p = 1000000007`.

```mermaid
flowchart TD
    args["Generator P, target Q, order N"] --> fac["primes::factorize_biguint(N)"]
    fac --> each["Each prime power q^e of N"]
    each --> cof["P' = (N / q^e) P and Q' = (N / q^e) Q"]
    cof --> e1{"e is 1"}
    e1 -- yes --> bsgs["bsgs_ecdlp(P', Q', q)"]
    e1 -- no --> digits["solve_prime_power_ecdlp, one BSGS per base-q digit"]
    bsgs --> res["Residue modulo q^e"]
    digits --> res
    res --> crt["crt over every prime power"]
    crt --> out["n with Q = nP"]
```

`pohlig_hellman` solves `Q = nP` when the order of `P` is smooth. It factors
the order, and for each prime power `q^e` multiplies both points by
`N / q^e` so that they fall into the subgroup of order `q^e`. For `e = 1`
it runs baby-step giant-step on that subgroup. For a larger `e`,
`solve_prime_power_ecdlp` finds the base-`q` digits of the logarithm one at a
time with `g_base = q^(e - 1) P'`, a point of order `q`, and removes the part
found so far from the target before the next digit. `crt` combines the
residues and refuses moduli that are not pairwise coprime. The order is taken
as given, and nothing checks that `N P` is the point at infinity. An order of
0 or 1 has no factors and is refused as `Order must be > 1`.

`bsgs_ecdlp` uses `m = isqrt(order) + 1` steps and refuses an `m` above
`MAX_BSGS_ITERATIONS`, so the table of baby steps holds at most `1 << 22`
points. Pohlig-Hellman calls it with each prime `q`, so the limit applies to
the largest prime factor of the order, which must be below `2^44`.
`test_pohlig_hellman_dos_large_order` in `ec_dos.rs` pins the refusal of the
prime order `2^61 - 1`. It first hands the search to `curve::search`, and
runs its own loop only when that returns `None`. That loop keeps the baby
steps as `ECPoint` keys of a `HashMap`, adds `-mP`, which `negate_point`
builds as `(x, -y mod p)`, on each giant step, and answers
`(i m + j) mod order`.

### Baby steps on fixed limbs

`curve::search` runs the same search for an odd modulus above 1 and a
generator that is not the point at infinity, and answers 0 for a target at
infinity. `Field` holds the modulus as 64-bit limbs and multiplies in
Montgomery form with `R = 2^(64 n)` for `n` limbs, one pass over the limbs
of a factor with the reduction folded into each pass, into an output slice
that the caller owns, so a step allocates nothing. `add` and `sub` stay
below the modulus with one conditional subtraction or addition, `enter` and
`leave` convert from and to `BigUint`, and `invert` takes the inverse with
`euclid::extended_gcd` and returns `None` when there is none.

`Curve` keeps a point as Jacobian `(X, Y, Z)` with `x = X / Z^2` and
`y = Y / Z^3`, and `Z = 0` for the point at infinity. `add` adds an affine
point with eleven multiplications and no inversion, calls `double` when
both points are equal, and gives the point at infinity for opposite points.
`walk` takes up to `CHUNK`, 1024, steps from a start point, adding one
affine point each time, and then inverts every `Z` of the chunk with one
call of `invert` on their product. The key of a point is the low limb of
its affine `x` in Montgomery form.

```mermaid
flowchart TD
    start["search(P, Q, order, m)"] --> stride["-mP as an affine point"]
    stride --> baby["hc_par::map_init over the chunks of 0..m"]
    baby --> chunk["chunk c starts at (1024 c) P and walks by P"]
    chunk --> table["Table: key of jP to j, first j kept"]
    table --> giant["hc_par::find_map_any_init over the chunks of 0..m"]
    giant --> walk["chunk c starts at Q - (1024 c) mP and walks by -mP"]
    walk --> hit{"key in the table, or the point at infinity"}
    hit -- yes --> check["scalar_multiply(P, k) equals Q for k = i m + j or i m - j"]
    check -- yes --> out["k mod order"]
    check -- no --> walk
    hit -- no --> walk
```

The start of a chunk comes from `multiply`, a double and add over the bits
of the chunk offset, so the chunks are independent and run on the threads
of `hc-par`. `Table` is an open addressing table of 64-bit keys and 32-bit
values with linear probing, sized to stay under two thirds full, and it
keeps the first value of a key, so a generator of a small order cannot
grow a probe chain. Two points with the same `x` are equal or opposite, so
a hit names `i m + j` and `i m - j`, and `scalar_multiply` on `BigInt`
decides between them and rejects a key that two different `x` share. When
a `Z` of a chunk has no inverse, which needs a modulus that is not prime,
or when `mP` is the point at infinity, `search` returns `None` and the
loop of `bsgs_ecdlp` runs instead. The unit tests of `field.rs` compare
`mul`, `add`, and `sub` with `BigUint` for moduli of one to nine limbs, and
`ec_test.rs` recovers logarithms in a subgroup of prime order above `2^26`
of the curve `y^2 = x^3 + 3`, over a modulus of one limb and of two.

## Diffie-Hellman

`dh::compute_pubkey` returns `g^a mod p` and `dh::compute_shared_secret`
returns `B^a mod p`, both with `BigUint::modpow` after a check of `p = 0` and
of the bits of every operand.

`baby_step_giant_step` finds `x` with `g^x = target mod p` by
Pohlig-Hellman, so its cost follows the largest prime factor of the order
and not the order. It refuses `p = 0`, an order of 0, and an operand above
`MAX_DH_BITS`, factors the order with `primes::factorize_biguint`, and
refuses a factor `q` with `isqrt(q) + 1` above `MAX_BSGS_ITERATIONS`, so
every prime factor of the order must be below `2^44`. A part of the order
that the factorization leaves composite counts as one factor here.

```mermaid
flowchart TD
    start["baby_step_giant_step(g, target, p, order)"] --> fac["factorize_biguint(order)"]
    fac --> lim{"a factor q with isqrt(q) + 1 above 4194304"}
    lim -- yes --> big["Error: Order too large for BSGS algorithm"]
    lim -- no --> each["For q^e: base = g^(order / q^e), goal = target^(order / q^e)"]
    each --> depth["depth: the least t up to e with base^(q^t) = 1"]
    depth --> digit["For each of the depth digits: h = (goal base^-x)^(q^(depth - 1 - k))"]
    digit --> log{"limb_log, then map_log: d with gamma^d = h"}
    log -- none --> miss["Error: Discrete log not found"]
    log -- d --> acc["x = x + d q^k"]
    acc --> crt["ec::crt over the q^depth"]
    crt --> check{"g^x = target mod p"}
    check -- yes --> out["x"]
    check -- no --> miss
```

`depth` makes an order that is a multiple of the order of `g` work, since
the digits are taken only in the part of `q^e` that `base` reaches, and
`base^(q^e)` other than 1 is the not-found error. `gamma` is
`base^(q^(depth - 1))`, of order `q`, and each digit is a baby-step
giant-step of `m = isqrt(q) + 1` steps. `limb_log` runs it for an odd `p`
above 1 on the `Field` and the `Table` of
[Baby steps on fixed limbs](#baby-steps-on-fixed-limbs), with the low limb
of the Montgomery form as the key, and accepts a hit only when
`gamma^d = h` holds on `BigUint`. `map_log` runs it with `BigUint` keys in
a `HashMap`, for an even `p` and whenever `limb_log` finds nothing, so two
values that share a low limb cannot hide an answer. Both multiply by
`gamma^-m`, computed as `(gamma^(q - 1))^m`. The answers of the prime
powers are combined by `ec::crt`, and the result is returned only when
`g^x = target mod p`, which also rejects an order that `g` does not have.
Nothing checks that `p` is prime.

`test_dh_bsgs_dos` in `dh_dos.rs` pins an error for the order `2^64` with
`p = 29`, which is now the not-found error after 64 digits of two steps
each. `dh_test.rs` solves a logarithm modulo a 119-bit prime `p` whose
`p - 1` has only small factors, and one in a subgroup of a 40-bit prime
order.

## Regression tests

The tests under `crates/crypto/math/tests/` whose names end in `_dos.rs` or
`_security_test.rs`, and `rsa_zero_mod_fix.rs`, pin the guards of this page.

| File                         | What it pins                                                  |
| ---------------------------- | ------------------------------------------------------------- |
| `dh_dos.rs`                  | The discrete log gives an error for the order `2^64` and refuses a prime order of `2^61 - 1`; the bit and digit limits of `dh` |
| `ec_dos.rs`                  | `factorize_biguint` above `u128`; Pohlig-Hellman refuses a prime order of `2^61 - 1`; `point_order` refuses `p = 1000000007`; the bit and digit limits of `ec` |
| `ec_security_test.rs`        | `p = 0` gives `false` from `is_on_curve` and an error from `point_add` |
| `mathtools_security_test.rs` | `modpow` with `m = 0`, `LCM overflow`, even moduli for both Montgomery types |
| `primes_dos.rs`              | `factorize` of a 118-bit semiprime ends within 2 seconds |
| `rsa_compute_d_dos.rs`       | `compute_d` refuses `p = 0` and `q = 0`, and gives 2753 for 61, 53, 17 |
| `rsa_dos.rs`                 | Seven attacks refuse `n = 0`; the limits of `rsa` one past their value |
| `rsa_zero_mod_fix.rs`        | `big_modpow` refuses a zero modulus with `Modulus must be non-zero` |
