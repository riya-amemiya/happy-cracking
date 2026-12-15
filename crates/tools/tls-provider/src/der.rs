pub const SEQUENCE: u8 = 0x30;
pub const INTEGER: u8 = 0x02;

pub struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    #[must_use]
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn read(&mut self, tag: u8) -> Option<&'a [u8]> {
        let (&actual, rest) = self.data.split_first()?;
        if actual != tag {
            return None;
        }
        let (&first, rest) = rest.split_first()?;
        let (len, rest) = match first {
            0..=0x7f => (usize::from(first), rest),
            0x81..=0x83 => {
                let count = usize::from(first & 0x7f);
                if rest.len() < count || rest[0] == 0 {
                    return None;
                }
                let len = rest[..count]
                    .iter()
                    .fold(0usize, |acc, &b| (acc << 8) | usize::from(b));
                if len < 0x80 || (count > 1 && len < 1 << (8 * (count - 1))) {
                    return None;
                }
                (len, &rest[count..])
            }
            _ => return None,
        };
        if rest.len() < len {
            return None;
        }
        let (contents, remaining) = rest.split_at(len);
        self.data = remaining;
        Some(contents)
    }

    pub fn read_positive_integer(&mut self) -> Option<&'a [u8]> {
        let contents = self.read(INTEGER)?;
        match contents {
            [0, rest @ ..] if rest.first().is_some_and(|&next| next >= 0x80) => Some(rest),
            [first, ..] if *first != 0 && *first < 0x80 => Some(contents),
            _ => None,
        }
    }
}

#[must_use]
pub fn sequence(data: &[u8]) -> Option<Reader<'_>> {
    let mut outer = Reader::new(data);
    let contents = outer.read(SEQUENCE)?;
    outer.is_empty().then(|| Reader::new(contents))
}
