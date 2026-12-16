# Attack and recon

`solve` runs the decoders and the classic cipher attacks against a text at once and ranks what comes out. `portscan` reads the output of nmap, runs nmap against a host, and prints the list of common ports. `httpload` sends HTTP requests over many connections at once and reports the throughput and the latency. [Solving](../architecture/solving.md) and [Network](../architecture/network.md) explain how they work.

```sh
happy-cracking solve run INPUT [--top N] [--max-rails N] [--substitution-iters N] [--aggressive] [--max-depth N]
happy-cracking portscan parse FILE [--all]
happy-cracking portscan scan TARGET [--args ARGS] [--all]
happy-cracking portscan commons
happy-cracking httpload run URL [--requests N] [--connections N] [--duration TIME] [--qps N] [--method METHOD] [--header HEADER]... [--data BODY] [--data-file FILE] [--timeout TIME] [--insecure] [--disable-keepalive] [--redirects N] [--output-format text|json]
```

## solve

`solve run INPUT` trims the input and collects candidates from these sources.

- The input itself, as `identity`.
- Every guess of `cipherid` with a confidence of 0.3 or more, as `cipherid:` and the name of the guess, with the reason and the confidence as its text.
- Every decoding that `auto decode` finds, as `decode:` and the name of the encoding.
- With `--aggressive`, every result of the decode tree of `auto decode --aggressive`, limited to 64 nodes, as `aggressive:` and the path of encodings.
- ROT13, ROT47, Atbash, the 26 Caesar shifts, the rail fence with 2 rails up to `--max-rails`, and the affine cipher with the 12 values of `a` that have an inverse modulo 26 and every `b` from 0 to 25, for a text with 3 or more ASCII letters.
- The Vigenère decryption with the key recovered for each of the 3 most likely key lengths up to 16, for a text with 20 or more letters.
- A substitution key found by hill climbing, for a text with 40 or more letters.

The classic ciphers run on the input and then again on the first 12 decodings, so a cipher under one layer of encoding is found too.

- `-t`, `--top N` is the number of candidates to print. The default is 15, and it may be at most 32.
- `--max-rails N` is the largest number of rails to try. The default is 8, and values below 2 or above 20 count as 2 or 20.
- `--substitution-iters N` is the number of hill-climbing steps of the substitution solver. The default is 800, it may be at most 1000000, and 0 skips the solver.
- `--aggressive` adds the decode tree.
- `--max-depth N` is the depth of the decode tree with `--aggressive`. The default is 6, and values above 12 count as 12.

Each candidate gets a score that rises with flag markers such as `flag{`, `ctf{`, `picoctf{`, and `hk{`, printable characters, common English words, a letter distribution close to English, and spaces, and falls with control characters. A text counts as a flag when such a marker comes before a `{`, or when it is 8 to 200 bytes long and holds a `{` and a `}`.

When a flag was found, the command prints `=== Flag-like hits ===` and up to `--top` flags first. It then prints `=== Top candidates ===` and the first `--top` candidates, flags first and then by score, each as `[score] method => text` with the score to one decimal and ` FLAG` after the score of a flag. Carriage returns print as `\r` and other control characters except newline and tab as `U+` and four hex digits. A blank input prints `No candidates produced`.

An input longer than 65536 bytes fails with `Input exceeds maximum size of 65536 bytes to prevent Denial of Service`, a `--top` above 32 with `Solve candidate limit N exceeds the maximum allowed of 32 to prevent Denial of Service`, and a `--substitution-iters` above 1000000 with `Hill-climbing iterations N exceeds the maximum allowed limit of 1000000 to prevent Denial of Service`.

```sh
# Try encodings and classic cipher attacks
happy-cracking solve run "Khoor" --top 10
happy-cracking solve run "ZmxhZ3tiNjR9" --aggressive
```

## portscan

`portscan` counts a port as common when it is one of these 27, which `portscan commons` prints as `port/tcp` and the name, one per line.

| Port | Name | Port | Name | Port | Name |
| --- | --- | --- | --- | --- | --- |
| 21 | ftp | 139 | netbios-ssn | 2049 | nfs |
| 22 | ssh | 143 | imap | 3306 | mysql |
| 23 | telnet | 443 | https | 3389 | rdp |
| 25 | smtp | 445 | microsoft-ds | 5432 | postgresql |
| 53 | dns | 993 | imaps | 5900 | vnc |
| 80 | http | 995 | pop3s | 6379 | redis |
| 110 | pop3 | 1433 | mssql | 8080 | http-proxy |
| 111 | rpcbind | 1521 | oracle | 8443 | https-alt |
| 135 | msrpc | 1723 | pptp | 27017 | mongodb |

```sh
# Parse nmap output or scan a host
happy-cracking portscan parse scan.nmap
happy-cracking portscan scan 127.0.0.1
happy-cracking portscan commons
```

### parse

`portscan parse FILE` reads the output of nmap from a file, or from standard input when `FILE` is `-`, and lists its open ports. It reads the normal output of `-oN`, the greppable output of `-oG`, and the XML of `-oX` one line at a time. A port of the normal output counts as open when its state is `open` or `open|filtered`, and one of the greppable output when its state starts with `open`. A line of XML with `portid=` counts as an open port unless the same line holds a `state=` that does not start with `open`, so the XML is read right when each `<port>` element sits on one line with its state.

- `--all` lists every open port. Without it, only the common ports are listed.

The command prints a table of `PORT`, `PROTO`, `STATE`, and `SERVICE`, sorted by port. When nmap named no service for a common port, the column shows the common name, and when the two names differ, it shows the name of nmap with the common name in parentheses. A common port gets ` *` after its service, and without `--all` the line `* = well-known / common port` follows the table. Control characters in the file print as `\n`, `\t`, `\r`, or `U+` and four hex digits. When nothing is listed, the command prints `No open ports found in input` with `--all`, and otherwise `No open common ports found (use --all to list every open port)` and a line `Other open ports present:` with the other open ports, when there are any.

An input larger than 16777216 bytes, 16 MiB, fails with `Input exceeds maximum size of 16777216 bytes to prevent Denial of Service`, and a file that cannot be opened fails with `Failed to read` and its path.

### scan

`portscan scan TARGET` runs the `nmap` found on `PATH` against a host name, an address, a range, or a CIDR block, prints the output of nmap with newline and tab kept and other control characters written as `\r` or `U+` and four hex digits, and then prints `=== Common open ports ===` and the table of `parse`.

- `-a`, `--args ARGS` passes extra options to nmap as one string, split at whitespace. Without it, nmap runs with `-sT --top-ports 100`, and with it, the given options replace those.
- `--all` lists every open port in the table.

The command refuses a target and options that could make nmap read or write files before it starts nmap. A target must not be empty, be longer than 1024 bytes, start with `-`, or contain `..`, and may hold only ASCII letters, digits, and `.:/-_,*[]%`. The failures are `nmap target must not be empty`, `nmap target exceeds maximum length of 1024`, `nmap target must not start with '-'`, `nmap target must not contain '..'`, and `nmap target contains invalid characters`. `--args` must not be longer than 4096 bytes, fails with `nmap extra args must not include output-file flags` for any option that starts with `-o`, and fails with `nmap extra args must not include` and the option for `-iL`, `--iL`, `--input-filename`, `--excludefile`, `--resume`, `--resume-all`, `--stylesheet`, `--script`, `--script-args-file`, `--script-help`, `--script-updatedb`, `--datadir`, `--servicedb`, `--versiondb`, `--append-output`, and the long output options `--oN`, `--oX`, `--oG`, `--oA`, `--oS`, `--oM`, and `--oH`. Options such as `-sV -T4` and `--script-args` pass. nmap runs without the environment variables `NMAP_ARGS` and `NMAPDIR`.

When nmap cannot be started, the command fails with `Failed to execute nmap (is it installed and on PATH?)`, and when nmap exits with a failure, with `nmap exited with` and its status and error output.

### commons

`portscan commons` prints the 27 common ports of the table above, one per line.

## httpload

`httpload run URL` sends requests to an `http` or `https` URL from a number of connections at once until it has sent the requested count or the duration has passed, and prints a summary. Each connection runs on its own thread, keeps its connection open between requests, and opens a new one after an error or when the server closes it. A user and a password in the URL become a `Basic` authorization header and are left out of the summary.

- `-n`, `--requests N` is the number of requests. It defaults to 200 when `--duration` is not given, and it may be from 1 to 50000000. With `--duration`, the run stops at whichever comes first.
- `-c`, `--connections N` is the number of connections. The default is 50, and it may be from 1 to 4096. With a request count below it, the count of connections drops to the count of requests.
- `-z`, `--duration TIME` runs for this long.
- `-q`, `--qps N` limits the total rate of all connections to `N` requests a second, from 1 to 1000000.
- `-m`, `--method METHOD` is the HTTP method. The default is `GET`. It is uppercased and may hold ASCII letters, digits, `-`, and `_`.
- `-H`, `--header 'Name: value'` adds a header. It can be given up to 64 times. A name may be up to 256 bytes of ASCII without control characters, spaces, or `:`, and a value up to 8192 bytes without control characters other than a tab.
- `-d`, `--data BODY` is the request body.
- `--data-file FILE` reads the request body from a file. Only one of `--data` and `--data-file` may be given, and a body may be up to 10485760 bytes, 10 MiB.
- `-t`, `--timeout TIME` is the timeout of connecting and of each read and write on the socket. The default is `30s`.
- `--insecure` accepts any server certificate.
- `--disable-keepalive` opens a new connection for every request.
- `-r`, `--redirects N` follows up to `N` redirects for each request. The default is 0, and it may be at most 20. A redirect is followed only with a status of 301, 302, 303, 307, or 308, to the same scheme, host, and port, and to a URL without a user or a password.
- `--output-format text|json` picks the summary format. The default is `text`.

A `TIME` is a whole number followed by `ms`, `us`, `µs`, `s`, `m`, or `h`, or by nothing for seconds, such as `500ms`, `10s`, or `1m`. It must be above zero and at most 24 hours.

The request carries a `Host` header, a `Connection` header of `keep-alive` or, with `--disable-keepalive`, `close`, and a `Content-Length` header when there is a body, unless `--header` sets them. The latency of a request includes opening its connection and following its redirects.

The text summary prints `URL:`, `Method:`, `Requests:`, `Success:`, `Errors:`, `Duration:` in seconds, `Requests/sec:`, `Transfer:` and `Transfer/sec:` in bytes of response bodies, then `Latency:` with `min`, `mean`, `stdev`, `max`, `p50`, `p75`, `p90`, `p95`, and `p99`, each with a unit from `ns` to `s`. It ends with `Status codes:` and `Error kinds:` with their counts, when there are any. The JSON summary holds the keys `url`, `method`, `total`, `success`, `errors`, `duration_ms`, `requests_per_sec`, `bytes`, `bytes_per_sec`, `latency_ms` with the same latencies in milliseconds, `status_codes`, and `error_kinds`.

A request that fails counts as an error of one of these kinds and does not stop the run: `timeout`, `connect`, `tls`, `read`, `write`, `parse`, and `other`. A connection that fails 32 times in a row stops and counts the rest of its requests as `connect` errors.

The command itself fails before sending anything for an invalid option. A URL fails with `invalid URL`, `unsupported URL scheme`, `URL is missing a host`, or `URL exceeds 8192 bytes`, a method with `invalid HTTP method`, a header with `header must look like 'Name: value'` or `invalid header`, a body with `pass only one of --data and --data-file` or `request body exceeds 10485760 bytes`, a time with `duration is empty`, `is missing a number`, `unsupported duration unit`, `duration must be greater than zero`, or `duration exceeds 24h`, and the limits with `request count must be greater than zero`, `request count exceeds 50000000`, `connections must be between 1 and 4096`, `qps must be between 1 and 1000000`, `redirects must be at most 20`, or `at most 64 headers are allowed`. A host that does not resolve fails with `failed to resolve` and the host.

```sh
# Concurrent HTTP requests
happy-cracking httpload run http://127.0.0.1:8080/ -n 200 -c 50
happy-cracking httpload run https://example.com/ -z 10s -c 50 --output-format json
```
