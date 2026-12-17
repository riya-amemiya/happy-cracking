use std::collections::BTreeMap;
use std::fmt;

use crate::write::{Out, ToJson, find_special, to_string};

const DEEPEST: usize = 128;
const TENS: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Unsigned(u64),
    Signed(i64),
    Float(f64),
}

impl Number {
    #[must_use]
    pub fn as_f64(self) -> f64 {
        match self {
            Number::Unsigned(value) => value as f64,
            Number::Signed(value) => value as f64,
            Number::Float(value) => value,
        }
    }
}

impl ToJson for Number {
    fn to_json(&self, out: &mut Out<'_>) {
        match *self {
            Number::Unsigned(value) => out.unsigned(value),
            Number::Signed(value) => out.signed(value),
            Number::Float(value) => out.float(value),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(fields) => fields.get(key),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    #[must_use]
    pub fn set(&mut self, key: &str, value: Value) -> bool {
        if matches!(self, Value::Null) {
            *self = Value::Object(BTreeMap::new());
        }
        match self {
            Value::Object(fields) => {
                fields.insert(key.to_owned(), value);
                true
            }
            _ => false,
        }
    }
}

impl From<u64> for Value {
    fn from(value: u64) -> Value {
        Value::Number(Number::Unsigned(value))
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::String(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::String(text)
    }
}

impl<const N: usize> From<[(&str, Value); N]> for Value {
    fn from(fields: [(&str, Value); N]) -> Value {
        Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }
}

impl ToJson for Value {
    fn to_json(&self, out: &mut Out<'_>) {
        match self {
            Value::Null => out.null(),
            Value::Bool(value) => out.bool(*value),
            Value::Number(number) => number.to_json(out),
            Value::String(text) => out.string(text),
            Value::Array(items) => items.to_json(out),
            Value::Object(fields) => fields.to_json(out),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    message: &'static str,
    at: usize,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.message, self.at)
    }
}

impl std::error::Error for Error {}

fn digits(bytes: &[u8], from: usize, sum: u64) -> (usize, u64) {
    let mut at = from;
    let mut value = sum;
    while let Some(digit) = bytes
        .get(at)
        .map(|byte| byte.wrapping_sub(b'0'))
        .filter(|&digit| digit < 10)
    {
        value = value.wrapping_mul(10).wrapping_add(u64::from(digit));
        at += 1;
    }
    (at, value)
}

#[inline(never)]
fn closing(rest: &[u8]) -> Option<usize> {
    find_special(rest).filter(|&found| rest.get(found) == Some(&b'"'))
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn fail<T>(&self, message: &'static str) -> Result<T, Error> {
        Err(Error {
            message,
            at: self.at,
        })
    }

    fn rest(&self) -> &[u8] {
        self.text.as_bytes().get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn blank(&mut self) {
        let bytes = self.text.as_bytes();
        let mut at = self.at;
        while matches!(bytes.get(at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            at += 1;
        }
        self.at = at;
    }

    fn value<T>(&mut self, depth: usize, put: impl FnOnce(Value) -> T) -> Result<T, Error> {
        self.blank();
        match self.peek() {
            None => self.fail("unexpected end of input"),
            Some(b'n') => self.word("null").map(|()| put(Value::Null)),
            Some(b't') => self.word("true").map(|()| put(Value::Bool(true))),
            Some(b'f') => self.word("false").map(|()| put(Value::Bool(false))),
            Some(b'"') => match self.plain() {
                Some(text) => Ok(put(Value::String(text))),
                None => self.decoded().map(|text| put(Value::String(text))),
            },
            Some(b'[') => self.array(depth).map(|items| put(Value::Array(items))),
            Some(b'{') => self.object(depth).map(|fields| put(Value::Object(fields))),
            Some(b'-' | b'0'..=b'9') => match self.whole() {
                Some(number) => Ok(put(Value::Number(number))),
                None => self.decimal(|number| put(Value::Number(number))),
            },
            Some(_) => self.fail("expected a value"),
        }
    }

    fn word(&mut self, word: &str) -> Result<(), Error> {
        if self.rest().starts_with(word.as_bytes()) {
            self.at += word.len();
            Ok(())
        } else {
            self.fail("expected a value")
        }
    }

    fn enter(&mut self, depth: usize) -> Result<usize, Error> {
        if depth <= 1 {
            return self.fail("nested too deeply");
        }
        self.at += 1;
        self.blank();
        Ok(depth - 1)
    }

    fn array(&mut self, depth: usize) -> Result<Vec<Value>, Error> {
        let inner = self.enter(depth)?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(items);
        }
        loop {
            self.value(inner, |value| items.push(value))?;
            self.blank();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(items);
                }
                _ => return self.fail("expected `,` or `]`"),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<BTreeMap<String, Value>, Error> {
        let inner = self.enter(depth)?;
        let mut fields = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(fields);
        }
        loop {
            self.blank();
            if self.peek() != Some(b'"') {
                return self.fail("expected a key");
            }
            let key = self.string()?;
            self.blank();
            if self.peek() != Some(b':') {
                return self.fail("expected `:`");
            }
            self.at += 1;
            self.value(inner, |value| {
                fields.insert(key, value);
            })?;
            self.blank();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(fields);
                }
                _ => return self.fail("expected `,` or `}`"),
            }
        }
    }

    #[inline]
    fn plain(&mut self) -> Option<String> {
        let start = self.at + 1;
        let found = closing(self.text.as_bytes().get(start..).unwrap_or_default())?;
        self.at = start + found + 1;
        Some(
            self.text
                .get(start..start + found)
                .unwrap_or_default()
                .to_owned(),
        )
    }

    #[inline(never)]
    fn string(&mut self) -> Result<String, Error> {
        match self.plain() {
            Some(text) => Ok(text),
            None => self.decoded(),
        }
    }

    #[inline(never)]
    fn decoded(&mut self) -> Result<String, Error> {
        let mut built = String::new();
        self.at += 1;
        loop {
            let Some(found) = find_special(self.rest()) else {
                self.at = self.text.len();
                return self.fail("unterminated string");
            };
            let end = self.at + found;
            built.push_str(self.text.get(self.at..end).unwrap_or_default());
            self.at = end;
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(built);
                }
                Some(b'\\') => {
                    self.at += 1;
                    built.push(self.escape()?);
                }
                _ => return self.fail("control character in a string"),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        let decoded = match self.peek() {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                self.at += 1;
                return self.unicode();
            }
            _ => return self.fail("invalid escape"),
        };
        self.at += 1;
        Ok(decoded)
    }

    fn hex4(&mut self) -> Result<u32, Error> {
        let code = self.rest().get(..4).and_then(|digits| {
            digits.iter().try_fold(0u32, |code, &byte| {
                char::from(byte).to_digit(16).map(|digit| code * 16 + digit)
            })
        });
        match code {
            Some(code) => {
                self.at += 4;
                Ok(code)
            }
            None => self.fail("invalid \\u escape"),
        }
    }

    fn unicode(&mut self) -> Result<char, Error> {
        let start = self.at;
        let first = self.hex4()?;
        let code = if (0xd800..=0xdbff).contains(&first) && self.rest().starts_with(b"\\u") {
            self.at += 2;
            let second = self.hex4()?;
            if (0xdc00..=0xdfff).contains(&second) {
                0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)
            } else {
                first
            }
        } else {
            first
        };
        if let Some(decoded) = char::from_u32(code) {
            Ok(decoded)
        } else {
            self.at = start;
            self.fail("lone surrogate in a \\u escape")
        }
    }

    #[inline]
    fn whole(&mut self) -> Option<Number> {
        let bytes = self.text.as_bytes();
        let start = self.at;
        let negative = bytes.get(start) == Some(&b'-');
        let first = start + usize::from(negative);
        let (point, whole) = digits(bytes, first, 0);
        let plain = (point - first).wrapping_sub(1) < 19
            && (point == first + 1 || bytes.get(first) != Some(&b'0'))
            && !matches!(bytes.get(point), Some(b'.' | b'e' | b'E'));
        if plain && !negative {
            self.at = point;
            Some(Number::Unsigned(whole))
        } else if plain && whole.wrapping_sub(1) < 1 << 63 {
            self.at = point;
            Some(Number::Signed(0i64.wrapping_sub_unsigned(whole)))
        } else {
            None
        }
    }

    #[inline(never)]
    fn decimal<T>(&mut self, put: impl FnOnce(Number) -> T) -> Result<T, Error> {
        let bytes = self.text.as_bytes();
        let start = self.at;
        let first = start + usize::from(bytes.get(start) == Some(&b'-'));
        let (point, whole) = digits(bytes, first, 0);
        if point == first || (point > first + 1 && bytes.get(first) == Some(&b'0')) {
            self.at = point;
            return self.fail("invalid number");
        }
        let fraction = bytes.get(point) == Some(&b'.');
        let (mark, mantissa) = digits(bytes, point + usize::from(fraction), whole);
        if fraction && mark == point + 1 {
            self.at = mark;
            return self.fail("invalid number");
        }
        let exponent = matches!(bytes.get(mark), Some(b'e' | b'E'));
        let sign = bytes.get(mark + 1).filter(|_| exponent);
        let down = sign == Some(&b'-');
        let from = mark + usize::from(exponent) + usize::from(matches!(sign, Some(b'+' | b'-')));
        let (end, power) = digits(bytes, from, 0);
        self.at = end;
        if exponent && end == from {
            return self.fail("invalid number");
        }
        let text = self.text.get(start..end).unwrap_or_default();
        let negative = first != start;
        let places = mark - point - usize::from(fraction);
        let exact = mark - first - usize::from(fraction) <= 19;
        let integer = if fraction || exponent || negative {
            None
        } else {
            text.parse::<u64>().ok().map(Number::Unsigned)
        };
        let float = || {
            let shift = if down { -(power as i64) } else { power as i64 } - places as i64;
            if exact && end - from <= 4 && mantissa <= 1 << 53 && (-22..=22).contains(&shift) {
                let ten = TENS[shift.unsigned_abs() as usize];
                let value = if shift < 0 {
                    mantissa as f64 / ten
                } else {
                    mantissa as f64 * ten
                };
                Some(Number::Float(if negative { -value } else { value }))
            } else {
                text.parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite())
                    .map(Number::Float)
            }
        };
        if let Some(number) = integer.or_else(float) {
            Ok(put(number))
        } else {
            self.at = start;
            self.fail("number out of range")
        }
    }
}

pub fn parse(text: &str) -> Result<Value, Error> {
    let mut reader = Reader { text, at: 0 };
    let value = reader.value(DEEPEST, std::convert::identity)?;
    reader.blank();
    if reader.at == text.len() {
        Ok(value)
    } else {
        reader.fail("trailing characters")
    }
}

#[must_use]
pub fn to_value<T: ToJson + ?Sized>(value: &T) -> Value {
    parse(&to_string(value)).unwrap_or(Value::Null)
}
