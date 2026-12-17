# Big integers

`hc-bigint`, in `crates/crypto/bigint`, holds `BigUint` and `BigInt`,
unsigned and signed integers of any size. The crate root exports them with
`ParseBigIntError` and `TryFromBigIntError`, and its seven modules are
private. The names of the types, the methods, and the errors follow
num-bigint, and so do the messages of its errors and panics and the rules by
which it reads text. The crate has no dependency and no `unsafe`. `hc-math`
computes its number theory, RSA, elliptic curves, and Diffie-Hellman on it,
as [number-theory.md](number-theory.md) describes, `base58` and `base62` of
`hc-encoding` convert their input with `from_bytes_be`, `to_radix_be`, and
`from_radix_be`, as [encodings.md](encodings.md) describes, and the ECDSA,
Ed25519, and RSA checks of `hc-tls-provider` reduce and exponentiate with it,
as [tls-provider.md](tls-provider.md) describes.

```mermaid
flowchart TD
    lib["lib: BigUint, BigInt, ParseBigIntError, TryFromBigIntError"] --> uint["uint: BigUint, Repr, Limbs"]
    lib --> int["int: BigInt"]
    lib --> radix["radix: from_str_radix, to_radix_le, Conversion"]
    uint --> limbs["limbs: add_into, mul_to, square_to, toom3, Reciprocal, Pair, knuth, shl"]
    int --> ops["ops: operators, div_rem_ref, burnikel_ziegler"]
    ops --> limbs
    monty["monty: modpow, Montgomery, Plain, power"] --> ops
    monty --> limbs
    roots["roots: pow, sqrt, nth_root, sqrt_near, root_near"] --> ops
    radix --> ops
    radix --> limbs
    math["hc-math"] --> lib
    encoding["hc-encoding base58, base62"] --> lib
    tls["hc-tls-provider ecdsa, ed25519, rsa"] --> lib
```

## Representation

`BigUint` holds a `Repr`. `Small([u64; 2])` holds every value below 2^128
as its low and high 64 bits, and `Large(Vec<u64>)` every larger value as
limbs of 64 bits from the lowest up, at least 3 of them and the top one not
zero. The two halves keep `Small` at the alignment of `u64`, so `Small` fits
beside the capacity of the `Vec` and a `BigUint` takes 24 bytes, the size of
a `Vec`. A key of a `HashMap` so takes no more room than one `Vec`. The
operations read a `Small` value as one `u128`. `from_vec` and `from_slice`,
through which the operations build their results, trim the zero limbs at the
top and turn a value of 2 limbs or fewer into `Small`, and `normalize` does
the same to a value that an operation shrank in place. Each value so has one
representation, and `PartialEq` and `Eq` are derived. `Hash` writes a
`Small` value as one `u128` and a `Large` value as its slice of limbs. `Ord`
compares two `Small` values as `u128`, puts every `Small` value below every
`Large` one, and compares two `Large` values by their length and then from
the top limb down.

`limbs` hands a value to the limb functions as a slice of `u64`, a `Small`
value as up to 2 limbs of an array on the stack, so the same code serves
both forms. An operation on two `Small` values stays in `u128`: addition
with `overflowing_add`, whose carry makes a third limb, subtraction with
`checked_sub`, multiplication in one product when both values are below 2^64
and from four products of two limbs otherwise, and division and remainder
with `/` and `%` of `u64` when both values are below 2^64 and of `u128`
otherwise.

`bits` counts up to the highest set bit, `bit` reads one bit, and
`trailing_zeros` returns `None` for zero. `from_bytes_be` and
`from_bytes_le` pack the bytes into limbs in groups of 8, and `to_bytes_be`
and `to_bytes_le` write the bytes without leading zeros, and one zero byte
for zero.

`BigInt` holds a `negative` flag and a `BigUint` magnitude. Its constructor
clears the flag of a zero magnitude, so zero is never negative and the
derived `PartialEq`, `Eq`, and `Hash` hold for `BigInt` too. `Ord` puts
every negative value below every other value and orders two negative values
by their magnitudes in reverse.

| Operation of `BigInt` | Sign and magnitude | Example |
| --- | --- | --- |
| `+` and `-` of different signs | The larger magnitude less the smaller, with the sign of the larger | `-7 + 2` is `-5` |
| `*` | The product of the magnitudes, negative when the signs differ | `-7 * 2` is `-14` |
| `/` | The quotient of the magnitudes, negative when the signs differ, so it truncates toward zero | `-7 / 2` is `-3` |
| `%` | The remainder of the magnitudes with the sign of the dividend | `-7 % 2` is `-1`, `7 % -2` is `1` |
| `>>` | The shifted magnitude, plus 1 when the value is negative and a set bit was shifted out, so it rounds toward negative infinity as `>>` of `i64` does | `-7 >> 1` is `-4` |
| `<<` | The shifted magnitude with the same sign | `-7 << 1` is `-14` |
| `pow` | The power of the magnitude, negative when the base is negative and the exponent odd | `(-2).pow(3)` is `-8` |

## Addition and subtraction

`limbs::add_into` adds a slice into a longer one with `carrying_add`, and
carries into the limbs above only while a carry is left. `sub_into` borrows
the same way with `borrowing_sub`. Below 8 limbs both walk one limb at a
time. From 8 limbs on they walk blocks of four limbs, and each block is read
one step before it is written back. A load and a store of the same limb so
never meet in one step, so the compiler keeps the limbs in registers instead
of adding into memory, which halves the time per limb. `+=` on a `Large`
value adds in place and pushes a limb of 1 for a final carry. A `Small` value
added to a `Large` one goes through `add_small`, which adds the low limb,
carries the high limb and the carry into the next limb, and stops at the
first limb that leaves no carry. `&a + &b` clones the longer operand and adds
the shorter into it, `&a - &b` clones `a` and subtracts in place, and `+` of
two owned values adds into the longer one. `-=` subtracts in place and
normalizes the result. A subtraction whose result would be negative panics
with `Cannot subtract b from a because b is larger than a.`

## Multiplication

`mul_ref` multiplies two `Small` values in `u128` as above and returns zero
for a zero operand. When both operands are the same reference, as in
`&x * &x`, it squares, and `pow`, the square steps of the plain `modpow`,
and the powers of the radix conversion square that way. `limbs::mul` with an
operand of one limb writes the product of the other operand and that limb
in one pass into a fresh vector, without clearing an output first. For two
different slices of which neither is longer than 4 limbs, it multiplies them
in an array of 8 limbs on the stack and copies the used limbs into a vector
of the exact length. For two different slices whose shorter has at most 32
limbs, it writes the row of the first limb of the shorter into a fresh
vector and pushes the carry of each later row, so no limb is cleared before
it is written. Every other product goes through `limbs::mul_to`.
`limbs::mul_to`
writes the product of two slices into an output of their joint length, and
squares when both are the same slice.

```mermaid
flowchart TD
    call["mul_to(out, a, b)"] --> same{"a and b are the same slice"}
    same -- yes --> sq["square_to"]
    same -- no --> short{"shorter operand at most 32 limbs"}
    short -- yes --> school["Schoolbook, one mac_row per limb of the shorter"]
    short -- no --> unbal{"twice the shorter at most the longer"}
    unbal -- yes --> chunks["Cut the longer into chunks of the length of the shorter, mul_to on each, add at its offset"]
    unbal -- no --> big{"shorter operand above 256 limbs"}
    big -- yes --> toom["Toom-3, split both into thirds of the longer"]
    big -- no --> kara["Karatsuba, split both at half the longer"]
    kara --> rec["mul_to on the low halves, the high halves, and the differences of the halves"]
    toom --> five["mul on the values at 0, 1, -1, -2, and infinity"]
    sq --> sqshort{"at most 32 limbs"}
    sqshort -- yes --> sqschool["Schoolbook squaring"]
    sqshort -- no --> sqbig{"above 256 limbs"}
    sqbig -- yes --> sqtoom["Toom-3 squaring, five squares"]
    sqbig -- no --> sqkara["Karatsuba squaring, three square_to calls"]
```

- The schoolbook product calls `mac_row` once for every limb of the shorter
  operand that is not zero. `mac_row` adds the product of a slice and one
  limb into the output with one `u128` for each limb.
- Schoolbook squaring computes each product of two different limbs once,
  doubles the sum with a shift of one bit, and adds the square of each limb
  on the diagonal, which takes about half of the limb products of the
  schoolbook product.
- Karatsuba splits both operands at half the length of the longer, computes
  the products of the low halves and of the high halves, and the product of
  the differences high less low of both operands, each with its sign. The
  middle part is the sum of the first two products less the product of the
  differences, or plus it when the signs differ, and it is added at the
  place of the split. Three products of half the length so replace four, and
  the differences, unlike sums, never grow by a limb. Karatsuba squaring does
  the same with three squares and needs no sign.
- Toom-3 splits both operands into three parts of a third of the length of
  the longer, evaluates each operand as a polynomial in those parts at 0, 1,
  −1, −2, and infinity, and multiplies the five pairs of values. Values that
  can be negative are kept as a sign and a magnitude. The interpolation
  sequence of Bodrato turns the five products into the five coefficients of
  the product with one exact division by 3, done with the reciprocal of 3,
  and two halvings, and each coefficient is added at its offset of a third.
  Five products of a third of the length so replace nine. Toom-3 squaring
  does the same with five squares.
- An operand at most half as long as the other is not split. The longer
  operand is cut into chunks as long as the shorter, each chunk is
  multiplied with the shorter operand through `mul_to`, and each product is
  added at the offset of its chunk.

`KARATSUBA`, 32 limbs, is the length of the shorter operand up to which the
schoolbook products run, and `TOOM3`, 256 limbs, the length above which
Toom-3 replaces Karatsuba.

## Division

```mermaid
flowchart TD
    call["a / b or a % b"] --> zero{"b is 0"}
    zero -- yes --> panic["panic: attempt to divide by zero"]
    zero -- no --> small{"a and b below 2^128"}
    small -- yes --> prim["/ and % of u64 when both are below 2^64, of u128 otherwise"]
    small -- no --> less{"a below b"}
    less -- yes --> trivial["Quotient 0, remainder a"]
    less -- no --> one{"b has one limb"}
    one -- yes --> recip["Reciprocal of b, one 2-by-1 step per limb of a"]
    one -- no --> two{"b has two limbs"}
    two -- yes --> pair["Pair of b, one 3-by-2 step per limb of a"]
    two -- no --> norm["Shift a and b until the top bit of b is set"]
    norm --> bz{"a above 128 limbs and b above 64"}
    bz -- yes --> burnikel["Burnikel-Ziegler, one block of the dividend at a time"]
    bz -- no --> knuth["Knuth's algorithm D"]
    burnikel -- "64 limbs or fewer" --> knuth
```

`%` alone keeps no quotient. A divisor of one limb goes to
`Reciprocal::rem` and a divisor of two limbs to `Pair::rem`, which keep only
the remainder, and a longer divisor runs Knuth's algorithm D without storing
the quotient. Burnikel-Ziegler computes its quotient and `%` drops it.

`/` alone goes through `div_ref`, which returns zero without a copy when `a`
is below `b`. With a divisor of three limbs or more and no Burnikel-Ziegler,
it runs Knuth's algorithm D and drops the remainder without shifting it
back. Divisors of one or two limbs and Burnikel-Ziegler go through
`div_rem_ref` and drop the remainder.

`Reciprocal::new` shifts the divisor until its top bit is set and keeps
v = ⌊(2^128 − 1) / d⌋ − 2^64, the reciprocal of the 2-by-1 division of
Möller and Granlund. `divide` finds the quotient of a two-limb number by the
divisor from one product of two limbs into a `u128` and one wrapping
product. Its first correction is a mask, so it takes no branch, and the
second, which is rare, is a branch. `div_rem_in_place` walks the limbs from
the top, shifts each one on the fly, so the dividend needs no shifted copy,
and writes the quotient over it. The digit loop of the radix conversion and
the plain path of `modpow` use the same reciprocal.

`Pair` divides by a divisor of two limbs in the same way. `Pair::new` shifts
the divisor until its top bit is set and computes the reciprocal of the
3-by-2 division of Möller and Granlund from the reciprocal of the top limb.
Each step finds one limb of the quotient of a three-limb number by the
divisor from two products into `u128` values and at most two corrections,
and leaves a two-limb remainder for the next step.

`limbs::knuth` is Knuth's algorithm D on a divisor whose top bit is set. It
estimates each limb of the quotient from the top two limbs of the remainder
with the reciprocal of the top limb of the divisor, lowers the estimate while
the next limb of the divisor shows it too large, multiplies and subtracts the
divisor in one pass, and adds the divisor back when the subtraction borrows.
The remainder is shifted back by the count of the normalization.

`burnikel_ziegler` takes over when the shifted dividend has more than 128
limbs and the divisor more than 64. Its level is the length of the divisor
rounded up to a multiple of a power of two that leaves at most 64 limbs for
each half of the recursion, and it shifts the dividend and the divisor left
so that the divisor fills the level. It then walks the dividend from the
top one block of the level at a time. The top block becomes the first
remainder when it is below the divisor, and each later block is divided
together with the remainder before it by `two_by_one`, which writes one
block of the quotient. The work so grows with the length of the dividend
times the cost of one division of two levels by one, and the last remainder
is shifted back.

`two_by_one` divides a number of two levels by a divisor of one level, after
it shifts both so that the divisor fills its level, with two calls of
`three_by_two`, each on three parts of half a level. `three_by_two`
estimates the quotient from the top two parts and the top half of the
divisor through `two_by_one` on the half level, or takes the largest
quotient of half a level when the top part is not below the top half of the
divisor. It subtracts the product of the estimate and the low half of the
divisor and corrects the estimate at most twice. At a level of 64 limbs
`two_by_one` divides with `div_rem_ref`, which runs Knuth's algorithm D on
at most 128 limbs. The work of a long division so goes into products of
half the length, which run on Karatsuba above 32 limbs.

## Modular exponentiation

```mermaid
flowchart TD
    call["base.modpow(exponent, m)"] --> zero{"m is 0"}
    zero -- yes --> panic["panic: attempt to calculate with zero modulus!"]
    zero -- no --> one{"m is 1"}
    one -- yes --> r0["0"]
    one -- no --> e0{"exponent is 0"}
    e0 -- yes --> r1["1"]
    e0 -- no --> reduce["base mod m when the base is not below m"]
    reduce --> trivial{"base is 0 or 1"}
    trivial -- yes --> rb["The base"]
    trivial -- no --> odd{"m odd"}
    odd -- yes --> monty["Montgomery: square_to or mul_to into 2n limbs, then REDC"]
    odd -- no --> plain["Plain: mul_ref, then the reciprocal of a one-limb m or % m"]
    monty --> window["power: left-to-right sliding window"]
    plain --> window
```

An odd modulus of n limbs takes Montgomery form with R = 2^(64n).
`Montgomery::new` finds −m⁻¹ mod 2^64 from m₀, the low limb of the modulus,
with five Newton steps x = x(2 − m₀x) from x = m₀, each of which doubles the
count of correct low bits, and `montgomery` computes R² mod m as
2^(128n) mod m.
The base enters Montgomery form through one Montgomery product with R² mod m.
Each square and each product writes the whole product of two values of n
limbs into `wide`, a buffer of 2n + 1 limbs that the field owns and reuses
for every step, through `square_to` for a square and `mul_to` for a product.
`reduce` then runs REDC one limb at a time: it multiplies the lowest
remaining limb by −m⁻¹ and adds that multiple of the modulus at its place
with `mac_row`, which clears the limb. The carry of the row goes into the
limb just above the row together with the one bit that the row before left
over, and the bit that this addition leaves over waits for the next row, so
no row carries further up. After n limbs the upper half and the last bit
hold the result below 2m, and a subtraction of the modulus, when the result
is not below it, brings it below m. The last step is a REDC of the
result alone, which leaves Montgomery form.

An even modulus runs the same window over `Plain`, which multiplies with
`mul_ref` and reduces each product with the reciprocal of a one-limb modulus
or with `%` of a longer one.

`power` raises to the exponent with a left-to-right sliding window.
`window_bits` picks its width from the bit length of the exponent, and the
table holds the odd powers of the base from the first to the
(2^width − 1)th, each the one before times the square of the base.

| Bits of the exponent | Width | Odd powers in the table |
| --- | --- | --- |
| 1 to 23 | 1 | 1 |
| 24 to 79 | 3 | 4 |
| 80 to 239 | 4 | 8 |
| 240 to 671 | 5 | 16 |
| 672 or more | 6 | 32 |

`power` reads the exponent from its top bit. A zero bit costs one square. At
a set bit, `window_at` takes up to the width of bits down from it and moves
the low end of the window up to the lowest set bit inside it, so the value
of the window is odd. `power` squares once for each bit of the window and
multiplies by the entry of that odd value. The first window sets the
accumulator to its entry without a square.

## Roots

`pow` squares the base for each low zero bit of the exponent, then squares
it for each higher bit and multiplies it into the result for each set bit.
`pow(0)` is 1 for every base, zero among them.

`sqrt` of a value below 2^128 is `u128::isqrt`. For a larger value of b
bits, `sqrt_near` shifts the value right by an even count 2k, where
k = ((b − 1) / 2 − 4) / 2, so about half of the bits of the root remain
below the shift. It takes `sqrt_near` of that shorter number, shifts the
result left by k, and takes one Newton step s = (x / s + s) / 2 from there.
The guess of the shorter number is off by at most one at its own scale, so
the step leaves the floor of the root or one above it, and `sqrt` subtracts
1 when the square of the result exceeds the value. Each level of the
recursion halves the length, so the work is about that of one division of
the full length.

`nth_root(n)` panics with `root degree n must be at least 1` for n = 0. It
returns the value itself for n = 1 and for the values 0 and 1, calls `sqrt`
for n = 2, and returns 1 for a value of n bits or fewer. A value below 2^128
goes to `small_root`, which takes e^(ln x / n) in `f64` and steps it up or
down with `checked_pow` until rⁿ ≤ x < (r + 1)ⁿ. For a larger value,
`root_near` takes b as the bit length less 1 divided by n, about the bits
of the root. When b is at most 48, `float_root` estimates the root from the
top 64 bits of the value and `fixpoint` runs Newton's iteration
s = ((n − 1)s + x / sⁿ⁻¹) / n, first while a step raises the estimate, with
the estimate capped at 2^(b + 2), and then while a step lowers it, which
leaves the floor of the root. When b is above 48, `root_near` shifts the
value right by n·k bits, where k = (b − c) / 2 and c is the bit length of n
plus 3, takes `root_near` of that shorter number, shifts the result left by
k, and takes one Newton step. `nth_root` subtracts 1 when the nth power of
the result exceeds the value. `cbrt` is `nth_root(3)`.

## Radix conversion

```mermaid
flowchart TD
    to["to_radix_le, to_radix_be, to_str_radix"] --> zero{"value is 0"}
    zero -- yes --> d0["One digit 0"]
    zero -- no --> pow2{"radix a power of two"}
    pow2 -- yes --> bitwise["to_bitwise_le, log2 of the radix bits per digit"]
    pow2 -- no --> size{"at most 16 limbs"}
    size -- yes --> direct["direct: divide by B with its reciprocal, digits of each remainder, digits of the last limb"]
    size -- no --> split["split: divide by the largest B^(2^i) of about half the length"]
    split -- "high and low part" --> size
```

A radix that is a power of two takes its bits straight from the limbs:
`to_bitwise_le` reads log2 of the radix bits for each digit, and
`from_bitwise_le` ORs the bits of each digit into place.

Any other radix goes through `Conversion`, which keeps B, the largest power
of the radix that fits a `u64`, and the count of digits it stands for, such
as 10^19 and 19 digits for the radix 10, and the reciprocal of B. `direct`
copies a value of 16 limbs or fewer to an array on the stack, divides it by
B in place while more than one limb is left, and writes the digits of each
remainder, least significant first. The last limb is written digit by digit
until it is zero, so the top of the number carries no padding of zeros. The
radix is a constant generic for 10, 36, 58, and 62 and a value for any other
radix. For the constant radixes the digits of a remainder are written in
two halves, the remainder modulo the radix to the power of half the digits
and the quotient, so two chains of divisions by a constant run side by
side, and each chain takes two digits from one division by the square of
the radix. A longer value first gets the powers B, B², B⁴, and on, each the
square of the one before, until a power has more than half the limbs of the
value. `split` divides by the largest power of about half the length of the
value, writes the low part padded with zeros to exactly the digits of that
power, and then the high part, both through `split` again. The zero digits
at the top are dropped at the end.

`from_str_radix` panics with `The radix must be within 2...36` for any other
radix. It strips one leading `+`, refuses an empty string with
`cannot parse integer from empty string`, refuses a leading `_` and every
character other than a digit, a letter of either case, and `_` with
`invalid digit found in string`, skips `_`, and refuses a digit not below the
radix. `parse_digits_be` groups the digits into chunks of the digits of B,
the first chunk taking what is left over, so each chunk is a `u64` below B.
`combine` joins 600 chunks or fewer by Horner's rule on the limbs, x·B + c for
each chunk. More chunks are split so that the low part holds 2^i of them, the
largest power of two below their count, and joined as high·B^(2^i) + low,
with the powers built by squaring as above.

`from_radix_be` and `from_radix_le` take digit values instead of text, panic
with `The radix must be within 2...256` for a radix outside 2 to 256, return
`None` for a digit not below the radix, take any byte for the radix 256, and
read an empty slice as zero. `to_radix_le` and `to_radix_be` carry the same
check of the radix, except that zero gives one digit 0 for any radix, as in
num-bigint, and `to_str_radix` the check of 2 to 36, and it writes
lowercase letters.

## Conversions and errors

| Item | Behavior |
| --- | --- |
| `From` | `BigUint` from `u8` to `u128` and `usize`, and `BigInt` from every primitive integer and from `BigUint` |
| `TryFrom` | Every primitive integer from `BigUint` and from `BigInt`, by value and by reference, and `BigUint` from `BigInt`, with `TryFromBigIntError` when the value does not fit |
| `to_bigint`, `to_biguint` | `to_bigint` of `BigUint` returns the `BigInt` itself, and `to_biguint` of `BigInt` returns `None` for a negative value |
| `magnitude`, `is_negative` | The `BigUint` and the sign of a `BigInt` |
| `parse_bytes` | `from_str_radix` on bytes that are UTF-8, and `None` for any error |
| `FromStr`, `Display`, `Debug` | Decimal text, with a minus sign for a negative `BigInt` |
| `LowerHex`, `UpperHex` | Both types, with `0x` under the `#` flag |
| `Octal`, `Binary` | `BigUint` only, with `0o` and `0b` under the `#` flag |
| Operators | `+`, `-`, `*`, `/`, `%`, and their assignments on owned and borrowed values and on the primitive integers, `<<` and `>>` by `u8`, `u16`, `u32`, `u64`, `usize`, and `i32`, `Neg` of `BigInt`, and `Sum` and `Product` |

The crate exports no trait, so a caller uses the constants `ZERO` and `ONE`
and the inherent methods, such as `is_zero`, `pow`, `modpow`, `sqrt`,
`cbrt`, `nth_root`, `bits`, `bit`, and `trailing_zeros`.

`ParseBigIntError` prints `cannot parse integer from empty string` or
`invalid digit found in string`, and `TryFromBigIntError` prints
`out of range conversion regarding big integer attempted`.

| Panic | Message |
| --- | --- |
| `/` or `%` by zero | `attempt to divide by zero` |
| A subtraction of `BigUint` below zero | `Cannot subtract b from a because b is larger than a.` |
| `modpow` with a modulus of 0 | `attempt to calculate with zero modulus!` |
| `nth_root(0)` | `root degree n must be at least 1` |
| `from_str_radix` or `to_str_radix` with a radix outside 2 to 36 | `The radix must be within 2...36` |
| `from_radix_be`, `from_radix_le`, `to_radix_le`, or `to_radix_be` with a radix outside 2 to 256 | `The radix must be within 2...256` |
| A shift by a negative `i32` | `attempt to shift by a negative amount` |

## Tests

`crates/crypto/bigint/tests` holds one file for each module that defines
public items, and the operators of `ops_test.rs` reach the limb functions of
`limbs`. The large operands come from a xorshift generator with fixed seeds,
and a test pins a large result by its bit length and the FNV-1a hash of its
big-endian bytes.

| File | Checks |
| --- | --- |
| `uint_test.rs` | The constants, the conversions from and to every primitive width with their refusals, the bytes in both orders across limb boundaries, `bits`, `bit`, `trailing_zeros`, the ordering, and equal values built in different ways that are equal and hash the same |
| `int_test.rs` | The signs of conversions, text, and results, division and remainder of every pair of signs for small and large values, zero without a sign, the conversions to the primitive integers at their bounds, the operator forms, the ordering, and the hashes of equal values |
| `ops_test.rs` | Carries and borrows across limbs, also in place, products and squares of 40 and 300 limbs and of 300 by 40 limbs, quotients by divisors of 1, 2, 3, 5, and 100 limbs, a one-limb value divided by a two-limb value, the corrections of the quotient estimate, the panics on zero and below zero, the shifts, and the operator forms with primitives |
| `monty_test.rs` | `modpow` with odd moduli of 1 to 64 limbs and even moduli of 1 to 32 limbs, an even modulus of two limbs whose powers stay below one limb, the special cases of the diagram above, RSA encryption, decryption, and signatures with a 2048-bit modulus, and Fermat's little theorem for 2^127 − 1, 2^521 − 1, and a 1024-bit prime |
| `roots_test.rs` | The floor of square, cube, fifth, and nth roots of small values, perfect powers, and values next to them up to 4096 bits, the panic of degree 0, and `pow` |
| `radix_test.rs` | Decimal text of 600, 2000, and 12000 digits, `from_str_radix` and `to_str_radix` in every radix with their refusals, the digits of the radixes 2, 10, 58, 62, and 256, the zero digit of zero in any radix, and the round trip of `from_radix_be` and `to_radix_be` |
