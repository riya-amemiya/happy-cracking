# Advanced crypto

`ec` adds and multiplies points of an elliptic curve over a prime field, finds the order of a point, and solves the discrete logarithm of a curve with a smooth order. `dh` computes Diffie-Hellman keys and solves small discrete logarithms modulo a prime. [Number theory](../architecture/number-theory.md) explains how they work.

```sh
happy-cracking ec add POINT1 POINT2 --a A --b B --p P
happy-cracking ec multiply POINT --n N --a A --b B --p P
happy-cracking ec order POINT --a A --b B --p P
happy-cracking ec pohlig-hellman GENERATOR TARGET --a A --b B --p P --order ORDER
happy-cracking dh pubkey --g G --p P --a A
happy-cracking dh shared-secret --public-key KEY --p P --a A
happy-cracking dh dlog --g G --p P --target T --order ORDER
```

Every command prints its result on standard output. An error prints `Error:` and its message on standard error, followed by a `Caused by:` section when the message wraps a lower error, such as the parse error under `Invalid number for p`, and the command exits with a failure status.

Every number is a decimal integer. White space around it is ignored, and it may have at most 4933 digits, which is the length of the largest 16384-bit number, after its sign. Every value that an operation uses may have at most 16384 bits. A longer argument or a larger value is refused with `NAME exceeds the maximum allowed size of 16384 bits to prevent Denial of Service`, where `NAME` names the value, and text that is not a number with `Invalid number for NAME`.

## ec

`ec` works on the curve `y^2 = x^3 + Ax + B` modulo `P`, given by `--a`, `--b`, and `--p`. `A` and `B` and the coordinates of a point may be negative, and are taken modulo `P`. A point is written `x,y`, and the point at infinity as `inf`, `infinity` in any case, or `O`. A result is printed as `(x, y)` or as `inf`. Coordinates that the command computes are reduced to the range from 0 to `P - 1`, and a result that is one of the given points, such as `POINT1` when `POINT2` is `inf` or `POINT` when `N` is 1, keeps its coordinates as they were given.

Every subcommand checks each point it is given against the curve before it computes anything.

- A `P` of 0 is refused with `Modulus p must be non-zero`.
- A point that is not two numbers separated by a comma, or `inf`, is refused with `Point must be 'x,y' or 'inf', got 'TEXT'`.
- A point that is not on the curve is refused with `Point (x, y) is not on the curve y^2 = x^3 + Ax + B (mod P)`.
- `P` is not checked to be prime. When a slope needs the inverse of a number that shares a factor with `P`, the command reports `Modular inverse does not exist`.

`ec add POINT1 POINT2 --a A --b B --p P` prints `POINT1 + POINT2`. The sum of a point and its negative is `inf`.

`ec multiply POINT --n N --a A --b B --p P` prints `N` times `POINT`. `N` is not negative, and `N` of 0 gives `inf`.

`ec order POINT --a A --b B --p P` prints the smallest `n` above 0 for which `n` times `POINT` is `inf`, and `1` for `inf`. It finds `n` by adding `POINT` to itself, and gives up past the Hasse bound `P + 1 + 2 sqrt(P)`, with the square root rounded down, or once it has made more than 4194304 additions, with `Could not find point order within Hasse bound` or `Point order calculation limit exceeded (limit: 4194304)`.

`ec pohlig-hellman GENERATOR TARGET --a A --b B --p P --order ORDER` prints `n` with `TARGET = n GENERATOR`, where `ORDER` is the order of `GENERATOR`, which `ec order` finds for a small curve. The command factors `ORDER`, solves the logarithm in the subgroup of each prime power with baby-step giant-step, and combines the results with the Chinese remainder theorem. The help of the subcommand names the case it is for, a curve with a smooth order, in which every prime factor of `ORDER` is small. `ORDER` is taken as given and is not checked.

- An `ORDER` of 0 or 1 is refused with `Order must be > 1`.
- A prime factor `q` of `ORDER` with `sqrt(q) + 1` above 4194304, which is every prime of `2^44` or more, is refused with `Order too large for BSGS algorithm (limit: sqrt(order) <= 4194304)`.
- When a subgroup holds no solution, for example because `TARGET` is not a multiple of `GENERATOR`, the command reports `BSGS failed to find discrete log`.

```sh
happy-cracking ec add "1,2" "3,4" --a 1 --b 1 --p 17
happy-cracking ec multiply "1,2" --n 5 --a 1 --b 1 --p 17
happy-cracking ec order "2,4" --a 1 --b 6 --p 11
happy-cracking ec pohlig-hellman "2,4" "5,9" --a 1 --b 6 --p 11 --order 13
```

The points of the first two examples are not on the curve `y^2 = x^3 + x + 1` modulo 17, so both commands report `Point (1, 2) is not on the curve y^2 = x^3 + 1x + 1 (mod 17)`. The curve `y^2 = x^3 + x + 6` modulo 11 has 13 points, so `ec order` prints `13` for `(2, 4)`. `(5, 9)` is twice `(2, 4)`, so `ec pohlig-hellman` prints `2`.

## dh

`dh pubkey --g G --p P --a A` prints the public key `G^A mod P` for the private key `A`.

`dh shared-secret --public-key KEY --p P --a A` prints the shared secret `KEY^A mod P` from the public key of the other party and the private key `A`.

`dh dlog --g G --p P --target T --order ORDER` finds `x` with `G^x = T mod P` and prints it. It factors `ORDER` and solves the logarithm for each prime factor by baby-step giant-step, the Pohlig-Hellman method, so a `P` whose `P - 1` has only small prime factors is solved quickly whatever the size of `P`. `ORDER` is the order of `G` or a multiple of it, such as `P - 1` for a prime `P`, so it has to satisfy `G^ORDER = 1 mod P`. `x` is below the order of `G`. `P` is not checked to be prime.

- A `P` of 0 is refused with `Modulus p must be non-zero` by every subcommand.
- An `ORDER` of 0 is refused with `Order must be non-zero`, and an `ORDER` with a prime factor `q` whose `sqrt(q) + 1` is above 4194304, which is every prime factor of `2^44` or more, with `Order too large for BSGS algorithm (limit: sqrt(order) <= 4194304)`.
- When no `x` is found, or `G^ORDER` is not 1, the command reports `Discrete log not found (target may not be in the group generated by g)`.

```sh
happy-cracking dh pubkey --g 2 --p 23 --a 6
happy-cracking dh shared-secret --public-key 8 --p 23 --a 15
happy-cracking dh dlog --g 2 --p 23 --target 18 --order 22
```

`dh pubkey` prints `18`, `dh shared-secret` prints `2`, and `dh dlog` prints `6`, which is the private key of the first example.
