# Character encodings

`hc-charset` in `crates/search/charset` decodes text in other encodings to
UTF-8 for `hrg`, and `hc-internal` re-exports it as `hc_internal::encoding`.
The crate has no dependencies. It does not guess an encoding from the content
of a file: it takes the encoding from a byte order mark at the start of the
input or from a label that the caller passes. [hgrep](hgrep.md) describes the
options that choose the encoding, and
[the searcher and the printer](searcher-and-printer.md) describe where the
decoded bytes go.

| Item | Use |
| --- | --- |
| `Encoding` | One of 40 statics such as `UTF_8`, `SHIFT_JIS`, or `WINDOWS_1252`, found with `for_label`, `for_label_no_replacement`, or `for_bom` |
| `Decoder` | A streaming decoder from `Encoding::new_decoder_without_bom_handling`, driven with `decode_to_utf8` |
| `CoderResult` | `InputEmpty` when the decoder took all of its input, `OutputFull` when it needs more room |
| `DecodeOptions` | `encoding`, the encoding of the caller, and `bom_sniffing`, on by default |
| `decode_all` | Decodes a whole buffer and returns `Cow::Borrowed` when the bytes need no change |
| `DecodeReader` | A `Read` adapter that decodes the bytes of another reader |

## Where hrg decodes

`HiArgs` in `crates/app/hrg/src/hiargs.rs` reads the encoding option. Auto
selects no encoding with BOM sniffing on, `none` turns both off, and a label
goes through `Encoding::for_label_no_replacement`, which fails with
`unknown encoding: <label>` for a label it does not know or for one that names
the replacement encoding. Two paths then decode:

1. `worker::transcoder` in `crates/app/hrg/src/worker.rs` wraps `decode_all`
   and returns `None` when `decode_all` borrows, so the searcher keeps the
   original bytes when nothing changed. `HiArgs` hands it to the searcher
   when an encoding is set or BOM sniffing is on, and the searcher then
   decodes the whole input at once, after it reads a reader to its end.
2. When a label is set and the GNU grep printer writes the output,
   `gnu_run` in `worker.rs` wraps the input in a `DecodeReader`.

## Encodings and labels

Each `Encoding` is a static with a name and a `Kind`, and two encodings are
equal only when they are the same static. The 40 encodings fall into these
kinds:

| `Kind` | Encodings |
| --- | --- |
| `SingleByte` | 29 encodings: `IBM866`, 13 encodings of the ISO-8859 family, `KOI8-R`, `KOI8-U`, `macintosh`, `windows-874`, `windows-1250` to `windows-1258`, `x-mac-cyrillic`, and `x-user-defined` |
| `Utf8`, `Utf16Le`, `Utf16Be` | `UTF-8`, `UTF-16LE`, `UTF-16BE` |
| `Gb18030` | `gb18030` and `GBK`, which share one decoder |
| `Big5`, `EucJp`, `Iso2022Jp`, `ShiftJis`, `EucKr` | One encoding each |
| `Replacement` | `replacement` |

`ISO-8859-8-I` decodes with the table of `ISO-8859-8`. `data::LABELS` holds
228 pairs of a label and the encoding it names, sorted by the label bytes,
and the README of the crate calls these labels the WHATWG labels.
`Encoding::for_label` removes ASCII whitespace around the label, refuses a
label longer than `data::LONGEST_LABEL`, 19 bytes, lowers its ASCII letters
in a buffer of that size on the stack, and finds it with a binary search.
Labels such as `iso-2022-kr` name `REPLACEMENT`, whose decoder turns any
non-empty input into one U+FFFD, and `for_label_no_replacement` refuses them.

## Byte order marks

`Encoding::for_bom` maps `EF BB BF` to UTF-8 with a length of 3, `FF FE` to
UTF-16LE with a length of 2, and `FE FF` to UTF-16BE with a length of 2.
`decode_all` and `DecodeReader` choose the encoding in `select` from the
first three bytes of the input.

```mermaid
flowchart TD
    input["First three bytes"] --> sniff{"bom_sniffing"}
    sniff -- off --> opt["The encoding of DecodeOptions, nothing skipped"]
    sniff -- on --> utf16{"Three bytes that start with FF FE or FE FF"}
    utf16 -- yes --> pick["UTF-16LE or UTF-16BE, skip 2"]
    utf16 -- no --> keep["The encoding of DecodeOptions, skip EF BB BF, or FF FE or FE FF of a two-byte input"]
    opt --> chosen{"An encoding"}
    pick --> chosen
    keep --> chosen
    chosen -- none --> pass["The rest of the input, unchanged"]
    chosen -- some --> strip["Strip a BOM of that encoding at the start of the rest"]
    strip --> identity{"The identity prefix covers the rest"}
    identity -- yes --> borrow["The rest, borrowed"]
    identity -- no --> decode["Copy the prefix, decode the rest"]
```

A UTF-16 BOM wins over the encoding of the caller, and a UTF-8 BOM is skipped
while the encoding of the caller stays. After the choice, one BOM of the
chosen encoding is stripped again, so `FF FE FF FE 41 00` decodes to `A`, a
UTF-16LE input without sniffing loses its BOM, and an explicit UTF-8 decoder
strips a second UTF-8 BOM, while without an encoding that second BOM stays in
the output. `bom_sniffing_matches_ripgrep` in
`crates/search/charset/src/tests.rs` pins these cases.

`Encoding::identity_prefix_len` gives the length of the prefix that decodes
to itself: the valid UTF-8 prefix for UTF-8, the ASCII prefix for the
single-byte encodings and every CJK encoding except ISO-2022-JP, and 0 for
UTF-16, ISO-2022-JP, and the replacement encoding. When that prefix is the
whole input, `decode_all` returns it borrowed without a copy, and otherwise it
copies the prefix and decodes only the rest.

## Decoders

A `Decoder` holds a `Variant` with the state of its encoding and a `Pending`
queue of up to 4 bytes. `decode_to_utf8` takes the input, the output, and
whether the input is the last, and returns the `CoderResult`, the bytes read,
the bytes written, and whether a U+FFFD was written. The single-byte variant
decodes in `single_byte::decode`, and every other variant except the
replacement goes through `machine::drive` with a type that implements
`Machine`.

```mermaid
flowchart TD
    drive["drive"] --> clear{"Queue empty and no sequence pending"}
    clear -- yes --> fast["Machine::fast over the rest of the input"]
    clear -- no --> consumed
    fast --> consumed{"Queue empty, input consumed, and either not last or nothing pending"}
    consumed -- yes --> empty["InputEmpty"]
    consumed -- no --> room{"Less than MAX_STEP bytes of room"}
    room -- yes --> full["OutputFull"]
    room -- no --> step["Machine::step on a byte of the queue, else of the input, else Machine::finish"]
    step --> drive
```

`Machine::fast` decodes as much as it can without leaving a sequence open and
stops where it would need one. `Machine::step` takes one byte and writes the
character it completes, a U+FFFD, or nothing. When a byte cannot continue a
sequence, the step writes U+FFFD and puts the bytes that may start something
else back in front of the queue with `Pending::prepend`, so they are decoded
again. `Machine::finish` writes a U+FFFD for a sequence that the end of the
last input cut. `MAX_STEP` is 8, and `drive` returns `OutputFull` while
fewer bytes are free. `put` and `put_packed` copy all four bytes of a packed
character into the output whatever its length, and a Big5 step writes up to
two characters.

### Fast paths

| Decoder | Fast path |
| --- | --- |
| UTF-8 | Copies the prefix that `std::str::from_utf8` accepts |
| UTF-16 | Turns 16 bytes of eight ASCII units into 8 bytes with `even_bytes`, after a test against `ASCII_LANES_LE` or `ASCII_LANES_BE`, and decodes other units and complete surrogate pairs one at a time |
| Single byte | Copies ASCII 16 bytes at a time with `copy_ascii`, which tests a `u128` against `ASCII_MASK`, and looks each other byte up in a table of 128 packed characters |
| GB18030, Big5, EUC-JP, Shift_JIS, EUC-KR | `fast_pairs` copies ASCII runs, decodes the single bytes that map alone, and looks every lead and trail pair up in a table of `0x1_0000` packed characters |
| ISO-2022-JP | Copies bytes in the `Ascii` state up to `ESC`, `SO`, `SI`, or a byte of `80` and up, and looks pairs up in its table in the `LeadByte` state |

A packed character is the UTF-8 bytes of one code point in a little-endian
`u32`, which `machine::pack_utf8` builds and whose length `packed_len` reads
from the leading ones of its first byte. The single-byte tables are built at
compile time by the `const fn` `single_byte::pack`, which turns a code point
of 0 into a packed U+FFFD. The CJK pair tables are built on first use into
`OnceLock` statics, `SHIFT_JIS_PAIRS`, `EUC_JP_PAIRS`, `EUC_KR_PAIRS`,
`GBK_PAIRS`, `BIG5_PAIRS`, and `ISO_2022_JP_PAIRS`, each 256 KiB, by running
the two-byte decoder of the encoding on every pair. An entry of 0 means that
the pair needs the step decoder. GB18030 also decodes complete four-byte
sequences in its fast path.

### The step decoders

| Decoder | Rules |
| --- | --- |
| UTF-8 | Leads `C2` to `DF`, `E0` to `EF`, and `F0` to `F4`, with the second byte limited to `A0` and up after `E0`, `9F` and down after `ED`, `90` and up after `F0`, and `8F` and down after `F4`. One U+FFFD replaces each maximal subpart of a bad sequence |
| UTF-16 | Two bytes per unit. A lead surrogate waits for a trail surrogate, and an unpaired surrogate or an odd last byte becomes U+FFFD |
| GB18030 and GBK | `80` is U+20AC and `FF` is U+FFFD. A lead `81` to `FE` with a trail `40` to `7E` or `80` to `FE` reads `data::GB18030`. A lead, a digit, a lead, and a digit form a four-byte sequence whose pointer `gb18030_four_byte` maps through `data::GB18030_RANGES`, with pointer 7457 as U+E7C7 and pointers from 189000 to 1237575 as U+10000 and up |
| Big5 | A lead `81` to `FE` with a trail `40` to `7E` or `A1` to `FE`. Pointers 1133, 1135, 1164, and 1166 write two characters, U+00CA or U+00EA with U+0304 or U+030C, and the others read `data::BIG5` from `BIG5_OFFSET`, 942 |
| EUC-JP | `8E` and a byte `A1` to `DF` is half-width katakana, `8F` and two bytes read `data::JIS0212`, and two bytes `A1` to `FE` read `data::JIS0208` |
| Shift_JIS | `80` is U+0080 and `A1` to `DF` is half-width katakana. A lead `81` to `9F` or `E0` to `FC` with its trail gives a pointer, where pointers 8836 to 10715 map to U+E000 and up and the others read `data::JIS0208` |
| EUC-KR | A lead `81` to `FE` with a trail `41` to `FE` reads `data::EUC_KR` |
| ISO-2022-JP | The states below |

When the trail of a two-byte sequence is ASCII and the pair maps to nothing,
`cjk::reject` writes U+FFFD and pushes the ASCII byte back, so Shift_JIS
`82 41` decodes to U+FFFD and `A`. `legacy_multibyte_errors` pins these cases
for every CJK decoder, fed whole and in pieces of 1 to 3 bytes.

```mermaid
stateDiagram-v2
    [*] --> Ascii
    Ascii --> EscapeStart: ESC
    Roman --> EscapeStart: ESC
    Katakana --> EscapeStart: ESC
    LeadByte --> EscapeStart: ESC
    LeadByte --> TrailByte: byte 21 to 7E
    TrailByte --> LeadByte: trail byte, JIS0208 pair
    TrailByte --> EscapeStart: ESC, with U+FFFD
    EscapeStart --> Escape: 24 or 28
    EscapeStart --> OutputState: other byte, U+FFFD, byte pushed back
    Escape --> Ascii: 28 42
    Escape --> Roman: 28 4A
    Escape --> Katakana: 28 49
    Escape --> LeadByte: 24 40 or 24 42
    Escape --> OutputState: other pair, U+FFFD, both bytes pushed back
```

`OutputState` stands for `output_state`, the last state that an escape
sequence chose. `Roman` maps `5C` to U+00A5 and `7E` to U+203E, and
`Katakana` maps `21` to `5F` to half-width katakana. `output_flag` is set by
an escape sequence and cleared by output, so two escape sequences with
nothing between them write one U+FFFD.

## Data tables

`crates/search/charset/src/data.rs` holds the tables as Rust source:

| Table | Type | Use |
| --- | --- | --- |
| 27 single-byte tables, `IBM866` to `X_MAC_CYRILLIC` | `[u32; 128]` | The packed characters of bytes `80` to `FF` |
| `LABELS` | `[(&[u8], &Encoding); 228]` | Label lookup |
| `JIS0208` | `[u16; 11104]` | EUC-JP, Shift_JIS, ISO-2022-JP |
| `JIS0212` | `[u16; 7211]` | EUC-JP after `8F` |
| `EUC_KR` | `[u16; 23750]` | EUC-KR |
| `GB18030` | `[u16; 23940]` | Two-byte GB18030 and GBK |
| `GB18030_RANGES` | `[(u16, u16); 206]` | Four-byte GB18030, a pointer and the code point it starts |
| `BIG5` | `[u32; 18840]` | Big5 from pointer 942 |

`x-user-defined` has no table in `data.rs`. `single_byte::X_USER_DEFINED`
maps byte `80 + i` to U+F780 + i at compile time. In `JIS0208`, `JIS0212`,
`EUC_KR`, and `BIG5`, a 0 means that the pointer maps to nothing.

## Streaming

### decode_all

`decode_all` sizes its output with `Decoder::max_utf8_buffer_length`: the
input bytes and the pending bytes of the decoder, halved plus one for UTF-16
and 1 for the replacement encoding, times 3, plus `MAX_STEP`, with checked
arithmetic that returns `None` on overflow. When a decode still returns
`OutputFull`, the buffer grows by the bytes left plus 64.
`max_buffer_length_is_sufficient` checks the bound for every label against
4096 bytes of every byte value.

### DecodeReader

`DecodeReader` reads its inner reader into an input buffer of `READ_CHUNK`,
8 KiB. The first `read` reads until it has 3 bytes or the end, runs `select`,
skips the BOM, strips one BOM of the chosen encoding, and makes the decoder
when an encoding was chosen. Without an encoding it passes the buffered bytes
through and then reads the inner reader straight into the caller's buffer.
With one, it decodes straight into the caller's buffer when that buffer holds
at least `MAX_STEP` bytes, and otherwise into `spill`, a buffer of
`2 * MAX_STEP` bytes, from which later calls copy. Reads into the input
buffer that fail with `Interrupted` are retried. `reader_matches_decode_all`
checks that reads of 1, 3, and 64 bytes return the same bytes as
`decode_all`.

### A lead byte at the end

Shift_JIS, EUC-KR, and Big5 report a lead byte that waits for its trail
through `Decoder::drops_pending_lead`. At the end of the input, such a byte is
dropped unless the last read of the input held that byte alone, and then it
becomes U+FFFD. `decode_all` computes the size of that last read with
`final_chunk_len`, as a reader that first takes 3 bytes and then chunks of
`READ_CHUNK` would see it, and `DecodeReader` keeps the size of its last read
in `last_chunk`. Every other decoder writes U+FFFD for an unfinished
sequence at the end. `trailing_lead_follows_ripgrep_chunking` pins the cases,
among them an input of 3 + 8192 bytes whose last chunk is the lead byte
alone.

## Tests

The tests live in `crates/search/charset/src/tests.rs`.
`streaming_matches_one_shot` feeds random input for every label through
pieces of 1, 2, 3, 5, and 8 bytes into output buffers of 8, 9, and 13 bytes
and compares the result with one call, so a change to a fast path or a step
decoder has to keep the two in agreement. `utf8_maximal_subparts`,
`utf16_errors`, `legacy_multibyte_errors`, and `single_byte_tables` pin the
replacement characters of each decoder, and
`labels_resolve_with_trimming_and_case` pins the label lookup.
