# TLS client

`hc-tls`, in `crates/tools/tls`, is a TLS 1.3 and TLS 1.2 client written in
Rust. `Stream` wraps any `Read + Write` stream, runs the handshake on its
first read or write, and then implements `Read` and `Write` over the
encrypted records. It checks the certificate chain of the server with
`hc-x509`, which [x509.md](x509.md) describes, trusts the anchors that
`Config::new` receives, usually `hc_roots::TLS_SERVER_ROOTS` of
[roots.md](roots.md), and takes every cipher, hash, key exchange, and
signature check from `hc-tls-provider`, which
[tls-provider.md](tls-provider.md) describes. `httpload` of `hc-net` opens
every TLS connection through it.

```mermaid
flowchart TD
    lib["lib: Config, Error"] --> stream["stream: Stream, handshake, Read, Write"]
    lib --> cache["cache: tickets, TLS 1.2 sessions, key share hints"]
    stream --> record["record: Sealer, Opener"]
    stream --> codec["codec: Reader, length prefixes"]
    stream --> schedule["schedule: HKDF labels, TLS 1.2 PRF"]
    stream --> suites["suites: Suite, Cipher"]
    stream --> cache
    stream --> x509["hc-x509: chain, name, signature"]
    record --> aead["hc_tls_provider::aead"]
    schedule --> hmac["hc_tls_provider::hmac"]
    stream --> kx["hc_tls_provider::kx"]
    stream --> hash["hc_tls_provider::hash"]
    stream --> verify["hc_tls_provider::verify::Scheme"]
```

## Configuration

`Config::new` takes a `&'static [Anchor]` and checks the chain and the name
of every server against it. `Config::insecure` keeps no anchors and skips
both checks, and still verifies the handshake signature with the key of the
first certificate, so a server has to hold the key of the certificate it
sends. A `Config` holds the session cache in a `Mutex`, and a program shares
it between connections and threads in an `Arc`, which `Stream::new` takes
with a `ServerName` and the stream. `ServerName` is the one of `hc-x509`, a
DNS name or an IP address, and `hc-tls` re-exports it with `Anchor` of
`hc-roots`.

The cache keys its entries by the lowercased DNS name or the text of the IP
address, keeps at most 256 servers, and drops the server that entered first
when a new one comes. Each entry holds up to 8 TLS 1.3 tickets, the newest
last, one TLS 1.2 session, and the key exchange group that the last TLS 1.3
handshake with the server used.

| Entry | Written | Read | Removed |
| --- | --- | --- | --- |
| TLS 1.3 ticket | for each `NewSessionTicket` with a lifetime above 0, the lifetime cut to 604800 seconds | the newest one that has not expired, taken out of the cache for one handshake | when taken, and the oldest one when a ninth arrives |
| TLS 1.2 session | after a full or resumed TLS 1.2 handshake whose server gave a session id or a ticket | when no ticket is taken and it has not expired | after a TLS 1.3 handshake, and when the `Finished` of a resumption does not decrypt |
| Key share hint | after a TLS 1.3 handshake | as the group of the first key share | never, a later handshake overwrites it |

A ticket expires when its lifetime is not 0 and its receipt time in seconds
plus the lifetime lies before the current second, and a TLS 1.2 session in
the same way with the lifetime of its ticket, 0 when it has none. `Drop` of a
ticket overwrites its PSK with zeros, and `Drop` of a TLS 1.2 session
overwrites its master secret, so eviction from the cache, `take_ticket`, and
`remove_tls12` leave those bytes as zeros. A clone of a TLS 1.2 session keeps
its own copy of the master secret until that clone is dropped.

## Records

`record::Sealer` and `record::Opener` start as `Plain` and switch to keys
when the handshake installs them. Each sealed record holds at most 16384
bytes of plaintext, a longer write is cut into several records, and each
direction counts its records from 0 for the nonce, which is the IV with the
sequence number XORed into its last 8 bytes.

```mermaid
flowchart LR
    subgraph v13["TLS 1.3 record"]
        h13["header: 23, 0x0303, length"] --> a13["plaintext, content type byte"] --> b13["tag, 16 bytes"]
    end
    subgraph g12["TLS 1.2 AES-GCM record"]
        h12["header: type, 0x0303, length"] --> a12["explicit nonce, 8 bytes"] --> b12["ciphertext"] --> c12["tag, 16 bytes"]
    end
    subgraph c12x["TLS 1.2 ChaCha20-Poly1305 record"]
        h12x["header: type, 0x0303, length"] --> a12x["ciphertext"] --> b12x["tag, 16 bytes"]
    end
```

A TLS 1.3 record carries the outer type 23 and authenticates its 5-byte
header as additional data. The opener refuses any other outer type, refuses
a plaintext above 16385 bytes with its content type and padding with
`Error::RecordOverflow`, strips the zero padding after the inner content
type, and refuses a record whose plaintext is all zeros or whose inner type
is `ChangeCipherSpec` with `Error::UnexpectedMessage`. A TLS 1.2 record authenticates the sequence number,
the type, the version `0x0303`, and the plaintext length. The AES-GCM suites
take a 4-byte IV from the key block and 8 more bytes that the client sends
as the explicit nonce of each record, the sequence number XORed into them,
and the opener reads the explicit nonce of the server from the record. The
ChaCha20-Poly1305 suites take a 12-byte IV and send no explicit nonce. A tag
that does not verify is `Error::BadRecordMac`, and a plaintext above 16384
bytes is `Error::RecordOverflow`.

`read_record` refuses a header whose major version is not 3, a record above
16640 bytes once TLS 1.3 keys open the records and above 18432 bytes before,
and a type other than 20 to 23. A `ChangeCipherSpec` record
passes unopened before the keys of TLS 1.2 are installed and at any time in
TLS 1.3. Handshake records join a buffer from which `take_message` cuts the
messages, so one message may span records and one record may hold several
messages, and a message above 65535 bytes is `Error::MessageTooLarge`.

`fill` reads the socket into one buffer of 73748 bytes, room for four
records of the largest size, which the stream allocates on its first read.
It starts again at the front of the buffer once every byte is consumed, and
moves the bytes of an unfinished record to the front only when that record
could not fit behind them. A record is opened in place, and `read` copies
application data from the opened record in that buffer to the caller.

## ClientHello

`client_hello` writes the legacy version `0x0303`, 32 random bytes, a session
id, the 9 cipher suites of `suites::SUITES` followed by the signalling suite
`0x00ff`, the null compression method, and the extensions below, in this
order.

| Extension | Body |
| --- | --- |
| `server_name` | the DNS name without a trailing dot, left out for an IP address |
| `ec_point_formats` | uncompressed |
| `supported_groups` | X25519, secp256r1, secp384r1 |
| `signature_algorithms` | the 9 schemes of `Scheme::ALL` |
| `extended_master_secret` | empty |
| `status_request` | OCSP with no responder ids and no extensions |
| `session_ticket` | the ticket of the cached TLS 1.2 session, or empty |
| `supported_versions` | TLS 1.3, TLS 1.2 |
| `key_share` | one share, of the cached group or else X25519 |
| `psk_key_exchange_modes` | `psk_dhe_ke` |
| `cookie` | the cookie of a `HelloRetryRequest`, only in the second `ClientHello` |
| `pre_shared_key` | the identity, the obfuscated age, and the binder of a cached ticket, last |

| Suite | Cipher | Hash | Server key |
| --- | --- | --- | --- |
| `0x1302` | AES-256-GCM | SHA-384 | TLS 1.3 |
| `0x1301` | AES-128-GCM | SHA-256 | TLS 1.3 |
| `0x1303` | ChaCha20-Poly1305 | SHA-256 | TLS 1.3 |
| `0xc02c` | AES-256-GCM | SHA-384 | ECDSA |
| `0xc02b` | AES-128-GCM | SHA-256 | ECDSA |
| `0xcca9` | ChaCha20-Poly1305 | SHA-256 | ECDSA |
| `0xc030` | AES-256-GCM | SHA-384 | RSA |
| `0xc02f` | AES-128-GCM | SHA-256 | RSA |
| `0xcca8` | ChaCha20-Poly1305 | SHA-256 | RSA |

The session id is the one of a cached TLS 1.2 session without a ticket, and
32 random bytes otherwise. The binder is the `Finished` MAC of the binder key
of the ticket over the transcript up to the binders, so the `ClientHello` is
written with a zero binder first and the binder replaces it. The first
`ClientHello` goes out in a record with the version `0x0301`, and later
records carry `0x0303`.

## TLS 1.3

```mermaid
sequenceDiagram
    participant C as Stream
    participant S as server
    C->>S: ClientHello
    alt HelloRetryRequest
        S->>C: ServerHello with the retry random
        C->>S: ChangeCipherSpec, second ClientHello
    end
    S->>C: ServerHello
    Note over C: handshake keys
    S->>C: EncryptedExtensions
    opt full handshake
        S->>C: CertificateRequest, optional
        S->>C: Certificate
        S->>C: CertificateVerify
    end
    S->>C: Finished
    Note over C: application keys of the server
    C->>S: ChangeCipherSpec
    C->>S: Certificate, empty, when requested
    C->>S: Finished
    Note over C: application keys of the client
    S->>C: NewSessionTicket, any time later
```

Each TLS 1.3 message that carries extensions is checked the same way. An
extension that the client did not send is `Error::UnsupportedExtension`,
where `server_name` counts as not sent for an IP address and `cookie` as
sent, and an extension that the client sent but the message may not carry is
`Error::IllegalParameter`.

| Message | Extensions it may carry |
| --- | --- |
| `HelloRetryRequest` | `key_share`, `cookie`, `supported_versions` |
| `ServerHello` | `key_share`, `pre_shared_key`, `supported_versions` |
| `EncryptedExtensions` | `server_name`, `supported_groups` |
| `Certificate` entry | `status_request` |

A `ServerHello` whose random is the fixed value of RFC 8446 is a
`HelloRetryRequest`. It must echo the session id, select TLS 1.3 and a
TLS 1.3 suite, and ask for a group other than the one offered or carry a
cookie. The
transcript is replaced by a `message_hash` message over the first
`ClientHello`, a new share is drawn when a group was asked for, and a ticket
whose hash differs from the suite is dropped. The client sends a
`ChangeCipherSpec` before the second `ClientHello`, and the second
`ServerHello` must select the same suite and must not be another retry.

The `ServerHello` must echo the session id, select a TLS 1.3 suite, and
answer the group of the share. `pre_shared_key` must select identity 0 of a ticket with
the hash of the suite, and a full handshake follows when it is absent. The
secrets follow RFC 8446. The early secret is HKDF-Extract of the ticket key,
or of zeros, the handshake secret mixes in the shared secret of the key
exchange, and the master secret mixes in zeros. `schedule::expand_label` and
`derive_secret` build the labels with the prefix `tls13 `, and
`traffic_keys` expands each traffic secret into a key and a 12-byte IV.

In a full handshake a `CertificateRequest` may come first, and the client
answers it with a `Certificate` that holds the request context and no
certificate. The `Certificate` must have an empty request context and at
least one entry. The chain is checked
when `Config` holds anchors, and the `CertificateVerify` signature is checked
with the leaf key over 64 spaces, `TLS 1.3, server CertificateVerify`, a zero
byte, and the transcript hash. A PKCS#1 v1.5 scheme there is
`Error::IllegalParameter`.

The server `Finished` is compared with the expected MAC without an early
exit. The client then sends its `ChangeCipherSpec` unless it sent one before
the second `ClientHello`, its `Finished` under the client handshake keys,
saves the group as the hint of the server, removes the TLS 1.2 session of
the server, and installs the application keys of both directions. Before the
keys of a direction change, no part of a handshake message may wait in the
buffer.

The server may send up to two `ChangeCipherSpec` records during the
handshake, which `next13` drops, and a third is
`Error::UnexpectedMessage`. After the handshake, a `NewSessionTicket` with a
lifetime above 0 becomes a ticket whose key is expanded from the resumption
secret with the nonce of the message. A `KeyUpdate` replaces the server
traffic secret with its `traffic upd` expansion, and when it asks for an
update in return, the client sends a `KeyUpdate` of its own and replaces its
secret the same way. A `KeyUpdate` whose request is neither 0 nor 1 is
`Error::IllegalParameter`, and one that more handshake bytes follow in its
record is `Error::UnexpectedMessage`. The client also updates its own keys when its record
count reaches the limit of the cipher, 2^24 for AES-GCM.

## TLS 1.2

```mermaid
sequenceDiagram
    participant C as Stream
    participant S as server
    C->>S: ClientHello
    S->>C: ServerHello
    alt resumption
        S->>C: NewSessionTicket, when acknowledged
        S->>C: ChangeCipherSpec, Finished
        C->>S: ChangeCipherSpec, Finished
    else full handshake
        S->>C: Certificate
        S->>C: CertificateStatus, when acknowledged
        S->>C: ServerKeyExchange
        S->>C: CertificateRequest, optional
        S->>C: ServerHelloDone
        C->>S: Certificate, empty, when requested
        C->>S: ClientKeyExchange
        C->>S: ChangeCipherSpec, Finished
        S->>C: NewSessionTicket, when acknowledged
        S->>C: ChangeCipherSpec, Finished
    end
```

A `ServerHello` without `supported_versions` selects TLS 1.2, and a version
below TLS 1.2 is `Error::ProtocolVersion`. The last 8 bytes of the server
random must not be either downgrade sentinel of RFC 8446, the suite must be
one of the 6 TLS 1.2 suites, the extensions must be ones the client sent or
`renegotiation_info`, which answers the signalling suite and must be empty,
and `ec_point_formats` must include the uncompressed form. A `ServerHello` that follows a `HelloRetryRequest` may not
select TLS 1.2.

The handshake resumes when the server echoes a nonempty session id equal to
the one sent. The cached session must have the same suite and the same
extended master secret choice, its master secret makes the keys, and a
`Finished` that does not decrypt removes the session from the cache. A full
handshake reads the certificates, a `CertificateStatus` only when the server
acknowledged `status_request`, and an ECDHE `ServerKeyExchange` with a named
group, whose signature scheme must be RSA for an RSA suite and ECDSA or
Ed25519 for an ECDSA suite. The chain is checked, and the signature is
checked with the leaf key over both randoms and the parameters. The client
sends an empty `Certificate` when a `CertificateRequest` came, then its share
in `ClientKeyExchange`.

The master secret is the PRF of the premaster secret with the label
`extended master secret` over the session hash when the server acknowledged
`extended_master_secret`, and with `master secret` over both randoms
otherwise. `schedule::prf` is P_hash of RFC 5246 over HMAC with the hash of
the suite. After the last block it overwrites the leftover HMAC chain and the
truncated tail with zeros through `fill(0)` plus `black_box`. The key block
gives the client key, the server key, the client IV, the server IV, and for
AES-GCM 8 more bytes that start the explicit nonces.
The session id, the ticket of a `NewSessionTicket`, the master secret, and
the choice of extended master secret are saved as the TLS 1.2 session of the
server. After the handshake a `HelloRequest` is answered with the warning
alert `no_renegotiation`, and a TLS 1.2 connection that reaches the record
limit fails with `Error::Internal`.

## Signatures

`verify_signature` parses the leaf with `hc_x509::Certificate::parse` and
calls `verify_signature` of the certificate with the algorithms of the
scheme. TLS 1.3 binds a scheme to one curve, so it tries only the first
algorithm, the one of the named curve. TLS 1.2 tries each algorithm of the
scheme and skips one whose key type does not match the certificate, so an
ECDSA scheme passes with a key on either curve.

## Alerts and errors

`Error` names the reason a handshake or a record failed, and each variant
except `AlertReceived` has the alert that the client sends before it gives
up.

| Error | Alert |
| --- | --- |
| `Decode`, `MessageTooLarge` | 50, `decode_error` |
| `UnexpectedMessage` | 10, `unexpected_message` |
| `IllegalParameter`, `Downgrade` | 47, `illegal_parameter` |
| `UnsupportedExtension` | 110, `unsupported_extension` |
| `HandshakeFailure` | 40, `handshake_failure` |
| `ProtocolVersion` | 70, `protocol_version` |
| `BadRecordMac` | 20, `bad_record_mac` |
| `RecordOverflow` | 22, `record_overflow` |
| `NoCertificate`, `Certificate` | 42, `bad_certificate` |
| `BadSignature`, `BadFinished` | 51, `decrypt_error` |
| `Random`, `Internal` | 80, `internal_error` |

The alert is sealed with the keys of the moment. `Stream` returns the error
as an `io::Error` of kind `InvalidData` and refuses every later read and
write. A `close_notify` received after the handshake ends the stream, and
the next read returns 0, while one received during the handshake fails it
with `Error::AlertReceived(0)`. A warning alert is ignored in TLS 1.2, and in
TLS 1.3 only `user_canceled` is, while any other alert fails the stream with
`Error::AlertReceived`. An end of the stream without `close_notify` is an
`io::Error` of kind `UnexpectedEof`. `Stream::send_close_notify` sends the
warning alert `close_notify` once, and a write after it is an `io::Error` of
kind `BrokenPipe`.

## httpload

`execute` in `crates/tools/net/src/httpload/engine.rs` calls `tls_setup` once
when the URL scheme is `https`, and every worker thread receives a clone of
the `TlsSetup`, which holds an `Arc<Config>` and the `ServerName`. So all
workers share one session cache, and a worker that opens a new connection
resumes the session of an earlier one.

```mermaid
sequenceDiagram
    participant Execute as execute
    participant Setup as tls_setup
    participant Worker as worker thread
    participant Conn as TlsConn::connect
    Execute->>Setup: URL scheme is https
    alt insecure flag set
        Setup->>Setup: Config::insecure()
    else insecure flag not set
        Setup->>Setup: Config::new(&hc_roots::TLS_SERVER_ROOTS)
    end
    Setup-->>Execute: TlsSetup
    Execute->>Worker: tls.clone()
    Worker->>Conn: address, TlsSetup, timeout
    Conn->>Conn: Stream::new(config.clone(), name.clone(), tcp)
```

`tls_setup` takes an IPv4 or IPv6 host as `ServerName::Ip` and any other host
through `ServerName::parse`. `TlsConn::connect` opens the TCP connection and
wraps it in a `Stream`, whose handshake runs during the first request.

## Tests

`crates/tools/tls/tests/stream_test.rs` drives a `Stream` against a server
written in the test file. The server, `Peer`, runs on a thread at the other
end of a `UnixStream` pair. It builds every message by hand, derives the
TLS 1.3 key schedule and the TLS 1.2 PRF from the HMAC of `hc-tls-provider`,
and seals its records with the AEADs of the provider, so a test can send any
message, extension, or record that the client must refuse. The client runs
with `Config::insecure()`, and the server sends `tests/data/server.der`, a
self-signed P-256 certificate for `flag.ctf.example`. Its `CertificateVerify`
is an ECDSA signature with the nonce 1, whose `s` is the hash plus the
constant `R_TIMES_KEY` modulo the order of the curve, so the client checks a
real signature with the key of that certificate.

`schedule.rs` checks that `wipe_secret` leaves a buffer of zeros and that a
truncated PRF keeps its shorter OKM.

| Group | Checks |
| --- | --- |
| Data | the three TLS 1.3 suites and the three TLS 1.2 suites carry data both ways, with and without the extended master secret, a write larger than one record splits into records of 16384 bytes, and a read collects data sent across several records |
| `Stream` | `protocol_version` before and after each handshake, and `get_ref` and `get_mut` |
| ClientHello | the nine suites and the renegotiation SCSV, the three groups, one X25519 key share, both versions, and the server name, which an IP address leaves out |
| Resumption | the TLS 1.3 ticket as the PSK identity, its binder, `age_add` in the ticket age, a ticket of lifetime 0, a ticket offered once, and TLS 1.2 resumption by session id, by session ticket, and with a renewed ticket |
| HelloRetryRequest | a retry for secp256r1, the echo of its cookie, the next connection starting with secp256r1, and a retry for the offered group |
| Extensions | the rule of the table above for each message, including a server name and supported groups in EncryptedExtensions, an OCSP response in a certificate entry, and a signed certificate timestamp there |
| Handshake failures | a wrong Finished, a wrong `CertificateVerify`, an unoffered suite in both versions, a ServerHello without the session id echo, an empty certificate, the empty certificate that answers a `CertificateRequest`, and the downgrade sentinel |
| Records | a record above 18432 bytes before the keys, a TLS 1.3 record above 16640 bytes, decrypted data above 16384 bytes, inner plaintext padded past 16385 bytes and to 16385 bytes, a protected ChangeCipherSpec, and a handshake message above 65535 bytes |
| KeyUpdate | the answer to `update_requested`, data after the update, a request above 1, and more handshake data after it in the same record |
| Alerts and closing | `close_notify` from the server, `user_canceled` in TLS 1.3, a fatal alert, `send_close_notify` and a write after it, an end of the stream during the handshake, a read after a failed handshake, and the `no_renegotiation` warning that answers a TLS 1.2 HelloRequest |
