# URL parser

`hc-url`, in `crates/search/url`, parses a URL as the URL Standard of WHATWG
describes, resolves a relative reference against a base, and keeps the URL
in its serialized form. Its only dependency is `hc-ucd`, which holds the
IDNA mapping, the bidi classes, the joining types, and Normalization Form C,
as [unicode-data.md](unicode-data.md) describes. The crate has no `unsafe`.
`httpload` of `hc-net` parses its target and its redirects with the crate,
as [network.md](network.md) describes, and `hc-internal` re-exports it as
`hc_internal::url`.

```mermaid
flowchart TD
    lib["lib: Url, Host, ParseError"] --> parse["parse: parse, resolve, Draft"]
    parse --> host["host: domain, opaque host, IPv4, IPv6"]
    parse --> encode["encode: percent-encode sets, decode"]
    host --> idna["idna: to_ascii"]
    host --> encode
    idna --> punycode["punycode: encode, decode"]
    idna --> ucd["hc-ucd: idna, nfc, is_nfc, bidi_class, joining_type, is_virama"]
    net["hc-net httpload"] --> lib
    internal["hc-internal::url"] --> lib
```

## Url

A `Url` owns the serialized URL as one `String` and the offsets of its
components as `u32`, so an accessor returns a slice of that string and
allocates nothing. `Url::parse` and `Url::join` refuse a URL whose text is
longer than `u32::MAX` bytes with `ParseError::Overflow`.

| Field            | Position in the text                                           |
| ---------------- | -------------------------------------------------------------- |
| `scheme_end`     | The colon after the scheme                                     |
| `username_end`   | The end of the username                                        |
| `host_start`     | The first byte of the host                                     |
| `host_end`       | The end of the host                                            |
| `path_start`     | The first byte of the path                                     |
| `query_start`    | The question mark, when the URL has a query                    |
| `fragment_start` | The number sign, when the URL has a fragment                   |

`host` holds the kind of the host as `HostKind`: none, a domain, or the
parsed `Ipv4Addr` or `Ipv6Addr`, which `Url::host` returns as a `Host`
without parsing the text again. `port` holds the port as a number, and is
`None` for the default port of the scheme. `port_or_known_default` falls
back to 80 for `http` and `ws`, 443 for `https` and `wss`, and 21 for
`ftp`.

`set_username` and `set_password` replace the credentials in the text with
`String::replace_range` and move the offsets after them by the change of
length. Both return `false` and change nothing for a URL without a host,
with an empty host, or with the scheme `file`.

## Parsing

`parse::parse` trims the leading and trailing bytes up to the space, and
copies the input without its tabs and line breaks only when it holds one.
`resolve` then looks for a scheme and picks the state the rest starts in.

```mermaid
flowchart TD
    input["trimmed input"] --> scheme{"starts with a scheme"}
    scheme -- no --> base{"base"}
    base -- none --> without["RelativeUrlWithoutBase"]
    base -- "opaque path" --> onlyfragment["a fragment, or RelativeUrlWithCannotBeABaseBase"]
    base -- "file" --> file["file"]
    base -- other --> relative["relative"]
    scheme -- "file" --> file
    scheme -- "http, https, ws, wss, ftp" --> slashes{"fewer than 2 slashes and the scheme of the base"}
    slashes -- yes --> relative
    slashes -- no --> authority["Draft::authority"]
    scheme -- other --> rest{"rest starts with"}
    rest -- "//" --> authority
    rest -- "/" --> path["Draft::path"]
    rest -- other --> opaque["Draft::opaque"]
    authority --> path
    relative --> path
    file --> path
    path --> tail["Draft::tail: query and fragment"]
    opaque --> tail
```

A `Draft` holds the text that is being written and the offsets found so
far. `Draft::new` starts one from a scheme, and `Draft::copy` from the part
of a base that a relative reference keeps. The steps append to that text,
so a URL is built in one `String`.

- `Draft::path` writes one segment at a time. A `..` segment, also written
  as `%2e%2e` in either case, truncates the text at the last slash of the
  path through `shorten`, and a `.` segment writes nothing. Under the scheme
  `file`, `shorten` keeps a path that is only a drive letter, and a first
  segment such as `C|` is written as `C:`.
- `Draft::seal` inserts `/.` before a path that starts with `//` when the
  URL has no authority, so that the path is not read as a host when the
  text is parsed again.

`relative` resolves a reference without a scheme. Under a special scheme a
backslash counts as a slash, and two or more slashes start a new authority
after any further slashes. Under another scheme only `//` starts an
authority and a backslash is a character of the path. `file` follows the
rules of the file scheme: the host `localhost` is dropped, a drive letter
in the place of the host starts the path, and a reference that starts with
one slash keeps the drive letter of the base.

`Draft::authority` splits the credentials at the last `@`, the password at
the first colon of the credentials, and the port at the first colon of the
rest outside brackets. An empty host is refused under a special scheme, and
under another scheme when credentials or a port come with it. The port is a
decimal number below 65536, and the default port of the scheme is not
written.

## Hosts

`host::parse` reads a host in brackets as an IPv6 address. Under a special
scheme the host is a domain, and under another scheme an opaque host, which
is refused for a forbidden host code point and percent-encoded with the
set `CONTROLS`.

`domain` percent-decodes the host, which borrows the input when it holds
no percent sign, and hands it to `idna::to_ascii`. It refuses a result with
a forbidden domain code point and an empty result. When the last label of
the result is a number, the host is an IPv4 address: `ipv4` reads one to
four parts in decimal, in octal after `0`, or in hexadecimal after `0x`,
lets the last part fill the bytes that the missing parts leave, and drops
one trailing dot.

`ipv6` reads up to eight pieces of four hexadecimal digits, one `::`, and
an IPv4 address in the last two pieces. `push_ipv6` writes the address in
lowercase and compresses the first longest run of two or more zero pieces.

## International domain names

`idna::to_ascii` appends the ASCII form of a domain to the text of the
draft and returns `false` for a domain that UTS #46 refuses. It processes
the domain without the transitional mapping, checks the bidi rule and the
joiners, and does not check hyphens, the length of labels, or the STD3
rules, so `-a-.com`, `a_b.com`, and `a..b` are hosts.

| Input                                   | Work                                                                 |
| --------------------------------------- | -------------------------------------------------------------------- |
| ASCII without a label that starts with `xn--` | Appended and lowercased in place                               |
| ASCII with such a label                 | Each such label is decoded and checked, and the bidi rule is checked when a decoded label reads right to left |
| Anything else                           | `process`                                                            |

`process` maps the domain with `hc_ucd::idna`, which borrows the input when
no code point is mapped or ignored, and normalizes it with `hc_ucd::nfc`
only when `hc_ucd::is_nfc` is false. It then walks the labels. A label
that starts with `xn--` is decoded, checked, and written as it is. An ASCII
label is copied. Any other label is checked by `valid` and written as
`xn--` and its Punycode.

`valid` refuses a label that starts with a combining mark, a code point
whose status is not `Valid` or `Deviation`, a zero width non-joiner that
follows no virama and does not stand between a left-joining and a
right-joining letter, and a zero width joiner that follows no virama.
`decoded` also refuses a Punycode label that decodes to ASCII, to text
that starts with `xn--`, or to text outside Normalization Form C.

When a label holds a code point of the classes `R`, `AL`, or `AN`,
`ordered` checks every label of the domain against the bidi rule of RFC
5893. `Classes::of` folds a label into the set of the bidi classes it
holds as a bit mask, its first class, and its last class that is not
`NSM`, and `Classes::ordered` tests them with the masks `IN_RIGHT`,
`IN_LEFT`, `END_RIGHT`, `END_LEFT`, and `BOTH_NUMBERS`.

Three checks answer without a table read for most code points.

- `class` returns the bidi class of the ASCII lowercase letters, the
  digits, the hyphen, and the Hebrew and Arabic letter ranges from a
  `match`, and reads `hc_ucd::bidi_class` for the rest.
- `may_read_right_to_left` is a range test that holds every code point of
  the classes `R`, `AL`, and `AN`, so a code point outside the ranges needs
  no bidi class.
- `mark` returns `false` below `U+0300`, the first combining mark.

`class_returns_the_bidi_class_of_every_code_point`,
`may_read_right_to_left_is_true_for_every_code_point_of_the_classes_r_al_and_an`,
and `mark_is_true_for_the_code_points_whose_general_category_is_a_mark`
compare the three with the tables of `hc-ucd` on every code point.

## Punycode

`punycode` implements RFC 3492. `encode` decodes the label once into an
array of code points, on the stack for a label of at most 64 bytes, and
runs its rounds over that array. It returns `None` when a delta passes
`u32`.

`decode` reads the deltas into a list of insertions, each with its
position and its code point, and refuses a byte that is no digit, a number
that ends early or passes `u32`, a basic part outside ASCII, and a code
point past `U+10FFFF`. `place` builds the label from the list. A label of
at most 64 code points is built in an array on the stack with
`copy_within`. A longer label takes its positions from a Fenwick tree in
reverse order, so the work grows with the length times its logarithm and
not with its square.

## Percent-encoding

A `Set` is a table of 256 `bool`, built by `const fn`, that tells for each
byte whether it is percent-encoded. `push` copies the runs of bytes that
stay and writes the others as `%` and two uppercase hexadecimal digits.

| Set             | Encoded besides the controls and the bytes past `0x7E`   | Used for                          |
| --------------- | -------------------------------------------------------- | --------------------------------- |
| `CONTROLS`      |                                                          | Opaque paths and opaque hosts     |
| `FRAGMENT`      | Space, `"`, `<`, `>`, and the backtick                    | Fragments                         |
| `QUERY`         | Space, `"`, `#`, `<`, and `>`                             | Queries under other schemes       |
| `SPECIAL_QUERY` | The bytes of `QUERY` and `'`                              | Queries under special schemes     |
| `PATH`          | The bytes of `QUERY`, `?`, `^`, the backtick, `{`, and `}` | Path segments                     |
| `USERINFO`      | The bytes of `PATH`, `/`, `:`, `;`, `=`, `@`, `[`, `\`, `]`, and the vertical bar | Usernames and passwords |

`Draft::opaque` also writes the space that ends an opaque path before a
query or a fragment as `%20`. `decode` turns each `%` with two hexadecimal
digits into its byte, keeps any other `%`, and borrows input without one.

## Tests

`src/tests.rs` parses and joins URLs through `Url::parse` and `Url::join`
and compares the serialized text, the components, and the `ParseError`. It
calls `idna::to_ascii`, `punycode::encode`, `punycode::decode`, and
`encode::decode` directly for the cases that a URL does not reach, among
them the sample strings of RFC 3492, labels around 64 code points, and a
label whose delta overflows.
