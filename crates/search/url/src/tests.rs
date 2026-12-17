use std::borrow::Cow;

use hc_ucd::{BIDI_AL, BIDI_AN, BIDI_R, GT_M};

use super::*;

const BASE: &str = "https://example.com/a/b/c?x#y";

fn parsed(input: &str) -> Url {
    Url::parse(input).unwrap_or_else(|error| panic!("{input}: {error}"))
}

fn href(input: &str) -> Option<String> {
    Url::parse(input).ok().map(|url| url.to_string())
}

fn error(input: &str) -> Option<ParseError> {
    Url::parse(input).err()
}

fn joined(base: &str, input: &str) -> Option<String> {
    parsed(base).join(input).ok().map(|url| url.to_string())
}

fn join_error(base: &str, input: &str) -> Option<ParseError> {
    parsed(base).join(input).err()
}

fn ascii(domain: &str) -> Option<String> {
    let mut out = String::new();
    idna::to_ascii(domain, &mut out).then_some(out)
}

fn encoded(label: &str) -> Option<String> {
    let mut out = String::new();
    punycode::encode(label, &mut out).map(|()| out)
}

fn punycode_host(label: &str) -> String {
    format!("http://xn--{}.com/", encoded(label).unwrap_or_default())
}

fn code_points() -> impl Iterator<Item = char> {
    (0..=0x0010_ffff).filter_map(char::from_u32)
}

#[test]
fn parse_splits_a_url_into_its_components() {
    let url = parsed("https://user:pass@example.com:8443/a/b?x=1#f");
    assert_eq!(url.as_str(), "https://user:pass@example.com:8443/a/b?x=1#f");
    assert_eq!(url.scheme(), "https");
    assert_eq!(url.username(), "user");
    assert_eq!(url.password(), Some("pass"));
    assert_eq!(url.host_str(), Some("example.com"));
    assert_eq!(url.port(), Some(8443));
    assert_eq!(url.path(), "/a/b");
    assert_eq!(url.query(), Some("x=1"));
    assert_eq!(url.fragment(), Some("f"));
}

#[test]
fn parse_leaves_absent_components_empty() {
    let url = parsed("http://example.com");
    assert_eq!(url.as_str(), "http://example.com/");
    assert_eq!(url.username(), "");
    assert_eq!(url.password(), None);
    assert_eq!(url.port(), None);
    assert_eq!(url.path(), "/");
    assert_eq!(url.query(), None);
    assert_eq!(url.fragment(), None);
}

#[test]
fn parse_keeps_an_empty_query_and_an_empty_fragment() {
    let url = parsed("http://h/?#");
    assert_eq!(url.as_str(), "http://h/?#");
    assert_eq!(url.query(), Some(""));
    assert_eq!(url.fragment(), Some(""));
}

#[test]
fn url_displays_its_text() {
    assert_eq!(
        format!("{}", parsed("HTTP://EXAMPLE.COM")),
        "http://example.com/"
    );
}

#[test]
fn parse_drops_the_default_port_of_a_scheme() {
    assert_eq!(href("http://h:80/").as_deref(), Some("http://h/"));
    assert_eq!(href("ws://h:80").as_deref(), Some("ws://h/"));
    assert_eq!(
        href("https://example.com:443/").as_deref(),
        Some("https://example.com/")
    );
    assert_eq!(href("wss://h:443/x").as_deref(), Some("wss://h/x"));
    assert_eq!(href("ftp://h:21/").as_deref(), Some("ftp://h/"));
}

#[test]
fn parse_keeps_a_port_that_is_the_default_of_another_scheme() {
    assert_eq!(parsed("http://h:443/").port(), Some(443));
    assert_eq!(parsed("foo://h:80/").port(), Some(80));
}

#[test]
fn port_or_known_default_falls_back_to_the_port_of_the_scheme() {
    assert_eq!(parsed("http://h/").port_or_known_default(), Some(80));
    assert_eq!(parsed("ws://h/").port_or_known_default(), Some(80));
    assert_eq!(parsed("https://h/").port_or_known_default(), Some(443));
    assert_eq!(parsed("wss://h/").port_or_known_default(), Some(443));
    assert_eq!(parsed("ftp://h/").port_or_known_default(), Some(21));
    assert_eq!(parsed("foo://h/").port_or_known_default(), None);
    assert_eq!(parsed("file:///x").port_or_known_default(), None);
}

#[test]
fn port_or_known_default_returns_the_port_of_the_url() {
    assert_eq!(
        parsed("https://h:8443/").port_or_known_default(),
        Some(8443)
    );
}

#[test]
fn parse_reads_a_port_with_leading_zeros_and_ignores_an_empty_port() {
    assert_eq!(href("http://h:0080/").as_deref(), Some("http://h/"));
    assert_eq!(href("http://h:08080/").as_deref(), Some("http://h:8080/"));
    assert_eq!(href("http://h:/").as_deref(), Some("http://h/"));
    assert_eq!(parsed("http://h:65535/").port(), Some(65535));
}

#[test]
fn parse_refuses_a_port_that_is_no_number_below_65536() {
    assert_eq!(error("http://h:65536/"), Some(ParseError::InvalidPort));
    assert_eq!(error("http://h:99999/"), Some(ParseError::InvalidPort));
    assert_eq!(error("http://h:8a/"), Some(ParseError::InvalidPort));
    assert_eq!(error("http://h:-1/"), Some(ParseError::InvalidPort));
}

#[test]
fn parse_lowercases_the_scheme_and_the_host() {
    assert_eq!(
        href("HTTP://EXAMPLE.COM/Path").as_deref(),
        Some("http://example.com/Path")
    );
}

#[test]
fn parse_reads_digits_plus_minus_and_dot_in_a_scheme() {
    assert_eq!(parsed("a1+-.b:x").scheme(), "a1+-.b");
}

#[test]
fn parse_trims_spaces_and_controls_and_removes_tabs_and_line_breaks() {
    assert_eq!(
        href(" \u{1}http://exa\tmple.com/a\nb\r \u{1f}").as_deref(),
        Some("http://example.com/ab")
    );
}

#[test]
fn parse_removes_dot_segments_from_a_path() {
    assert_eq!(href("http://h/a/./b/../c").as_deref(), Some("http://h/a/c"));
    assert_eq!(href("http://h/a/b/..").as_deref(), Some("http://h/a/"));
    assert_eq!(href("http://h/a/.").as_deref(), Some("http://h/a/"));
    assert_eq!(href("http://h/../../x").as_deref(), Some("http://h/x"));
}

#[test]
fn parse_reads_percent_encoded_dots_as_dot_segments() {
    assert_eq!(
        href("http://h/a/%2e/b/%2E%2e/c").as_deref(),
        Some("http://h/a/c")
    );
    assert_eq!(href("http://h/a/.%2E").as_deref(), Some("http://h/"));
}

#[test]
fn parse_reads_a_backslash_as_a_slash_under_a_special_scheme() {
    assert_eq!(href("http:\\\\h\\a\\b").as_deref(), Some("http://h/a/b"));
}

#[test]
fn parse_keeps_a_backslash_in_the_path_of_another_scheme() {
    assert_eq!(href("foo://h/a\\b").as_deref(), Some("foo://h/a\\b"));
}

#[test]
fn parse_reads_a_host_after_a_special_scheme_with_any_number_of_slashes() {
    assert_eq!(href("http:x").as_deref(), Some("http://x/"));
    assert_eq!(href("http:/x").as_deref(), Some("http://x/"));
    assert_eq!(href("http:///x").as_deref(), Some("http://x/"));
}

#[test]
fn parse_percent_encodes_the_path_the_query_and_the_fragment() {
    assert_eq!(
        href("http://h/a b?c d#e f").as_deref(),
        Some("http://h/a%20b?c%20d#e%20f")
    );
    assert_eq!(
        href("http://h/{x}`").as_deref(),
        Some("http://h/%7Bx%7D%60")
    );
    assert_eq!(href("http://h/#a`b").as_deref(), Some("http://h/#a%60b"));
    assert_eq!(
        href("http://h/\u{e9}?\u{e9}#\u{e9}").as_deref(),
        Some("http://h/%C3%A9?%C3%A9#%C3%A9")
    );
}

#[test]
fn parse_percent_encodes_an_apostrophe_in_the_query_of_a_special_scheme_only() {
    assert_eq!(href("http://h/?a'b").as_deref(), Some("http://h/?a%27b"));
    assert_eq!(href("foo://h/?a'b").as_deref(), Some("foo://h/?a'b"));
}

#[test]
fn parse_keeps_the_percent_signs_of_the_input() {
    assert_eq!(
        href("http://h/%7e%zz%").as_deref(),
        Some("http://h/%7e%zz%")
    );
}

#[test]
fn parse_percent_encodes_the_credentials() {
    let url = parsed("http://us er:p@ss@h/");
    assert_eq!(url.as_str(), "http://us%20er:p%40ss@h/");
    assert_eq!(url.username(), "us%20er");
    assert_eq!(url.password(), Some("p%40ss"));
}

#[test]
fn parse_drops_empty_credentials() {
    assert_eq!(href("http://@h/").as_deref(), Some("http://h/"));
    assert_eq!(href("http://:@h/").as_deref(), Some("http://h/"));
    assert_eq!(href("http://u:@h/").as_deref(), Some("http://u@h/"));
}

#[test]
fn parse_keeps_a_password_without_a_username() {
    let url = parsed("http://:p@h/");
    assert_eq!(url.as_str(), "http://:p@h/");
    assert_eq!(url.username(), "");
    assert_eq!(url.password(), Some("p"));
}

#[test]
fn parse_refuses_an_empty_host_under_a_special_scheme() {
    assert_eq!(error("http://"), Some(ParseError::EmptyHost));
    assert_eq!(error("http:///"), Some(ParseError::EmptyHost));
    assert_eq!(error("http://?q"), Some(ParseError::EmptyHost));
    assert_eq!(error("http://user@/"), Some(ParseError::EmptyHost));
    assert_eq!(error("http://:80/"), Some(ParseError::EmptyHost));
}

#[test]
fn parse_refuses_a_port_or_credentials_without_a_host_under_another_scheme() {
    assert_eq!(error("foo://:80/"), Some(ParseError::EmptyHost));
    assert_eq!(error("foo://u@/"), Some(ParseError::EmptyHost));
}

#[test]
fn parse_refuses_a_relative_reference_without_a_base() {
    assert_eq!(error(""), Some(ParseError::RelativeUrlWithoutBase));
    assert_eq!(error("//h/"), Some(ParseError::RelativeUrlWithoutBase));
    assert_eq!(error("/path"), Some(ParseError::RelativeUrlWithoutBase));
    assert_eq!(error("?q"), Some(ParseError::RelativeUrlWithoutBase));
    assert_eq!(error("1a:x"), Some(ParseError::RelativeUrlWithoutBase));
}

#[test]
fn parse_error_displays_its_message() {
    assert_eq!(ParseError::EmptyHost.to_string(), "empty host");
    assert_eq!(
        ParseError::IdnaError.to_string(),
        "invalid international domain name"
    );
    assert_eq!(ParseError::InvalidPort.to_string(), "invalid port number");
    assert_eq!(
        ParseError::InvalidIpv4Address.to_string(),
        "invalid IPv4 address"
    );
    assert_eq!(
        ParseError::InvalidIpv6Address.to_string(),
        "invalid IPv6 address"
    );
    assert_eq!(
        ParseError::InvalidDomainCharacter.to_string(),
        "invalid domain character"
    );
    assert_eq!(
        ParseError::RelativeUrlWithoutBase.to_string(),
        "relative URL without a base"
    );
    assert_eq!(
        ParseError::RelativeUrlWithCannotBeABaseBase.to_string(),
        "relative URL with a cannot-be-a-base base"
    );
    assert_eq!(
        ParseError::Overflow.to_string(),
        "URLs more than 4 GB are not supported"
    );
}

#[test]
fn parse_error_is_an_error_without_a_source() {
    assert!(std::error::Error::source(&ParseError::EmptyHost).is_none());
}

#[test]
fn host_returns_the_domain_of_a_url() {
    assert_eq!(
        parsed("http://Example.com/").host(),
        Some(Host::Domain("example.com"))
    );
}

#[test]
fn host_returns_the_address_of_an_ipv4_host() {
    let url = parsed("http://0x7f.1/");
    assert_eq!(url.host(), Some(Host::Ipv4(Ipv4Addr::LOCALHOST)));
    assert_eq!(url.host_str(), Some("127.0.0.1"));
}

#[test]
fn host_returns_the_address_of_an_ipv6_host() {
    let url = parsed("http://[::1]:8080/");
    assert_eq!(url.host(), Some(Host::Ipv6(Ipv6Addr::LOCALHOST)));
    assert_eq!(url.host_str(), Some("[::1]"));
    assert_eq!(url.port(), Some(8080));
}

#[test]
fn host_returns_none_for_a_url_without_a_host() {
    assert_eq!(parsed("mailto:a@b").host(), None);
    assert_eq!(parsed("foo:/x").host(), None);
    assert_eq!(parsed("file:///x").host(), None);
}

#[test]
fn parse_reads_an_ipv4_address_in_decimal_octal_and_hexadecimal() {
    assert_eq!(
        href("http://192.168.0.1/").as_deref(),
        Some("http://192.168.0.1/")
    );
    assert_eq!(href("http://0x7f.1/").as_deref(), Some("http://127.0.0.1/"));
    assert_eq!(
        href("http://017700000001/").as_deref(),
        Some("http://127.0.0.1/")
    );
    assert_eq!(href("http://0x/").as_deref(), Some("http://0.0.0.0/"));
}

#[test]
fn parse_spreads_the_last_part_of_an_ipv4_address_over_the_missing_parts() {
    assert_eq!(href("http://1.2.3/").as_deref(), Some("http://1.2.0.3/"));
    assert_eq!(
        href("http://4294967295/").as_deref(),
        Some("http://255.255.255.255/")
    );
}

#[test]
fn parse_drops_one_trailing_dot_of_an_ipv4_address() {
    assert_eq!(href("http://1.2.3.4./").as_deref(), Some("http://1.2.3.4/"));
}

#[test]
fn parse_refuses_an_ipv4_address_with_a_part_out_of_range() {
    assert_eq!(
        error("http://4294967296/"),
        Some(ParseError::InvalidIpv4Address)
    );
    assert_eq!(
        error("http://256.1.1.1/"),
        Some(ParseError::InvalidIpv4Address)
    );
    assert_eq!(
        error("http://1.2.3.08/"),
        Some(ParseError::InvalidIpv4Address)
    );
    assert_eq!(
        error("http://1.2.3.4.5/"),
        Some(ParseError::InvalidIpv4Address)
    );
}

#[test]
fn parse_reads_a_host_whose_last_label_is_no_number_as_a_domain() {
    assert_eq!(
        parsed("http://example.1com/").host(),
        Some(Host::Domain("example.1com"))
    );
    assert_eq!(
        parsed("http://1.2.3.4.example/").host(),
        Some(Host::Domain("1.2.3.4.example"))
    );
}

#[test]
fn parse_writes_an_ipv6_address_in_lowercase_with_its_first_longest_run_of_zeros_compressed() {
    assert_eq!(
        href("http://[2001:DB8:0:0:0:0:0:1]/").as_deref(),
        Some("http://[2001:db8::1]/")
    );
    assert_eq!(
        href("http://[1:0:0:2:0:0:0:3]/").as_deref(),
        Some("http://[1:0:0:2::3]/")
    );
    assert_eq!(
        href("http://[1:0:0:2:3:0:0:4]/").as_deref(),
        Some("http://[1::2:3:0:0:4]/")
    );
    assert_eq!(
        href("http://[0:0:0:0:0:0:0:0]/").as_deref(),
        Some("http://[::]/")
    );
    assert_eq!(href("http://[1::]/").as_deref(), Some("http://[1::]/"));
}

#[test]
fn parse_writes_a_single_zero_piece_of_an_ipv6_address_in_full() {
    assert_eq!(
        href("http://[1:0:2:3:4:5:6:7]/").as_deref(),
        Some("http://[1:0:2:3:4:5:6:7]/")
    );
}

#[test]
fn parse_reads_an_ipv4_address_at_the_end_of_an_ipv6_address() {
    assert_eq!(
        href("http://[::ffff:192.168.0.1]/").as_deref(),
        Some("http://[::ffff:c0a8:1]/")
    );
    assert_eq!(
        href("http://[1:2:3:4:5:6:1.2.3.4]/").as_deref(),
        Some("http://[1:2:3:4:5:6:102:304]/")
    );
}

#[test]
fn parse_refuses_a_malformed_ipv6_address() {
    for host in [
        "[::1",
        "[::1]x",
        "[1::2::3]",
        "[1:2:3]",
        "[:1]",
        "[1:]",
        "[g::]",
        "[12345::]",
        "[1:2:3:4:5:6:7:8:9]",
        "[::1.2.3]",
        "[::.1.2.3]",
        "[::01.2.3.4]",
        "[::1.2.3.256]",
        "[1:2:3:4:5:6:7:1.2.3.4]",
    ] {
        assert_eq!(
            error(&format!("http://{host}/")),
            Some(ParseError::InvalidIpv6Address),
            "{host}"
        );
    }
}

#[test]
fn parse_reads_an_ipv6_host_under_another_scheme() {
    assert_eq!(
        parsed("foo://[::1]/x").host(),
        Some(Host::Ipv6(Ipv6Addr::LOCALHOST))
    );
}

#[test]
fn parse_writes_a_label_outside_ascii_as_punycode() {
    assert_eq!(
        href("http://\u{e9}xample.com/").as_deref(),
        Some("http://xn--xample-9ua.com/")
    );
    assert_eq!(
        href("http://\u{65e5}\u{672c}\u{8a9e}.jp/").as_deref(),
        Some("http://xn--wgv71a119e.jp/")
    );
    assert_eq!(
        href("http://\u{645}\u{62b}\u{627}\u{644}.com/").as_deref(),
        Some("http://xn--mgbh0fb.com/")
    );
}

#[test]
fn parse_maps_a_host_with_the_idna_mapping_table() {
    assert_eq!(
        href("http://\u{ff45}xample.com/").as_deref(),
        Some("http://example.com/")
    );
    assert_eq!(
        href("http://ex\u{ad}ample.com/").as_deref(),
        Some("http://example.com/")
    );
    assert_eq!(href("http://a\u{3002}b/").as_deref(), Some("http://a.b/"));
    assert_eq!(
        href("http://\u{c9}.com/").as_deref(),
        Some("http://xn--9ca.com/")
    );
}

#[test]
fn parse_keeps_a_deviation_character() {
    assert_eq!(
        href("http://\u{df}.de/").as_deref(),
        Some("http://xn--zca.de/")
    );
}

#[test]
fn parse_normalizes_a_host_to_nfc() {
    assert_eq!(
        href("http://e\u{301}.com/").as_deref(),
        Some("http://xn--9ca.com/")
    );
}

#[test]
fn parse_keeps_a_valid_punycode_label_and_lowercases_it() {
    assert_eq!(
        href("http://xn--zca.de/").as_deref(),
        Some("http://xn--zca.de/")
    );
    assert_eq!(
        href("http://XN--ZCA.de/").as_deref(),
        Some("http://xn--zca.de/")
    );
    assert_eq!(
        href(&punycode_host("\u{e9}")).as_deref(),
        Some("http://xn--9ca.com/")
    );
}

#[test]
fn parse_keeps_a_punycode_label_beside_a_label_outside_ascii() {
    assert_eq!(
        href("http://xn--zca.\u{e9}/").as_deref(),
        Some("http://xn--zca.xn--9ca/")
    );
}

#[test]
fn parse_refuses_a_punycode_label_that_does_not_decode() {
    assert_eq!(error("http://xn--a.com/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://xn--0.pt/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://xn--/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://xn--a.\u{e9}/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_refuses_a_punycode_label_that_decodes_to_ascii() {
    assert_eq!(error("http://xn--abc-.com/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_refuses_a_punycode_label_that_decodes_to_another_punycode_label() {
    assert_eq!(
        error("http://xn--xn--a--gua.pt/"),
        Some(ParseError::IdnaError)
    );
}

#[test]
fn parse_refuses_a_punycode_label_that_decodes_to_text_outside_nfc() {
    assert_eq!(
        error(&punycode_host("e\u{301}")),
        Some(ParseError::IdnaError)
    );
}

#[test]
fn parse_refuses_a_punycode_label_that_decodes_to_a_mapped_code_point() {
    assert_eq!(
        error(&punycode_host("\u{ff45}")),
        Some(ParseError::IdnaError)
    );
}

#[test]
fn parse_refuses_a_label_that_starts_with_a_combining_mark() {
    assert_eq!(error("http://\u{301}a.com/"), Some(ParseError::IdnaError));
    assert_eq!(
        error("http://\u{5b0}\u{5d0}.com/"),
        Some(ParseError::IdnaError)
    );
    assert_eq!(
        error(&punycode_host("\u{301}a")),
        Some(ParseError::IdnaError)
    );
}

#[test]
fn parse_refuses_an_unassigned_code_point_in_a_host() {
    assert_eq!(error("http://\u{378}.com/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_accepts_a_zero_width_non_joiner_after_a_virama_or_between_joining_letters() {
    assert_eq!(
        href("http://\u{915}\u{94d}\u{200c}\u{937}.com/").as_deref(),
        Some("http://xn--11b2ezcs70k.com/")
    );
    assert_eq!(
        href("http://\u{628}\u{644}\u{200c}\u{628}.com/").as_deref(),
        Some("http://xn--ngba7fy07j.com/")
    );
}

#[test]
fn parse_refuses_a_zero_width_non_joiner_elsewhere() {
    assert_eq!(error("http://a\u{200c}b.com/"), Some(ParseError::IdnaError));
    assert_eq!(
        error("http://\u{633}\u{200c}.com/"),
        Some(ParseError::IdnaError)
    );
}

#[test]
fn parse_accepts_a_zero_width_joiner_only_after_a_virama() {
    assert_eq!(
        href("http://\u{915}\u{94d}\u{200d}.com/").as_deref(),
        Some("http://xn--11b6iy14e.com/")
    );
    assert_eq!(error("http://a\u{200d}b.com/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_accepts_a_right_to_left_label_that_ends_in_a_number_or_a_mark() {
    assert_eq!(
        href("http://\u{5d0}1.com/").as_deref(),
        Some("http://xn--1-zhc.com/")
    );
    assert_eq!(
        href("http://\u{5d0}\u{5b0}.com/").as_deref(),
        Some("http://xn--7cb7d.com/")
    );
}

#[test]
fn parse_refuses_a_label_that_mixes_reading_directions() {
    assert_eq!(error("http://\u{5d0}a.com/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://a\u{5d0}.com/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://a.xn--4db1/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_refuses_european_and_arabic_digits_in_one_right_to_left_label() {
    assert_eq!(
        error("http://\u{627}1\u{661}.com/"),
        Some(ParseError::IdnaError)
    );
}

#[test]
fn parse_checks_every_label_of_a_domain_that_has_a_right_to_left_label() {
    assert_eq!(error("http://1a.\u{5d0}/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://1a.xn--4db/"), Some(ParseError::IdnaError));
    assert_eq!(
        href("http://a1.xn--4db/").as_deref(),
        Some("http://a1.xn--4db/")
    );
    assert_eq!(
        href("http://xn--bcher-kva.\u{5d0}/").as_deref(),
        Some("http://xn--bcher-kva.xn--4db/")
    );
}

#[test]
fn parse_accepts_a_label_that_starts_with_a_digit_in_a_domain_without_a_right_to_left_label() {
    assert_eq!(
        href("http://1a.xn--zca/").as_deref(),
        Some("http://1a.xn--zca/")
    );
    assert_eq!(
        href("http://1a.\u{e9}/").as_deref(),
        Some("http://1a.xn--9ca/")
    );
}

#[test]
fn parse_percent_decodes_a_host_before_the_idna_mapping() {
    assert_eq!(
        href("http://%65xample.com/").as_deref(),
        Some("http://example.com/")
    );
    assert_eq!(
        href("http://%C3%A9.com/").as_deref(),
        Some("http://xn--9ca.com/")
    );
}

#[test]
fn parse_refuses_a_host_that_percent_decodes_to_bytes_outside_utf8() {
    assert_eq!(error("http://%ff.com/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_refuses_a_forbidden_character_in_a_domain() {
    assert_eq!(error("http://a b/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://a%2fb/"), Some(ParseError::IdnaError));
    assert_eq!(error("http://a%25b/"), Some(ParseError::IdnaError));
}

#[test]
fn parse_keeps_the_empty_labels_of_a_domain() {
    assert_eq!(href("http://a..b/").as_deref(), Some("http://a..b/"));
    assert_eq!(href("http://a.b./").as_deref(), Some("http://a.b./"));
    assert_eq!(href("http://\u{3002}com/").as_deref(), Some("http://.com/"));
}

#[test]
fn parse_keeps_hyphens_and_underscores_of_a_domain() {
    assert_eq!(href("http://-a-.com/").as_deref(), Some("http://-a-.com/"));
    assert_eq!(href("http://a_b.com/").as_deref(), Some("http://a_b.com/"));
}

#[test]
fn to_ascii_appends_to_the_text_it_is_given() {
    let mut out = String::from("http://");
    assert!(idna::to_ascii("\u{e9}.COM", &mut out));
    assert_eq!(out, "http://xn--9ca.com");
}

#[test]
fn to_ascii_lowercases_an_ascii_domain() {
    assert_eq!(ascii("EXAMPLE.Com").as_deref(), Some("example.com"));
}

#[test]
fn parse_keeps_an_opaque_path_and_gives_it_no_host() {
    let url = parsed("mailto:user@example.com");
    assert_eq!(url.as_str(), "mailto:user@example.com");
    assert_eq!(url.path(), "user@example.com");
    assert_eq!(url.host_str(), None);
    assert_eq!(url.username(), "");
    assert_eq!(url.password(), None);
    assert_eq!(url.port(), None);
}

#[test]
fn parse_reads_the_query_and_the_fragment_after_an_opaque_path() {
    let url = parsed("mailto:a@b?subject=x#f");
    assert_eq!(url.path(), "a@b");
    assert_eq!(url.query(), Some("subject=x"));
    assert_eq!(url.fragment(), Some("f"));
}

#[test]
fn parse_percent_encodes_controls_and_bytes_past_ascii_in_an_opaque_path() {
    assert_eq!(
        href("foo:a\u{1}b\u{e9}").as_deref(),
        Some("foo:a%01b%C3%A9")
    );
    assert_eq!(
        href("data:text/plain,hello world").as_deref(),
        Some("data:text/plain,hello world")
    );
}

#[test]
fn parse_percent_encodes_the_space_that_ends_an_opaque_path_before_a_query_or_a_fragment() {
    assert_eq!(href("foo:x #y").as_deref(), Some("foo:x%20#y"));
    assert_eq!(href("foo:x ?q").as_deref(), Some("foo:x%20?q"));
    assert_eq!(href("foo:x  #y").as_deref(), Some("foo:x %20#y"));
}

#[test]
fn parse_keeps_the_case_and_the_port_of_a_host_under_another_scheme() {
    let url = parsed("foo://Host:80/p?q#f");
    assert_eq!(url.as_str(), "foo://Host:80/p?q#f");
    assert_eq!(url.host(), Some(Host::Domain("Host")));
    assert_eq!(url.port(), Some(80));
    assert_eq!(url.path(), "/p");
}

#[test]
fn parse_reads_the_credentials_of_a_url_of_another_scheme() {
    let url = parsed("foo://u:p@h:1/x");
    assert_eq!(url.username(), "u");
    assert_eq!(url.password(), Some("p"));
    assert_eq!(url.host_str(), Some("h"));
    assert_eq!(url.port(), Some(1));
}

#[test]
fn parse_percent_encodes_a_host_under_another_scheme() {
    assert_eq!(href("foo://h\u{e9}/").as_deref(), Some("foo://h%C3%A9/"));
    assert_eq!(href("foo://h%41/").as_deref(), Some("foo://h%41/"));
}

#[test]
fn parse_refuses_a_forbidden_character_in_a_host_under_another_scheme() {
    assert_eq!(
        error("foo://a b/"),
        Some(ParseError::InvalidDomainCharacter)
    );
    assert_eq!(
        error("foo://a<b/"),
        Some(ParseError::InvalidDomainCharacter)
    );
    assert_eq!(
        error("foo://a^b/"),
        Some(ParseError::InvalidDomainCharacter)
    );
}

#[test]
fn parse_leaves_the_path_empty_after_a_host_under_another_scheme() {
    assert_eq!(parsed("foo://h").path(), "");
    assert_eq!(parsed("foo://h?q").path(), "");
    assert_eq!(href("foo://h?q").as_deref(), Some("foo://h?q"));
    assert_eq!(href("foo://h#f").as_deref(), Some("foo://h#f"));
}

#[test]
fn parse_reads_an_empty_host_under_another_scheme() {
    let url = parsed("foo:///x");
    assert_eq!(url.as_str(), "foo:///x");
    assert_eq!(url.host_str(), None);
    assert_eq!(url.path(), "/x");
}

#[test]
fn parse_reads_a_path_without_a_host_under_another_scheme() {
    let url = parsed("foo:/a/b");
    assert_eq!(url.as_str(), "foo:/a/b");
    assert_eq!(url.host_str(), None);
    assert_eq!(url.path(), "/a/b");
}

#[test]
fn parse_marks_a_path_that_starts_with_two_slashes_and_has_no_host() {
    let url = parsed("foo:/.//p");
    assert_eq!(url.as_str(), "foo:/.//p");
    assert_eq!(url.path(), "//p");
}

#[test]
fn parse_reads_a_file_url_without_a_host() {
    assert_eq!(href("file:///x").as_deref(), Some("file:///x"));
    assert_eq!(href("file:/x").as_deref(), Some("file:///x"));
    assert_eq!(href("file:x").as_deref(), Some("file:///x"));
    assert_eq!(href("FILE:///x").as_deref(), Some("file:///x"));
    assert_eq!(href("file:").as_deref(), Some("file:///"));
    assert_eq!(href("file://").as_deref(), Some("file:///"));
    assert_eq!(href("file:///").as_deref(), Some("file:///"));
}

#[test]
fn parse_drops_the_host_localhost_of_a_file_url() {
    let url = parsed("file://localhost/x");
    assert_eq!(url.as_str(), "file:///x");
    assert_eq!(url.host_str(), None);
}

#[test]
fn parse_keeps_another_host_of_a_file_url() {
    let url = parsed("file://host/x");
    assert_eq!(url.as_str(), "file://host/x");
    assert_eq!(url.host_str(), Some("host"));
    assert_eq!(url.path(), "/x");
    assert_eq!(
        href("file:\\\\host\\share").as_deref(),
        Some("file://host/share")
    );
    assert_eq!(
        href("file://h\u{e9}st/x").as_deref(),
        Some("file://xn--hst-bma/x")
    );
}

#[test]
fn parse_refuses_an_invalid_host_of_a_file_url() {
    assert_eq!(error("file://a b/x"), Some(ParseError::IdnaError));
}

#[test]
fn parse_reads_a_drive_letter_of_a_file_url() {
    assert_eq!(href("file:///C:/x").as_deref(), Some("file:///C:/x"));
    assert_eq!(href("file:///c|/x").as_deref(), Some("file:///c:/x"));
    assert_eq!(href("file://C:/x").as_deref(), Some("file:///C:/x"));
}

#[test]
fn parse_keeps_the_drive_letter_under_dot_dot_segments() {
    assert_eq!(href("file:///C:/a/../..").as_deref(), Some("file:///C:/"));
    assert_eq!(href("file:///a/../..").as_deref(), Some("file:///"));
}

#[test]
fn parse_reads_a_query_and_a_fragment_of_a_file_url_without_a_path() {
    assert_eq!(href("file:?q").as_deref(), Some("file:///?q"));
    assert_eq!(href("file:#f").as_deref(), Some("file:///#f"));
}

#[test]
fn join_replaces_the_last_segment_with_a_relative_path() {
    assert_eq!(
        joined(BASE, "d").as_deref(),
        Some("https://example.com/a/b/d")
    );
    assert_eq!(
        joined(BASE, "d?q#f").as_deref(),
        Some("https://example.com/a/b/d?q#f")
    );
    assert_eq!(
        joined(BASE, "./").as_deref(),
        Some("https://example.com/a/b/")
    );
}

#[test]
fn join_climbs_with_dot_dot_and_stops_at_the_root() {
    assert_eq!(
        joined(BASE, "../d").as_deref(),
        Some("https://example.com/a/d")
    );
    assert_eq!(
        joined(BASE, "../../../../e").as_deref(),
        Some("https://example.com/e")
    );
}

#[test]
fn join_replaces_the_path_with_an_absolute_path() {
    assert_eq!(joined(BASE, "/d").as_deref(), Some("https://example.com/d"));
}

#[test]
fn join_replaces_the_host_with_a_reference_that_starts_with_two_slashes() {
    assert_eq!(
        joined(BASE, "//other.org/p").as_deref(),
        Some("https://other.org/p")
    );
    assert_eq!(
        joined(BASE, "\\\\o.org\\p").as_deref(),
        Some("https://o.org/p")
    );
}

#[test]
fn join_skips_further_slashes_before_the_host_under_a_special_scheme() {
    assert_eq!(
        joined(BASE, "///o.org/p").as_deref(),
        Some("https://o.org/p")
    );
    assert_eq!(
        joined(BASE, "https:///o.org/p").as_deref(),
        Some("https://o.org/p")
    );
}

#[test]
fn join_replaces_the_query_and_drops_the_fragment() {
    assert_eq!(
        joined(BASE, "?q").as_deref(),
        Some("https://example.com/a/b/c?q")
    );
}

#[test]
fn join_replaces_the_fragment_and_keeps_the_query() {
    assert_eq!(
        joined(BASE, "#z").as_deref(),
        Some("https://example.com/a/b/c?x#z")
    );
}

#[test]
fn join_with_an_empty_reference_drops_the_fragment() {
    assert_eq!(
        joined(BASE, "").as_deref(),
        Some("https://example.com/a/b/c?x")
    );
}

#[test]
fn join_returns_an_absolute_url_of_another_scheme_without_the_base() {
    assert_eq!(
        joined(BASE, "http://x.org/").as_deref(),
        Some("http://x.org/")
    );
    assert_eq!(joined(BASE, "http:d").as_deref(), Some("http://d/"));
    assert_eq!(
        joined("mailto:a@b", "http://h/").as_deref(),
        Some("http://h/")
    );
    assert_eq!(joined("http://h/a", "file:c").as_deref(), Some("file:///c"));
    assert_eq!(joined(BASE, "mailto:a@b").as_deref(), Some("mailto:a@b"));
}

#[test]
fn join_reads_a_reference_with_the_scheme_of_the_base_as_relative() {
    assert_eq!(
        joined(BASE, "https:d").as_deref(),
        Some("https://example.com/a/b/d")
    );
    assert_eq!(
        joined(BASE, "https:/d").as_deref(),
        Some("https://example.com/d")
    );
    assert_eq!(
        joined(BASE, "https://o.org").as_deref(),
        Some("https://o.org/")
    );
}

#[test]
fn join_keeps_the_credentials_and_the_port_of_the_base() {
    assert_eq!(
        joined("https://u:p@h:8443/a", "b").as_deref(),
        Some("https://u:p@h:8443/b")
    );
    assert_eq!(
        joined("https://u:p@h:8443/a", "/c").as_deref(),
        Some("https://u:p@h:8443/c")
    );
    assert_eq!(
        joined("https://u:p@h:8443/a?q", "#f").as_deref(),
        Some("https://u:p@h:8443/a?q#f")
    );
}

#[test]
fn join_drops_the_credentials_and_the_port_with_the_host() {
    assert_eq!(
        joined("https://u:p@h:8443/a", "//o").as_deref(),
        Some("https://o/")
    );
}

#[test]
fn join_returns_a_url_whose_accessors_read_the_new_text() {
    let url = parsed("https://u:p@h:8443/a/b?k#g")
        .join("../c?q#f")
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(url.as_str(), "https://u:p@h:8443/c?q#f");
    assert_eq!(url.username(), "u");
    assert_eq!(url.password(), Some("p"));
    assert_eq!(url.host_str(), Some("h"));
    assert_eq!(url.port(), Some(8443));
    assert_eq!(url.path(), "/c");
    assert_eq!(url.query(), Some("q"));
    assert_eq!(url.fragment(), Some("f"));
}

#[test]
fn join_accepts_only_a_fragment_against_an_opaque_path() {
    assert_eq!(joined("mailto:a@b", "#f").as_deref(), Some("mailto:a@b#f"));
    assert_eq!(
        joined("mailto:a@b?q#g", "#f").as_deref(),
        Some("mailto:a@b?q#f")
    );
    assert_eq!(
        join_error("mailto:a@b", "x"),
        Some(ParseError::RelativeUrlWithCannotBeABaseBase)
    );
    assert_eq!(
        join_error("mailto:a@b", ""),
        Some(ParseError::RelativeUrlWithCannotBeABaseBase)
    );
}

#[test]
fn join_returns_the_error_of_the_reference() {
    assert_eq!(
        join_error(BASE, "//h:99999/"),
        Some(ParseError::InvalidPort)
    );
    assert_eq!(join_error(BASE, "http://"), Some(ParseError::EmptyHost));
}

#[test]
fn join_resolves_against_a_base_of_another_scheme() {
    assert_eq!(joined("foo://h/a/b", "c").as_deref(), Some("foo://h/a/c"));
    assert_eq!(joined("foo://h/a/b", "/c").as_deref(), Some("foo://h/c"));
    assert_eq!(joined("foo://h/a/b", "//o/c").as_deref(), Some("foo://o/c"));
    assert_eq!(joined("foo://h", "c").as_deref(), Some("foo://h/c"));
    assert_eq!(joined("foo://h/a?k", "?q").as_deref(), Some("foo://h/a?q"));
}

#[test]
fn join_keeps_a_backslash_as_a_path_character_under_another_scheme() {
    assert_eq!(
        joined("foo://h/a/b", "\\c").as_deref(),
        Some("foo://h/a/\\c")
    );
}

#[test]
fn join_resolves_against_a_base_without_a_host() {
    assert_eq!(joined("foo:/a/b", "c").as_deref(), Some("foo:/a/c"));
    assert_eq!(joined("foo:/a/b", "//h/c").as_deref(), Some("foo://h/c"));
    assert_eq!(joined("foo:/a", "..//x").as_deref(), Some("foo:/.//x"));
}

#[test]
fn join_keeps_the_drive_letter_of_a_file_base() {
    assert_eq!(
        joined("file:///C:/a/b", "/x").as_deref(),
        Some("file:///C:/x")
    );
    assert_eq!(
        joined("file:///C:/a/b", "x").as_deref(),
        Some("file:///C:/a/x")
    );
    assert_eq!(
        joined("file:///C:/a/b", "../../..").as_deref(),
        Some("file:///C:/")
    );
}

#[test]
fn join_replaces_the_path_of_a_file_base_with_a_drive_letter() {
    assert_eq!(joined("file:///a/b", "D|").as_deref(), Some("file:///D:"));
    assert_eq!(
        joined("file:///C:/a/b", "D|/y").as_deref(),
        Some("file:///D:/y")
    );
    assert_eq!(
        joined("file:///C:/a/b", "/D:/y").as_deref(),
        Some("file:///D:/y")
    );
}

#[test]
fn join_keeps_the_host_of_a_file_base() {
    assert_eq!(
        joined("file://host/a", "/b").as_deref(),
        Some("file://host/b")
    );
    assert_eq!(
        joined("file://host/a/b", "c").as_deref(),
        Some("file://host/a/c")
    );
    assert_eq!(
        joined("file://host/a?k", "//other/x").as_deref(),
        Some("file://other/x")
    );
}

#[test]
fn join_reads_a_query_a_fragment_and_an_empty_reference_against_a_file_base() {
    assert_eq!(
        joined("file://host/a?k", "?q").as_deref(),
        Some("file://host/a?q")
    );
    assert_eq!(
        joined("file://host/a?k", "#f").as_deref(),
        Some("file://host/a?k#f")
    );
    assert_eq!(
        joined("file://host/a?k#g", "").as_deref(),
        Some("file://host/a?k")
    );
}

#[test]
fn join_reads_a_file_reference_against_a_file_base_as_relative() {
    assert_eq!(
        joined("file:///a/b", "file:c").as_deref(),
        Some("file:///a/c")
    );
}

#[test]
fn join_removes_a_segment_shaped_like_a_drive_letter_outside_the_file_scheme() {
    assert_eq!(joined("http://h/C:/x", "..").as_deref(), Some("http://h/"));
}

#[test]
fn set_password_removes_the_password_and_keeps_the_username() {
    let mut url = parsed("http://u:p@h/x?q#f");
    assert!(url.set_password(None));
    assert_eq!(url.as_str(), "http://u@h/x?q#f");
    assert_eq!(url.username(), "u");
    assert_eq!(url.password(), None);
}

#[test]
fn set_password_reads_an_empty_password_as_none() {
    let mut url = parsed("http://u:p@h/");
    assert!(url.set_password(Some("")));
    assert_eq!(url.as_str(), "http://u@h/");
}

#[test]
fn set_password_removes_a_password_without_a_username() {
    let mut url = parsed("http://:p@h/x");
    assert!(url.set_password(None));
    assert_eq!(url.as_str(), "http://h/x");
    assert_eq!(url.password(), None);
}

#[test]
fn set_password_leaves_a_url_without_a_password_unchanged() {
    let mut url = parsed("http://h/x");
    assert!(url.set_password(None));
    assert_eq!(url.as_str(), "http://h/x");
}

#[test]
fn set_password_percent_encodes_the_password_it_adds() {
    let mut url = parsed("http://h/");
    assert!(url.set_password(Some("p w")));
    assert_eq!(url.as_str(), "http://:p%20w@h/");
    assert_eq!(url.username(), "");
    assert_eq!(url.password(), Some("p%20w"));
}

#[test]
fn set_password_replaces_the_password_after_a_username() {
    let mut url = parsed("http://u:p@h/");
    assert!(url.set_password(Some("s")));
    assert_eq!(url.as_str(), "http://u:s@h/");
    assert_eq!(url.username(), "u");
    assert_eq!(url.password(), Some("s"));
}

#[test]
fn set_username_percent_encodes_the_username_it_adds() {
    let mut url = parsed("http://h/");
    assert!(url.set_username("new user"));
    assert_eq!(url.as_str(), "http://new%20user@h/");
    assert_eq!(url.username(), "new%20user");
    assert_eq!(url.password(), None);
}

#[test]
fn set_username_replaces_the_username_before_a_password() {
    let mut url = parsed("http://u:p@h/");
    assert!(url.set_username("v"));
    assert_eq!(url.as_str(), "http://v:p@h/");
    assert_eq!(url.username(), "v");
    assert_eq!(url.password(), Some("p"));
}

#[test]
fn set_username_removes_the_username_and_keeps_the_password() {
    let mut url = parsed("http://u:p@h/");
    assert!(url.set_username(""));
    assert_eq!(url.as_str(), "http://:p@h/");
    assert_eq!(url.username(), "");
    assert_eq!(url.password(), Some("p"));
}

#[test]
fn set_username_removes_the_last_of_the_credentials() {
    let mut url = parsed("http://u@h/");
    assert!(url.set_username(""));
    assert_eq!(url.as_str(), "http://h/");
    assert_eq!(url.host_str(), Some("h"));
}

#[test]
fn setters_keep_the_components_after_the_credentials() {
    let mut url = parsed("https://u:p@example.com:8443/a/b?x=1#f");
    assert!(url.set_password(None));
    assert!(url.set_username(""));
    assert_eq!(url.as_str(), "https://example.com:8443/a/b?x=1#f");
    assert_eq!(url.host_str(), Some("example.com"));
    assert_eq!(url.port(), Some(8443));
    assert_eq!(url.path(), "/a/b");
    assert_eq!(url.query(), Some("x=1"));
    assert_eq!(url.fragment(), Some("f"));
}

#[test]
fn setters_refuse_a_url_without_a_host() {
    for input in ["mailto:a@b", "foo:/x", "foo:///x"] {
        let mut url = parsed(input);
        assert!(!url.set_username("u"), "{input}");
        assert!(!url.set_password(Some("p")), "{input}");
        assert_eq!(url.as_str(), input);
    }
}

#[test]
fn setters_refuse_a_file_url() {
    for input in ["file:///x", "file://host/x"] {
        let mut url = parsed(input);
        assert!(!url.set_username("u"), "{input}");
        assert!(!url.set_password(Some("p")), "{input}");
        assert_eq!(url.as_str(), input);
    }
}

#[test]
fn punycode_encodes_the_sample_strings_of_rfc_3492() {
    assert_eq!(encoded("b\u{fc}cher").as_deref(), Some("bcher-kva"));
    assert_eq!(
        encoded("\u{65e5}\u{672c}\u{8a9e}").as_deref(),
        Some("wgv71a119e")
    );
    assert_eq!(
        encoded("3\u{5e74}B\u{7d44}\u{91d1}\u{516b}\u{5148}\u{751f}").as_deref(),
        Some("3B-ww4c5e180e575a65lsy2b")
    );
    assert_eq!(
        encoded(
            "\u{644}\u{64a}\u{647}\u{645}\u{627}\u{628}\u{62a}\u{643}\u{644}\u{645}\u{648}\u{634}\u{639}\u{631}\u{628}\u{64a}\u{61f}"
        )
        .as_deref(),
        Some("egbpdaj6bu4bxfgehfvwxn")
    );
}

#[test]
fn punycode_decodes_the_sample_strings_of_rfc_3492() {
    assert_eq!(
        punycode::decode(b"bcher-kva").as_deref(),
        Some("b\u{fc}cher")
    );
    assert_eq!(
        punycode::decode(b"wgv71a119e").as_deref(),
        Some("\u{65e5}\u{672c}\u{8a9e}")
    );
    assert_eq!(
        punycode::decode(b"3B-ww4c5e180e575a65lsy2b").as_deref(),
        Some("3\u{5e74}B\u{7d44}\u{91d1}\u{516b}\u{5148}\u{751f}")
    );
}

#[test]
fn punycode_decode_reads_uppercase_digits() {
    assert_eq!(
        punycode::decode(b"bcher-KVA").as_deref(),
        Some("b\u{fc}cher")
    );
}

#[test]
fn punycode_decode_reads_a_label_of_basic_code_points_only() {
    assert_eq!(punycode::decode(b"abc-").as_deref(), Some("abc"));
    assert_eq!(punycode::decode(b"").as_deref(), Some(""));
}

#[test]
fn punycode_decode_refuses_a_byte_that_is_no_digit() {
    assert_eq!(punycode::decode(b"bcher-k!a"), None);
    assert_eq!(punycode::decode(b"-a"), None);
}

#[test]
fn punycode_decode_refuses_a_number_that_ends_early() {
    assert_eq!(punycode::decode(b"bcher-k"), None);
}

#[test]
fn punycode_decode_refuses_a_number_that_overflows() {
    assert_eq!(punycode::decode(b"99999999999"), None);
}

#[test]
fn punycode_decode_refuses_a_basic_part_outside_ascii() {
    assert_eq!(punycode::decode("b\u{fc}cher-kva".as_bytes()), None);
}

#[test]
fn punycode_decode_refuses_a_code_point_past_the_last_one() {
    assert_eq!(encoded("\u{10ffff}").as_deref(), Some("dn32g"));
    assert_eq!(punycode::decode(b"dn32g").as_deref(), Some("\u{10ffff}"));
    assert_eq!(punycode::decode(b"en32g"), None);
}

#[test]
fn punycode_encode_refuses_a_label_whose_delta_overflows() {
    assert_eq!(encoded(&format!("{}\u{10ffff}", "a".repeat(5000))), None);
}

#[test]
fn punycode_returns_to_the_label_it_encoded_around_64_code_points() {
    for len in 56..72 {
        let label = format!(
            "{}\u{e9}{}",
            "a".repeat(len / 2),
            "\u{65e5}\u{3b1}".repeat((len - len / 2) / 2)
        );
        assert_eq!(
            encoded(&label).and_then(|encoded| punycode::decode(encoded.as_bytes())),
            Some(label),
            "{len}"
        );
    }
}

#[test]
fn punycode_returns_to_a_long_label_with_repeated_code_points() {
    let label = "\u{8a9e}a\u{e9}\u{65e5}-\u{e9}".repeat(40);
    assert_eq!(
        encoded(&label).and_then(|encoded| punycode::decode(encoded.as_bytes())),
        Some(label)
    );
}

#[test]
fn decode_borrows_input_without_a_percent_sign() {
    assert!(matches!(encode::decode(b"abc"), Cow::Borrowed(b"abc")));
}

#[test]
fn decode_reads_hexadecimal_pairs_of_either_case() {
    assert_eq!(encode::decode(b"x%41%6a%6Ay").as_ref(), b"xAjjy");
}

#[test]
fn decode_keeps_a_percent_sign_that_no_pair_of_digits_follows() {
    assert_eq!(encode::decode(b"%4%zz%").as_ref(), b"%4%zz%");
}

#[test]
fn class_returns_the_bidi_class_of_every_code_point() {
    assert_eq!(
        code_points().find(|&c| idna::class(c) != hc_ucd::bidi_class(u32::from(c))),
        None
    );
}

#[test]
fn may_read_right_to_left_is_true_for_every_code_point_of_the_classes_r_al_and_an() {
    assert_eq!(
        code_points().find(|&c| {
            matches!(hc_ucd::bidi_class(u32::from(c)), BIDI_R | BIDI_AL | BIDI_AN)
                && !idna::may_read_right_to_left(c)
        }),
        None
    );
}

#[test]
fn mark_is_true_for_the_code_points_whose_general_category_is_a_mark() {
    assert_eq!(
        code_points().find(|&c| {
            idna::mark(c) != (hc_ucd::gentype(hc_ucd::general_category(u32::from(c))) == GT_M)
        }),
        None
    );
}
