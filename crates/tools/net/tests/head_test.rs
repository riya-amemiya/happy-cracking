use hc_net::httpload::head::{self, Head, Malformed};

type Parsed = Result<Option<(Head, Vec<(Vec<u8>, Vec<u8>)>)>, Malformed>;

fn parse(buf: &[u8], max_headers: usize) -> Parsed {
    let mut headers = Vec::new();
    head::parse(buf, max_headers, |name, value| {
        headers.push((name.to_vec(), value.to_vec()));
    })
    .map(|parsed| parsed.map(|head| (head, headers)))
}

fn header(name: &[u8], value: &[u8]) -> (Vec<u8>, Vec<u8>) {
    (name.to_vec(), value.to_vec())
}

#[test]
fn parses_status_line_and_headers() {
    let buf = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: keep-alive\r\n\r\nok";
    let (head, headers) = parse(buf, 96).unwrap().unwrap();
    assert_eq!(
        head,
        Head {
            version: 1,
            status: 200,
            len: buf.len() - 2,
        }
    );
    assert_eq!(
        headers,
        [
            header(b"Content-Length", b"2"),
            header(b"Connection", b"keep-alive")
        ]
    );
}

#[test]
fn reports_http_1_0_as_version_0() {
    let (head, _) = parse(b"HTTP/1.0 404 Not Found\r\n\r\n", 96)
        .unwrap()
        .unwrap();
    assert_eq!((head.version, head.status), (0, 404));
}

#[test]
fn every_prefix_of_a_head_is_incomplete() {
    let buf = b"HTTP/1.1 302 Found\r\nLocation: /next\r\nX-Empty:\r\n\r\n";
    for end in 0..buf.len() {
        assert_eq!(parse(&buf[..end], 96), Ok(None), "{end}");
    }
    assert!(parse(buf, 96).unwrap().is_some());
}

#[test]
fn skips_empty_lines_before_the_status_line() {
    let buf = b"\r\n\nHTTP/1.1 200 OK\r\n\r\n";
    let (head, _) = parse(buf, 96).unwrap().unwrap();
    assert_eq!(head.len, buf.len());
}

#[test]
fn accepts_bare_line_feeds() {
    let buf = b"HTTP/1.1 200 OK\nServer: hc\n\n";
    let (head, headers) = parse(buf, 96).unwrap().unwrap();
    assert_eq!(head.len, buf.len());
    assert_eq!(headers, [header(b"Server", b"hc")]);
}

#[test]
fn accepts_a_status_line_without_a_reason() {
    let (head, _) = parse(b"HTTP/1.1 204\r\n\r\n", 96).unwrap().unwrap();
    assert_eq!(head.status, 204);
}

#[test]
fn trims_spaces_and_tabs_around_values() {
    let (_, headers) = parse(b"HTTP/1.1 200 OK\r\nX-A: \t one\ttwo \t\r\n\r\n", 96)
        .unwrap()
        .unwrap();
    assert_eq!(headers, [header(b"X-A", b"one\ttwo")]);
}

#[test]
fn keeps_empty_values() {
    let (_, headers) = parse(b"HTTP/1.1 200 OK\r\nX-A:\r\nX-B:   \r\n\r\n", 96)
        .unwrap()
        .unwrap();
    assert_eq!(headers, [header(b"X-A", b""), header(b"X-B", b"")]);
}

#[test]
fn accepts_bytes_above_ascii_in_reason_and_values() {
    let (_, headers) = parse(b"HTTP/1.1 200 \xff\xfe\r\nX-A: \x80\xff\r\n\r\n", 96)
        .unwrap()
        .unwrap();
    assert_eq!(headers, [header(b"X-A", b"\x80\xff")]);
}

#[test]
fn reads_values_longer_than_one_word() {
    let (_, headers) = parse(
        b"HTTP/1.1 200 OK\r\nDate: Wed, 16 Dec 2026 09:53:28 GMT\r\n\r\n",
        96,
    )
    .unwrap()
    .unwrap();
    assert_eq!(headers, [header(b"Date", b"Wed, 16 Dec 2026 09:53:28 GMT")]);
}

#[test]
fn rejects_other_versions() {
    assert_eq!(parse(b"HTTP/1.2 200 OK\r\n\r\n", 96), Err(Malformed));
    assert_eq!(parse(b"HTTP/2.0 200 OK\r\n\r\n", 96), Err(Malformed));
    assert_eq!(parse(b"HTTX", 96), Err(Malformed));
}

#[test]
fn rejects_a_status_that_is_not_three_digits() {
    assert_eq!(parse(b"HTTP/1.1 20x OK\r\n\r\n", 96), Err(Malformed));
    assert_eq!(parse(b"HTTP/1.1 2000 OK\r\n\r\n", 96), Err(Malformed));
    assert_eq!(parse(b"HTTP/1.1  200 OK\r\n\r\n", 96), Err(Malformed));
}

#[test]
fn rejects_control_bytes_in_values() {
    assert_eq!(
        parse(b"HTTP/1.1 200 OK\r\nX-A: a\x00b\r\n\r\n", 96),
        Err(Malformed)
    );
    assert_eq!(
        parse(b"HTTP/1.1 200 OK\r\nX-A: abcdefgh\x7f\r\n\r\n", 96),
        Err(Malformed)
    );
    assert_eq!(parse(b"HTTP/1.1 200 \x01\r\n\r\n", 96), Err(Malformed));
}

#[test]
fn rejects_a_space_before_the_colon() {
    assert_eq!(
        parse(b"HTTP/1.1 200 OK\r\nX-A : b\r\n\r\n", 96),
        Err(Malformed)
    );
}

#[test]
fn rejects_folded_lines() {
    assert_eq!(
        parse(b"HTTP/1.1 200 OK\r\nX-A: b\r\n c\r\n\r\n", 96),
        Err(Malformed)
    );
}

#[test]
fn rejects_a_carriage_return_without_a_line_feed() {
    assert_eq!(parse(b"HTTP/1.1 200 OK\rX", 96), Err(Malformed));
    assert_eq!(
        parse(b"HTTP/1.1 200 OK\r\nX-A: b\rc\r\n\r\n", 96),
        Err(Malformed)
    );
}

#[test]
fn takes_as_many_headers_as_the_limit() {
    let (_, headers) = parse(b"HTTP/1.1 200 OK\r\nA: 1\r\nB: 2\r\n\r\n", 2)
        .unwrap()
        .unwrap();
    assert_eq!(headers.len(), 2);
}

#[test]
fn rejects_more_headers_than_the_limit() {
    assert_eq!(
        parse(b"HTTP/1.1 200 OK\r\nA: 1\r\nB: 2\r\nC: 3\r\n\r\n", 2),
        Err(Malformed)
    );
}
