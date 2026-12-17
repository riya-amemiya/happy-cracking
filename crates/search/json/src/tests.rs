use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::write::find_special;
use crate::{
    Number, Out, ToJson, Value, append, append_pretty, parse, to_string, to_string_pretty, to_value,
};

struct Pair {
    left: u8,
    right: Option<&'static str>,
}

impl ToJson for Pair {
    fn to_json(&self, out: &mut Out<'_>) {
        out.object()
            .field("left", &self.left)
            .field("right", &self.right);
    }
}

struct Row;

impl ToJson for Row {
    fn to_json(&self, out: &mut Out<'_>) {
        out.array().item(&1u8).item("two").item(&[3u8, 4][..]);
    }
}

struct Hollow;

impl ToJson for Hollow {
    fn to_json(&self, out: &mut Out<'_>) {
        out.object()
            .field("fields", &BTreeMap::<String, u8>::new())
            .field("items", &Vec::<u8>::new());
    }
}

fn refusal(text: &str) -> String {
    parse(text).unwrap_err().to_string()
}

fn float(value: f64) -> Value {
    Value::Number(Number::Float(value))
}

#[test]
fn null_is_written_as_the_word_null() {
    assert_eq!(to_string(&Value::Null), "null");
}

#[test]
fn booleans_are_written_as_true_and_false() {
    assert_eq!(to_string(&[true, false][..]), "[true,false]");
}

#[test]
fn unsigned_integers_are_written_in_decimal() {
    assert_eq!(
        to_string(&[0, 9, 10, u64::MAX][..]),
        "[0,9,10,18446744073709551615]"
    );
}

#[test]
fn signed_integers_keep_their_sign() {
    assert_eq!(
        to_string(&[i64::MIN, -1, 0, i64::MAX][..]),
        "[-9223372036854775808,-1,0,9223372036854775807]"
    );
}

#[test]
fn an_integer_of_nine_to_sixteen_digits_keeps_every_digit() {
    assert_eq!(
        to_string(&[99_999_999, 100_000_000, 9_999_999_999_999_999u64][..]),
        "[99999999,100000000,9999999999999999]"
    );
}

#[test]
fn an_integer_past_sixteen_digits_keeps_the_zeros_of_its_low_digits() {
    assert_eq!(
        to_string(&[10_000_000_000_000_000, 10_000_000_000_000_001u64][..]),
        "[10000000000000000,10000000000000001]"
    );
}

#[test]
fn narrow_integers_are_written_like_wide_ones() {
    assert_eq!(to_string(&200u8), "200");
    assert_eq!(to_string(&-7i8), "-7");
    assert_eq!(to_string(&65_535u16), "65535");
    assert_eq!(to_string(&7usize), "7");
}

#[test]
fn a_whole_float_is_written_with_a_fraction_of_zero() {
    assert_eq!(to_string(&1.0), "1.0");
    assert_eq!(to_string(&123_456_789.0), "123456789.0");
    assert_eq!(to_string(&1e15), "1000000000000000.0");
}

#[test]
fn a_float_with_a_fraction_keeps_its_shortest_digits() {
    assert_eq!(to_string(&0.1), "0.1");
    assert_eq!(to_string(&-2.5), "-2.5");
    assert_eq!(to_string(&(0.1 + 0.2)), "0.30000000000000004");
    assert_eq!(to_string(&1234.5678), "1234.5678");
}

#[test]
fn a_float_from_ten_to_the_sixteenth_is_written_with_an_exponent() {
    assert_eq!(to_string(&1e16), "1e+16");
    assert_eq!(to_string(&1.234e16), "1.234e+16");
    assert_eq!(to_string(&1e100), "1e+100");
}

#[test]
fn a_float_down_to_ten_to_the_minus_five_is_written_in_fixed_notation() {
    assert_eq!(to_string(&1e-5), "0.00001");
    assert_eq!(to_string(&0.000_123), "0.000123");
}

#[test]
fn a_float_below_ten_to_the_minus_five_is_written_with_an_exponent() {
    assert_eq!(to_string(&1e-6), "1e-6");
    assert_eq!(to_string(&1.5e-6), "1.5e-6");
    assert_eq!(to_string(&1e-100), "1e-100");
}

#[test]
fn the_least_and_the_greatest_floats_are_written_with_their_exponents() {
    assert_eq!(to_string(&f64::from_bits(1)), "5e-324");
    assert_eq!(to_string(&f64::MIN_POSITIVE), "2.2250738585072014e-308");
    assert_eq!(to_string(&f64::MAX), "1.7976931348623157e+308");
}

#[test]
fn a_float_halfway_between_two_shortest_candidates_takes_the_even_digit() {
    assert_eq!(
        to_string(&(7_440_257_698_729_825.0 / 4.0)),
        "1860064424682456.2"
    );
    assert_eq!(to_string(&0.125), "0.125");
}

#[test]
fn a_power_of_two_keeps_the_digit_that_reads_back_as_the_same_float() {
    assert_eq!(to_string(&2f64.powi(-24)), "5.960464477539063e-8");
}

#[test]
fn negative_zero_is_written_with_its_sign() {
    assert_eq!(to_string(&-0.0), "-0.0");
    assert_eq!(to_string(&0.0), "0.0");
}

#[test]
fn a_float_that_is_not_finite_is_written_as_null() {
    assert_eq!(
        to_string(&[f64::NAN, f64::INFINITY, f64::NEG_INFINITY][..]),
        "[null,null,null]"
    );
}

#[test]
fn every_written_float_reads_back_as_the_same_float() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..20_000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let value = f64::from_bits(state);
        if value.is_finite() {
            let back = to_string(&value).parse::<f64>().unwrap();
            assert_eq!(back.to_bits(), value.to_bits());
        }
    }
}

#[test]
fn quotes_and_backslashes_are_escaped() {
    assert_eq!(to_string("a\"b\\c"), r#""a\"b\\c""#);
}

#[test]
fn control_characters_are_escaped_by_name_or_as_four_hex_digits() {
    assert_eq!(
        to_string("\u{8}\u{c}\n\r\t\u{0}\u{1}\u{1f}"),
        r#""\b\f\n\r\t\u0000\u0001\u001f""#
    );
}

#[test]
fn a_space_after_a_control_character_is_written_as_it_is() {
    assert_eq!(to_string("\u{1}  \u{1f} "), r#""\u0001  \u001f ""#);
}

#[test]
fn the_slash_the_delete_character_and_characters_past_ascii_are_written_as_they_are() {
    assert_eq!(
        to_string("/\u{7f}\u{e9}\u{3042}\u{1f600}"),
        "\"/\u{7f}\u{e9}\u{3042}\u{1f600}\""
    );
}

#[test]
fn a_string_keeps_its_plain_text_around_each_escape() {
    assert_eq!(
        to_string("flag{first}\nflag{second}\tend of the text"),
        r#""flag{first}\nflag{second}\tend of the text""#
    );
}

#[test]
fn find_special_reports_the_first_special_byte_at_every_offset() {
    for len in 1..40 {
        for at in 0..len {
            for special in [b'"', b'\\', 0x00, 0x1f, b'\n'] {
                let mut bytes = vec![b'a'; len];
                bytes[at] = special;
                assert_eq!(find_special(&bytes), Some(at));
            }
        }
    }
}

#[test]
fn find_special_reports_the_earlier_of_two_special_bytes() {
    for len in 2..40 {
        for at in 0..len - 1 {
            let mut bytes = vec![b' '; len];
            bytes[at] = 0x01;
            bytes[len - 1] = b'"';
            assert_eq!(find_special(&bytes), Some(at));
        }
    }
}

#[test]
fn find_special_passes_over_every_other_byte() {
    for byte in 0x20..=0xffu8 {
        if byte != b'"' && byte != b'\\' {
            assert_eq!(find_special(&[byte; 19]), None);
        }
    }
}

#[test]
fn an_object_writes_its_fields_in_the_order_they_are_given() {
    let pair = Pair {
        left: 1,
        right: Some("r"),
    };
    assert_eq!(to_string(&pair), r#"{"left":1,"right":"r"}"#);
}

#[test]
fn an_option_without_a_value_is_written_as_null() {
    let pair = Pair {
        left: 1,
        right: None,
    };
    assert_eq!(to_string(&pair), r#"{"left":1,"right":null}"#);
}

#[test]
fn an_array_writes_its_items_in_the_order_they_are_given() {
    assert_eq!(to_string(&Row), r#"[1,"two",[3,4]]"#);
}

#[test]
fn empty_containers_are_written_without_a_space_inside() {
    assert_eq!(to_string(&Hollow), r#"{"fields":{},"items":[]}"#);
}

#[test]
fn indented_output_puts_each_field_on_its_own_line_after_two_spaces() {
    let pair = Pair {
        left: 1,
        right: None,
    };
    assert_eq!(
        to_string_pretty(&pair),
        "{\n  \"left\": 1,\n  \"right\": null\n}"
    );
}

#[test]
fn indented_output_indents_a_nested_array_by_two_more_spaces() {
    assert_eq!(
        to_string_pretty(&Row),
        "[\n  1,\n  \"two\",\n  [\n    3,\n    4\n  ]\n]"
    );
}

#[test]
fn indented_output_keeps_empty_containers_on_one_line() {
    assert_eq!(
        to_string_pretty(&Hollow),
        "{\n  \"fields\": {},\n  \"items\": []\n}"
    );
}

#[test]
fn a_map_is_written_with_its_keys_in_order() {
    let map = BTreeMap::from([("b".to_owned(), 2u64), ("a".to_owned(), 1)]);
    assert_eq!(to_string(&map), r#"{"a":1,"b":2}"#);
}

#[test]
fn the_integer_keys_of_a_map_are_quoted() {
    let map = BTreeMap::from([(404u16, 1u64), (200, 3)]);
    assert_eq!(to_string(&map), r#"{"200":3,"404":1}"#);
    assert_eq!(
        to_string(&BTreeMap::from([(-1i32, true)])),
        r#"{"-1":true}"#
    );
}

#[test]
fn borrowed_and_owned_strings_are_written_alike() {
    let owned = String::from("text");
    let borrowed: Cow<'_, str> = Cow::Borrowed("text");
    assert_eq!(to_string(&owned), r#""text""#);
    assert_eq!(to_string(&borrowed), r#""text""#);
    assert_eq!(to_string(&vec!["text"]), r#"["text"]"#);
}

#[test]
fn append_adds_to_the_bytes_already_in_the_buffer() {
    let mut buf = b"data: ".to_vec();
    append(&mut buf, &[1u8, 2][..]);
    assert_eq!(buf, b"data: [1,2]");
}

#[test]
fn append_pretty_adds_indented_output_to_the_buffer() {
    let mut buf = b"data: ".to_vec();
    append_pretty(&mut buf, &[1u8, 2][..]);
    assert_eq!(buf, b"data: [\n  1,\n  2\n]");
}

#[test]
fn the_three_words_are_read_as_null_and_the_booleans() {
    assert_eq!(parse("null"), Ok(Value::Null));
    assert_eq!(parse("true"), Ok(Value::Bool(true)));
    assert_eq!(parse("false"), Ok(Value::Bool(false)));
}

#[test]
fn blanks_around_a_value_are_skipped() {
    assert_eq!(parse(" \t\r\n1 \n"), Ok(Value::from(1)));
    assert_eq!(
        parse(" [ 1 , 2 ] "),
        Ok(Value::Array(vec![Value::from(1), Value::from(2)]))
    );
    assert_eq!(
        parse(" { \"k\" : 1 } "),
        Ok(Value::from([("k", Value::from(1))]))
    );
}

#[test]
fn a_whole_number_is_read_as_unsigned() {
    assert_eq!(parse("0"), Ok(Value::from(0)));
    assert_eq!(parse("18446744073709551615"), Ok(Value::from(u64::MAX)));
}

#[test]
fn a_whole_number_of_nineteen_digits_is_read_as_unsigned() {
    assert_eq!(
        parse("1000000000000000000"),
        Ok(Value::from(1_000_000_000_000_000_000))
    );
}

#[test]
fn a_negative_whole_number_is_read_as_signed() {
    assert_eq!(
        parse("-9223372036854775808"),
        Ok(Value::Number(Number::Signed(i64::MIN)))
    );
    assert_eq!(parse("-1"), Ok(Value::Number(Number::Signed(-1))));
}

#[test]
fn minus_zero_is_read_as_a_float_that_keeps_its_sign() {
    assert_eq!(to_string(&parse("-0").unwrap()), "-0.0");
}

#[test]
fn a_whole_number_past_the_integer_range_is_read_as_a_float() {
    assert_eq!(
        to_string(&parse("18446744073709551616").unwrap()),
        "1.8446744073709552e+19"
    );
    assert_eq!(
        to_string(&parse("-9223372036854775809").unwrap()),
        "-9.223372036854776e+18"
    );
}

#[test]
fn a_number_with_a_fraction_or_an_exponent_is_read_as_a_float() {
    assert_eq!(parse("1.5"), Ok(float(1.5)));
    assert_eq!(parse("1e5"), Ok(float(100_000.0)));
    assert_eq!(parse("1E+2"), Ok(float(100.0)));
    assert_eq!(parse("25e-1"), Ok(float(2.5)));
    assert_eq!(parse("0.1e1"), Ok(float(1.0)));
}

#[test]
fn a_long_number_is_read_as_the_nearest_float() {
    assert_eq!(
        to_string(&parse("29730.70661444116110081077669276608").unwrap()),
        "29730.706614441162"
    );
    assert_eq!(to_string(&parse("16055E-28").unwrap()), "1.6055e-24");
}

#[test]
fn a_number_past_fifty_three_bits_is_read_as_the_nearest_float() {
    assert_eq!(
        parse("9007199254740993.0"),
        Ok(float(9_007_199_254_740_992.0))
    );
}

#[test]
fn a_power_of_ten_up_to_the_twenty_second_is_read_exactly() {
    assert_eq!(parse("1e22"), Ok(float(1e22)));
    assert_eq!(parse("1e-22"), Ok(float(1e-22)));
}

#[test]
fn a_power_of_ten_past_the_twenty_second_is_read_as_the_nearest_float() {
    assert_eq!(parse("1e23"), Ok(float(1e23)));
}

#[test]
fn an_exponent_of_more_than_four_digits_is_read_in_full() {
    assert_eq!(parse("1e00001"), Ok(float(10.0)));
    assert_eq!(parse("0e99999"), Ok(float(0.0)));
}

#[test]
fn a_number_too_large_for_a_float_is_refused() {
    assert_eq!(refusal("1e400"), "number out of range at byte 0");
    assert_eq!(refusal("[-1e400]"), "number out of range at byte 1");
}

#[test]
fn a_number_too_small_for_a_float_is_read_as_zero() {
    assert_eq!(parse("1e-400"), Ok(float(0.0)));
}

#[test]
fn a_number_that_json_does_not_allow_is_refused() {
    assert_eq!(refusal("01"), "invalid number at byte 2");
    assert_eq!(refusal("-"), "invalid number at byte 1");
    assert_eq!(refusal("1."), "invalid number at byte 2");
    assert_eq!(refusal("1e"), "invalid number at byte 2");
    assert_eq!(refusal("1e+"), "invalid number at byte 3");
    assert_eq!(refusal(".5"), "expected a value at byte 0");
    assert_eq!(refusal("+1"), "expected a value at byte 0");
}

#[test]
fn a_plain_string_is_read_as_it_is() {
    assert_eq!(parse(r#""flag{plain}""#), Ok(Value::from("flag{plain}")));
    assert_eq!(parse(r#""""#), Ok(Value::from("")));
    assert_eq!(
        parse("\"\u{7f}\u{e9}\u{3042}\u{1f600}\""),
        Ok(Value::from("\u{7f}\u{e9}\u{3042}\u{1f600}"))
    );
}

#[test]
fn the_escapes_of_a_string_are_decoded() {
    assert_eq!(
        parse(r#""a\"b\\c\/d\be\ff\ng\rh\ti""#),
        Ok(Value::from("a\"b\\c/d\u{8}e\u{c}f\ng\rh\ti"))
    );
}

#[test]
fn a_four_digit_escape_is_decoded_in_either_case_of_its_digits() {
    assert_eq!(
        parse(r#""\u00e9\u00E9\u3042""#),
        Ok(Value::from("\u{e9}\u{e9}\u{3042}"))
    );
}

#[test]
fn a_surrogate_pair_is_decoded_into_one_character() {
    assert_eq!(parse(r#""\ud83d\ude00""#), Ok(Value::from("\u{1f600}")));
    assert_eq!(parse(r#""\uD83D\uDE00""#), Ok(Value::from("\u{1f600}")));
}

#[test]
fn a_lone_surrogate_is_refused() {
    assert_eq!(
        refusal(r#""\ud800""#),
        "lone surrogate in a \\u escape at byte 3"
    );
    assert_eq!(
        refusal(r#""\udc00""#),
        "lone surrogate in a \\u escape at byte 3"
    );
    assert_eq!(
        refusal(r#""\ud800\u0041""#),
        "lone surrogate in a \\u escape at byte 3"
    );
}

#[test]
fn an_escape_that_json_does_not_have_is_refused() {
    assert_eq!(refusal(r#""\x""#), "invalid escape at byte 2");
    assert_eq!(refusal(r#""\u12""#), "invalid \\u escape at byte 3");
    assert_eq!(refusal(r#""\u+123""#), "invalid \\u escape at byte 3");
}

#[test]
fn a_raw_control_character_in_a_string_is_refused() {
    assert_eq!(
        refusal("\"a\nb\""),
        "control character in a string at byte 2"
    );
    assert_eq!(
        refusal("\"a\tb\""),
        "control character in a string at byte 2"
    );
}

#[test]
fn a_string_without_its_closing_quote_is_refused() {
    assert_eq!(refusal("\"abc"), "unterminated string at byte 4");
}

#[test]
fn an_array_is_read_with_its_items_in_order() {
    assert_eq!(
        parse(r#"[1,"two",[null]]"#),
        Ok(Value::Array(vec![
            Value::from(1),
            Value::from("two"),
            Value::Array(vec![Value::Null]),
        ]))
    );
    assert_eq!(parse("[]"), Ok(Value::Array(vec![])));
}

#[test]
fn an_object_is_read_with_its_fields() {
    assert_eq!(
        parse(r#"{"alg":"HS256","typ":"JWT"}"#),
        Ok(Value::from([
            ("alg", Value::from("HS256")),
            ("typ", Value::from("JWT")),
        ]))
    );
    assert_eq!(parse("{}"), Ok(Value::Object(BTreeMap::new())));
}

#[test]
fn a_key_with_an_escape_is_decoded() {
    assert_eq!(
        parse(r#"{"a\nb":1}"#),
        Ok(Value::from([("a\nb", Value::from(1))]))
    );
}

#[test]
fn a_repeated_key_keeps_its_last_value() {
    assert_eq!(
        parse(r#"{"a":1,"a":2}"#),
        Ok(Value::from([("a", Value::from(2))]))
    );
}

#[test]
fn a_comma_without_a_value_after_it_is_refused() {
    assert_eq!(refusal("[1,]"), "expected a value at byte 3");
    assert_eq!(refusal("[,]"), "expected a value at byte 1");
    assert_eq!(refusal(r#"{"a":1,}"#), "expected a key at byte 7");
    assert_eq!(refusal("{,}"), "expected a key at byte 1");
}

#[test]
fn a_missing_separator_is_refused() {
    assert_eq!(refusal("[1 2]"), "expected `,` or `]` at byte 3");
    assert_eq!(refusal(r#"{"a" 1}"#), "expected `:` at byte 5");
    assert_eq!(refusal(r#"{"a":1 "b":2}"#), "expected `,` or `}` at byte 7");
    assert_eq!(refusal("{a:1}"), "expected a key at byte 1");
}

#[test]
fn an_input_that_ends_early_is_refused() {
    assert_eq!(refusal(""), "unexpected end of input at byte 0");
    assert_eq!(refusal(" "), "unexpected end of input at byte 1");
    assert_eq!(refusal("[1"), "expected `,` or `]` at byte 2");
    assert_eq!(refusal("nul"), "expected a value at byte 0");
}

#[test]
fn characters_after_the_value_are_refused() {
    assert_eq!(refusal("1 2"), "trailing characters at byte 2");
    assert_eq!(refusal("nulll"), "trailing characters at byte 4");
    assert_eq!(refusal("[1]x"), "trailing characters at byte 3");
}

#[test]
fn a_byte_order_mark_is_refused() {
    assert_eq!(refusal("\u{feff}1"), "expected a value at byte 0");
}

#[test]
fn one_hundred_and_twenty_seven_nested_containers_are_read() {
    let arrays = format!("{}1{}", "[".repeat(127), "]".repeat(127));
    let objects = format!("{}1{}", "{\"a\":".repeat(127), "}".repeat(127));
    assert_eq!(to_string(&parse(&arrays).unwrap()), arrays);
    assert_eq!(to_string(&parse(&objects).unwrap()), objects);
}

#[test]
fn one_hundred_and_twenty_eight_nested_containers_are_refused() {
    let arrays = format!("{}1{}", "[".repeat(128), "]".repeat(128));
    let objects = format!("{}1{}", "{\"a\":".repeat(128), "}".repeat(128));
    assert_eq!(refusal(&arrays), "nested too deeply at byte 127");
    assert_eq!(refusal(&objects), "nested too deeply at byte 635");
}

#[test]
fn a_value_is_written_back_as_the_text_it_was_read_from() {
    let text = r#"{"a":[1,-2,3.5,"flag{round_trip}",null,true],"b":{"c":"\n\u0001"}}"#;
    assert_eq!(to_string(&parse(text).unwrap()), text);
}

#[test]
fn the_fields_of_a_read_object_are_written_with_their_keys_in_order() {
    assert_eq!(
        to_string(&parse(r#"{"typ":"JWT","alg":"none"}"#).unwrap()),
        r#"{"alg":"none","typ":"JWT"}"#
    );
}

#[test]
fn get_reads_a_field_of_an_object() {
    let value = parse(r#"{"alg":"HS256"}"#).unwrap();
    assert_eq!(value.get("alg"), Some(&Value::from("HS256")));
    assert_eq!(value.get("kid"), None);
}

#[test]
fn get_reads_nothing_from_a_value_that_is_not_an_object() {
    assert_eq!(parse(r#"["alg"]"#).unwrap().get("alg"), None);
    assert_eq!(Value::Null.get("alg"), None);
}

#[test]
fn as_str_reads_the_text_of_a_string_only() {
    assert_eq!(Value::from("text").as_str(), Some("text"));
    assert_eq!(Value::from(1).as_str(), None);
    assert_eq!(Value::Null.as_str(), None);
}

#[test]
fn set_replaces_and_adds_the_fields_of_an_object() {
    let mut value = parse(r#"{"alg":"RS256","typ":"JWT"}"#).unwrap();
    assert!(value.set("alg", Value::from("HS256")));
    assert!(value.set("kid", Value::from(1)));
    assert_eq!(to_string(&value), r#"{"alg":"HS256","kid":1,"typ":"JWT"}"#);
}

#[test]
fn set_turns_null_into_an_object() {
    let mut value = Value::Null;
    assert!(value.set("alg", Value::from("HS256")));
    assert_eq!(to_string(&value), r#"{"alg":"HS256"}"#);
}

#[test]
fn set_leaves_a_value_that_is_neither_an_object_nor_null() {
    let mut value = parse("[1]").unwrap();
    assert!(!value.set("alg", Value::from("HS256")));
    assert_eq!(to_string(&value), "[1]");
}

#[test]
fn a_value_built_from_pairs_is_an_object_with_its_keys_in_order() {
    let value = Value::from([
        ("type", Value::from("summary")),
        ("data", Value::from(String::from("d"))),
    ]);
    assert_eq!(to_string(&value), r#"{"data":"d","type":"summary"}"#);
}

#[test]
fn to_value_holds_what_the_given_value_writes() {
    let pair = Pair {
        left: 1,
        right: Some("r"),
    };
    assert_eq!(
        to_value(&pair),
        Value::from([("left", Value::from(1)), ("right", Value::from("r"))])
    );
}

#[test]
fn a_number_converts_to_the_float_of_the_same_value() {
    assert_eq!(Number::Unsigned(3).as_f64().to_bits(), 3f64.to_bits());
    assert_eq!(Number::Signed(-3).as_f64().to_bits(), (-3f64).to_bits());
    assert_eq!(Number::Float(0.5).as_f64().to_bits(), 0.5f64.to_bits());
}
