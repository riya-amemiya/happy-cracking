# Network

`hc-net`, in `crates/tools/net`, holds two modules that `AttackReconCommands`
in `main.rs` calls. `portscan` reads the output of nmap, runs nmap, and lists
the common ports. `httpload`, in `src/httpload/mod.rs` and
`src/httpload/engine.rs`, sends HTTP requests over many connections at once
and reports throughput and latency. It parses response heads with its own
`head` module and keeps latencies in its own `histogram` module. The crate
depends on `rustls` and `webpki-roots` for TLS, with the crypto of `hc-tls-provider`,
`rustix` with its `net` feature on Linux and Android for `TCP_QUICKACK`,
`hc-url` for URLs, `hc-encoding` for the Base64 of basic authentication, and `serde` and `serde_json` for the JSON summary. The
options and messages of both commands are in the user guide
[Attack and recon](../readme/attack-and-recon.md).

## portscan

```mermaid
flowchart TD
    parse["portscan parse FILE or -"] --> read["read up to 16 MiB"]
    scan["portscan scan TARGET"] --> validate["validate target and --args"]
    validate --> nmap["run nmap, capture stdout and stderr"]
    nmap --> raw["print nmap output through display_nmap_output"]
    raw --> table
    read --> table["parse_nmap_output"]
    table --> map["BTreeMap keyed by port and protocol"]
    map --> print["print_ports, common ports unless --all"]
    commons["portscan commons"] --> list["COMMON_PORTS"]
```

### Parsing nmap output

`parse_nmap_output` reads the text one line at a time and tries three forms
in turn. A port found on a line goes into a `BTreeMap` keyed by port and
protocol, so a later line for the same port replaces an earlier one, and the
result comes out sorted by port.

| Form | Function | Line | Open when |
| --- | --- | --- | --- |
| normal, `-oN` | `parse_normal_line` | `22/tcp open ssh`, a port and a protocol of ASCII letters, a state, and an optional service | the state is `open` or `open\|filtered` |
| greppable, `-oG` | `parse_greppable_line` | starts with `Host:` and holds `Ports:`, then entries of `port/state/protocol/owner/service` separated by commas | the state starts with `open` |
| XML, `-oX` | `parse_xml_port` | holds `<port ` or `portid=`, and the attributes `portid`, `protocol`, `state`, and `name` on the same line | the line has no `state=`, or its state starts with `open` |

States and protocols are lowercased, and a missing service becomes `-`. A
greppable entry whose port does not parse is skipped and the other entries of
the line are kept, which `parse_greppable_skips_malformed_entry_keeps_valid`
pins. The XML form is a scrape of single lines, and a protocol missing from
the line counts as `tcp`. Each `OpenPort` carries `is_common`, which is true
for the 27 ports of `COMMON_PORTS`, from 21 for `ftp` to 27017 for `mongodb`.

`portscan parse` reads a file, or standard input for `-`, through
`read_nmap_output_with_limit`, which takes one byte more than
`MAX_NMAP_OUTPUT_BYTES`, 16 MiB, refuses the input when that byte arrives,
and converts the bytes to text with replacement characters.

### Printing

`print_ports` keeps only the common ports unless `--all` is given, and prints
a header and one row of port, protocol, state, and service for each. The
service column shows the name of `COMMON_PORTS` when nmap gave `-`, and
`service (known name)` when the two differ. A common port gets ` *` after
the service, and without `--all` a footnote `* = well-known / common port`
follows. When nothing is left, it prints
`No open ports found in input` with `--all`, and otherwise
`No open common ports found (use --all to list every open port)` and the
list of the other open ports. The protocol, the state, and the service pass
through `display_scan_text`, so a service name from a crafted file cannot
reach the terminal as an escape sequence, and `parse_nmap_output` keeps the
raw name, which `parse_nmap_output_keeps_raw_control_characters_in_service`
checks. The dump of `portscan scan` goes through `display_nmap_output`
instead, so nmap's line layout stays, which
`display_nmap_output_escapes_control_characters` pins.

### Running nmap

`run_nmap` starts the `nmap` executable with `std::process::Command`, with
every argument as its own argument vector entry and no shell between. Before
it spawns anything, it checks the target and the extra arguments, so a target
or an option that could make nmap read or write files is refused without
running nmap. The tests `run_nmap_rejects_option_like_target_without_spawning`,
`run_nmap_rejects_dangerous_extra_args_without_spawning`,
`run_nmap_rejects_input_filename_extra_args_without_spawning`, and
`run_nmap_rejects_il_long_option_without_spawning` pin the order.

| Check | Rule |
| --- | --- |
| `validate_nmap_target` | trimmed, not empty, at most `MAX_NMAP_TARGET_LEN`, 1,024 bytes, not starting with `-`, without `..`, and only ASCII letters, digits, and `.:/-_,*[]%` |
| `validate_nmap_extra_args` | at most `MAX_NMAP_EXTRA_ARGS_LEN`, 4,096 bytes, no token starting with `-o`, and no token whose part before `=` starts with `-iL` or `--iL` or is in `DANGEROUS_NMAP_FLAGS` |
| `strip_nmap_wrapper_env` | removes `NMAP_ARGS` and `NMAPDIR`, the names of `NMAP_WRAPPER_ENV_DENYLIST`, from the environment of the child |

`DANGEROUS_NMAP_FLAGS` lists the options that read or write files or load
NSE scripts, among them `--script`, `--script-args-file`, `--resume`,
`--excludefile`, `--datadir`, `--servicedb`, `--versiondb`,
`--append-output`, `--stylesheet`, and the long forms of the output options
such as `--oN`. Without `--args`, nmap runs with `-sT --top-ports 100`, and
with `--args` its whitespace-separated tokens replace those three. The target
is always the last argument. The standard output of nmap is read on the
calling thread and its standard error on a second thread, each through
`read_nmap_output_with_limit`, and the child is killed when either read
fails. A failed exit status becomes the error
`nmap exited with <status>: <stderr>`. `portscan scan` prints the output of
nmap through `display_nmap_output`, which keeps newline and tab and writes a
carriage return as `\r` and every other control character as `U+` and four
hex digits, then `=== Common open ports ===` and the table of
`print_ports`. `run_nmap` still returns the raw text, which
`parse_nmap_output` reads, and a failed nmap status uses the same helper on
the error output.

## httpload

```mermaid
flowchart TD
    args["httpload run options"] --> parsed["durations, body, headers"]
    parsed --> req["LoadRequest"]
    req --> prepare["prepare: validate, build the request bytes"]
    prepare --> prep["Prepared"]
    prep --> resolve["resolve the host once"]
    resolve --> tls["build the TLS config once for https"]
    tls --> split["split_quota over the connections"]
    split --> workers["one scoped thread per connection"]
    workers --> partial["Partial statistics of each worker"]
    partial --> merge["merge into LoadReport"]
    merge --> out["format_text or format_json"]
```

### From options to a request

`run` turns `--duration` and `--timeout` into a `Duration` with
`parse_duration`, which reads a whole number followed by `ms`, `us`, `µs`,
`s` or nothing for seconds, `m`, or `h`, and refuses zero and anything above
24 hours. Without `--requests` and without `--duration`, the count is
`DEFAULT_REQUESTS`, 200. With both, a worker stops at whichever comes first.
`read_body` takes `--data` or the file of `--data-file`, not both, and caps
it at `MAX_BODY_BYTES`. `parse_header_line` splits a header at its first `:`
and trims both parts.

`prepare` checks every limit before any connection opens.

| Constant | Value | Rule |
| --- | --- | --- |
| `MAX_URL_LEN` | 8 KiB | URL length, with the scheme `http` or `https` and a host |
| `MAX_REQUESTS` | 50,000,000 | `--requests`, which must also be above 0 |
| `MAX_CONNECTIONS` | 4,096 | `--connections`, from 1 |
| `MAX_QPS` | 1,000,000 | `--qps`, from 1 |
| `MAX_REDIRECTS` | 20 | `--redirects` |
| `MAX_HEADERS` | 64 | the count of `--header` |
| `MAX_HEADER_NAME` | 256 | a header name, in bytes |
| `MAX_HEADER_VALUE` | 8 KiB | a header value |
| `MAX_BODY_BYTES` | 10 MiB | the request body |
| `MAX_DURATION` | 24 hours | `--duration` and `--timeout`, which must also be above 0 |

The method is trimmed and uppercased and may hold only ASCII letters, digits,
`-`, and `_`. A header name must be ASCII without control characters, spaces,
or `:`, and a header value may hold no control character other than a tab,
so no header can carry a carriage return or a line feed into the request.
`build_request` checks every header again, so a `LoadRequest` built by a
library caller meets the same rule, which
`run_load_rejects_control_bytes_in_headers` pins. With a request count, the
connection count drops to the request count when that is smaller.

`build_request` writes the request once, and every request of the run sends
the same bytes: the method, the path with its query, `HTTP/1.1`, the headers
of `--header` in their order, and then each of these unless a `--header` of
the same name, in any case, was given.

| Header | Value |
| --- | --- |
| `Host` | the host, in brackets for an IPv6 address, with the port when the URL names one |
| `Authorization` | `Basic` and the base64 of the user and password of the URL |
| `Connection` | `keep-alive`, or `close` with `--disable-keepalive` |
| `Content-Length` | the body length, when there is a body |

### Workers

`engine::execute` resolves the host once, taking an IP address from the URL
as it is and the first address of `to_socket_addrs` otherwise, and builds the
TLS configuration once for an `https` URL, both before the clock starts.
`split_quota` divides the request count over the connections, giving one
more request to the first `count % connections` of them and dropping shares
of zero. Without a count, each worker gets no quota and counts down from
`u64::MAX`, and only the deadline of `--duration` stops it.
`std::thread::scope` starts one thread per share, and a thread that panics
counts as one `other` error.

```mermaid
sequenceDiagram
    participant W as worker thread
    participant P as Pacer
    participant S as server
    loop until the quota or the deadline ends
        W->>P: reserve a send slot when --qps is set
        P-->>W: delay to sleep
        W->>W: start the timer
        W->>S: reuse the connection or open one, write the request
        S-->>W: response bytes
        W->>W: try_parse until a full response is in the buffer
        alt a redirect to follow
            W->>S: replay_redirect up to --redirects hops
            S-->>W: final response
        end
        W->>W: record status, body bytes, and elapsed time
        W->>W: drop the connection on close, an error, or no keep-alive
    end
```

Each worker keeps one connection, plain or TLS, and reuses it while the
server keeps it open, so keep-alive runs open one connection per worker,
which `completes_keepalive_requests` checks with at most 4 accepts for 40
requests on 4 connections. `connect_plain` connects with `--timeout`, sets
`TCP_NODELAY`, sets `TCP_QUICKACK` through `rustix::net::sockopt` on Linux and Android,
and uses `--timeout` as the read and write timeout. An error drops the
connection, and the next request opens a new one. After
`MAX_CONSECUTIVE_ERRORS`, 32, failures in a row, the worker adds what is left
of its quota to the `connect` errors and stops.

`Pacer` spreads `--qps` over all workers with one `AtomicU64` that holds the
next free send time. `reserve` takes the later of that time and now, moves
the shared time on by `1_000_000_000 / qps` nanoseconds with a
compare-and-swap, and returns the wait until the slot it took, so the workers
together send at most `--qps` requests a second without a lock.

### Responses

`read_response` reads into an 8 KiB array and appends to a buffer that it
parses after each read. More than `MAX_RESPONSE_BYTES`, 16 MiB, in the
buffer, or a head of more than `MAX_HEADER_BYTES`, 64 KiB, without its blank
line, is a `parse` error. `try_parse` hands the buffer to `head::parse` with
a limit of 96 headers and reads four of them in the callback that
`head::parse` calls for each header.

| Header | Effect |
| --- | --- |
| `Content-Length` | the body length; a second one or a value that is not a number is a `parse` error |
| `Transfer-Encoding` holding `chunked` | the body is read with `parse_chunked` |
| `Connection` holding `close` | the worker drops the connection after this response |
| `Location` | the target of a redirect |

An HTTP/1.0 response also closes the connection. A response to `HEAD` and a
status of 1xx, 204, or 304 have no body. `parse_chunked` reads up to 4,096
chunks, each a hex size before an optional `;`, at most 16 MiB, and followed
by `\r\n`, and ends after the trailer of the last chunk. The body bytes of a
chunked response count from the end of the head to the end of the trailer,
chunk sizes included. A response with neither `Content-Length` nor chunked
encoding has no body. Bytes after the end of a response stay in the buffer
for the next one.

`head::parse` returns `Ok(None)` while the head is incomplete, `Err(Malformed)`
for a head it refuses, and otherwise a `Head` with the version, 0 for
HTTP/1.0 and 1 for HTTP/1.1, the status, and the length of the head with its
blank line. It skips empty lines before the status line, takes `\r\n` or a
bare `\n` as a line end, and accepts a status line without a reason. The
reason and the header values may hold a tab, any byte from a space to `~`,
and any byte above `0x7f`, and a header name only the token characters of RFC
9110, so a space before the colon, a folded line, a lone `\r`, and a control
byte are refused. Spaces and tabs around a value are dropped. A head with
more headers than the limit is refused once the header past the limit is
complete. `value_end` checks 8 bytes of a value at once in a `u64`: a byte
below a space or equal to `0x7f` sets its top bit in
`(word - 0x20 * ONES) & !word` or in the same test on `word ^ 0x7f * ONES`,
and the lowest set bit marks the first such byte, which ends the value unless
it is a tab.

`--redirects` follows a status of 301, 302, 303, 307, or 308 with a
`Location` of at most `MAX_URL_LEN`, joined to the current URL. It follows
only to the same scheme, host, and port, never to a URL with a user or a
password, and never to a scheme other than `http` and `https`, so a
redirect cannot send the request, its headers, or the basic authentication
of the URL to another server. `follows_same_origin_redirect`,
`does_not_follow_cross_origin_redirect`, and
`does_not_follow_redirect_with_userinfo` pin it. 301, 302, and 303 switch the
method to `GET` without a body, except for `HEAD`, and 307 and 308 keep both.
The latency of a request runs from the moment before its connection is
reused or opened to its final response, so it includes a new connection, a
TLS handshake, and every redirect hop.

### TLS

`tls_setup` builds the client configuration with
`ClientConfig::builder_with_provider(Arc::new(hc_tls_provider::provider()))`
and `with_safe_default_protocol_versions()`, trusts the roots of
`webpki_roots::TLS_SERVER_ROOTS`, and sends no client certificate. The server
name is the IP address of the URL or its host name. `--insecure` installs
`NoVerify`, which accepts any certificate and any name but still checks the
handshake signatures with `rustls::crypto::verify_tls12_signature` and
`verify_tls13_signature` against
`hc_tls_provider::verify::SUPPORTED_SIG_ALGS`. A `TlsConn` keeps the
`TcpStream` and the `ClientConnection` of a worker and wraps them in a
`rustls::Stream` for each exchange. [TLS provider](tls-provider.md) describes
the provider.

### Statistics and output

Each worker fills a `Partial`, so no lock is taken per request. It counts
successes, errors, and body bytes, keeps the sum, the minimum, and the
maximum of the latencies in nanoseconds, records each latency in a
`histogram::Histogram` up to `HIST_MAX_NS`, 60 seconds, clamping a latency
into the range from 1 ns, and counts status codes below 600 and errors by
kind. `merge` adds the parts together. The mean comes from the exact sum,
and the standard deviation and the percentiles 50, 75, 90, 95, and 99 come
from the merged histogram. A run without a success reports 0 for all of them.

`Histogram` keeps 3 significant digits with the bins of an HDR histogram.
Bucket 0 holds the values below 2,048 one by one, and bucket `b` above it
holds 1,024 bins of width `2^b` from `2^(b + 10)`, so a value lands in bucket
`53 - (value | 2047).leading_zeros()` at index `(value >> b) + (b << 10)`.
`new` allocates the bins up to the bucket of the maximum, and `record` clamps
a value to the maximum. `value_at_quantile` takes the rank
`ceil(quantile * total)`, at least 1, sums the counts 8 bins at a time until
the rank falls in a block, and returns the highest value of the bin that
reaches it, or the lowest for the quantile 0. `stdev` takes the middle of
each bin, its lowest value plus half its width, as the value of its counts.

| Error kind | Cause |
| --- | --- |
| `timeout` | an I/O error of kind `TimedOut` or `WouldBlock` |
| `connect` | `ConnectionRefused`, `ConnectionReset`, `ConnectionAborted`, `NotConnected`, `AddrNotAvailable`, and the stop after 32 errors in a row |
| `tls` | a TLS session that cannot be created |
| `read` | the server closed the connection before a full response, or `UnexpectedEof` |
| `write` | a write that wrote nothing |
| `parse` | a response that breaks the rules above, or a redirect request that cannot be built |
| `other` | any other I/O error, and a worker that panicked |

`LoadReport` shows the URL through `redacted_url`, which removes the user and
the password, so the summary never prints the credentials of the URL, which
`load_report_omits_url_userinfo` checks in both formats. The total is the
successes plus the errors, and the rate is the total divided by the time from
the start of the workers to their end. `format_text` prints the counts, the
duration, the rates, the latencies with a unit from `ns` to `s`, and the
status codes and error kinds when there are any. `format_json` prints the
same numbers with `serde_json::to_string_pretty` under the keys `url`,
`method`, `total`, `success`, `errors`, `duration_ms`, `requests_per_sec`,
`bytes`, `bytes_per_sec`, `latency_ms`, `status_codes`, and `error_kinds`,
with the latencies in milliseconds.
