use crate::Error;

pub(crate) const BOOLEAN: u8 = 0x01;
pub(crate) const INTEGER: u8 = 0x02;
pub(crate) const BIT_STRING: u8 = 0x03;
pub(crate) const OCTET_STRING: u8 = 0x04;
pub(crate) const OID: u8 = 0x06;
pub(crate) const UTC_TIME: u8 = 0x17;
pub(crate) const GENERALIZED_TIME: u8 = 0x18;
pub(crate) const SEQUENCE: u8 = 0x30;
pub(crate) const CONTEXT_0: u8 = 0xa0;
pub(crate) const CONTEXT_1: u8 = 0xa1;
pub(crate) const CONTEXT_3: u8 = 0xa3;

const SIZE_LIMIT: usize = 0xffff;

pub(crate) struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(input: &'a [u8]) -> Self {
        Self { rest: input }
    }

    pub(crate) const fn at_end(&self) -> bool {
        self.rest.is_empty()
    }

    pub(crate) fn peek(&self, byte: u8) -> bool {
        self.rest.first() == Some(&byte)
    }

    pub(crate) fn byte(&mut self) -> Option<u8> {
        let (&first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(first)
    }

    pub(crate) fn remaining(&self) -> &'a [u8] {
        self.rest
    }

    pub(crate) fn take_rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.rest)
    }

    pub(crate) fn any(&mut self) -> Result<(u8, &'a [u8]), Error> {
        let (tag, len, header) = match *self.rest {
            [tag, _, ..] if tag & 0x1f == 0x1f => return Err(Error::BadDer),
            [tag, len @ 0..=0x7f, ..] => (tag, usize::from(len), 2),
            [tag, 0x81, len @ 0x80..=0xff, ..] => (tag, usize::from(len), 3),
            [tag, 0x82, high, low, ..] => {
                let len = usize::from(high) << 8 | usize::from(low);
                if len <= 0xff || len >= SIZE_LIMIT {
                    return Err(Error::BadDer);
                }
                (tag, len, 4)
            }
            _ => return Err(Error::BadDer),
        };
        let value = self.rest.get(header..header + len).ok_or(Error::BadDer)?;
        self.rest = &self.rest[header + len..];
        Ok((tag, value))
    }

    pub(crate) fn expect(&mut self, tag: u8) -> Result<&'a [u8], Error> {
        match self.any()? {
            (actual, value) if actual == tag => Ok(value),
            _ => Err(Error::BadDer),
        }
    }

    pub(crate) fn nested<R>(
        &mut self,
        tag: u8,
        error: Error,
        decode: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        match self.expect(tag) {
            Ok(value) => read_all(value, error, decode),
            Err(_) => Err(error),
        }
    }

    pub(crate) fn boolean(&mut self) -> Result<bool, Error> {
        if !self.peek(BOOLEAN) {
            return Ok(false);
        }
        self.nested(BOOLEAN, Error::TrailingData, |value| match value.byte() {
            Some(0xff) => Ok(true),
            Some(0x00) => Ok(false),
            _ => Err(Error::BadDer),
        })
    }

    pub(crate) fn small_integer(&mut self) -> Result<u8, Error> {
        let value = match *self.expect(INTEGER)? {
            [] => return Err(Error::BadDer),
            [0] => return Ok(0),
            [0, second, ..] if second & 0x80 == 0 => return Err(Error::BadDer),
            [0, ref rest @ ..] => rest,
            [first, ..] if first & 0x80 != 0 => return Err(Error::BadDer),
            ref value => value,
        };
        match *value {
            [byte] => Ok(byte),
            _ => Err(Error::BadDer),
        }
    }

    pub(crate) fn bit_string_without_unused_bits(&mut self) -> Result<&'a [u8], Error> {
        self.nested(BIT_STRING, Error::TrailingData, |value| {
            match value.byte() {
                Some(0) => Ok(value.take_rest()),
                _ => Err(Error::BadDer),
            }
        })
    }
}

pub(crate) fn read_all<'a, R>(
    input: &'a [u8],
    error: Error,
    decode: impl FnOnce(&mut Reader<'a>) -> Result<R, Error>,
) -> Result<R, Error> {
    let mut reader = Reader::new(input);
    let result = decode(&mut reader)?;
    if reader.at_end() {
        Ok(result)
    } else {
        Err(error)
    }
}
