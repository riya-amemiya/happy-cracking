use hc_hash::crc32::fold_byte;

const HEADER: usize = 12;

struct Keys([u32; 3]);

impl Keys {
    fn new(password: &[u8]) -> Self {
        let mut keys = Self([0x1234_5678, 0x2345_6789, 0x3456_7890]);
        for &byte in password {
            keys.update(byte);
        }
        keys
    }

    fn update(&mut self, byte: u8) {
        let [zero, one, two] = &mut self.0;
        *zero = fold_byte(*zero, byte);
        *one = one
            .wrapping_add(*zero & 0xff)
            .wrapping_mul(0x0808_8405)
            .wrapping_add(1);
        *two = fold_byte(*two, one.to_be_bytes()[0]);
    }

    fn decrypt(&mut self, byte: u8) -> u8 {
        let [low, high, ..] = self.0[2].to_le_bytes();
        let stream = u16::from_le_bytes([low, high]) | 2;
        let plain = byte ^ stream.wrapping_mul(stream ^ 1).to_be_bytes()[0];
        self.update(plain);
        plain
    }

    fn header(&mut self, header: &[u8; HEADER]) -> u8 {
        let mut last = 0;
        for &byte in header {
            last = self.decrypt(byte);
        }
        last
    }
}

pub(crate) fn check(data: &[u8], password: &[u8], expected: u8) -> bool {
    data.first_chunk::<HEADER>()
        .is_some_and(|header| Keys::new(password).header(header) == expected)
}

pub(crate) struct Body<'a> {
    keys: Keys,
    data: &'a [u8],
    plain: Vec<u8>,
}

impl<'a> Body<'a> {
    pub(crate) fn open(data: &'a [u8], password: &[u8], expected: u8) -> Option<Self> {
        let (header, data) = data.split_first_chunk::<HEADER>()?;
        let mut keys = Keys::new(password);
        (keys.header(header) == expected).then_some(Self {
            keys,
            data,
            plain: Vec::new(),
        })
    }

    pub(crate) const fn size(&self) -> usize {
        self.data.len()
    }

    pub(crate) fn until(&mut self, stop: usize) -> &[u8] {
        let start = self.plain.len();
        let stop = stop.clamp(start, self.data.len());
        self.plain.extend(
            self.data[start..stop]
                .iter()
                .map(|&byte| self.keys.decrypt(byte)),
        );
        &self.plain
    }

    pub(crate) fn finish(mut self) -> Vec<u8> {
        self.until(self.data.len());
        self.plain
    }
}
