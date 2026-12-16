use crate::LANES;

#[derive(Clone)]
pub(crate) struct Buffer<const B: usize> {
    block: [u8; B],
    filled: usize,
    length: u64,
}

impl<const B: usize> Buffer<B> {
    pub(crate) const fn new() -> Self {
        Self {
            block: [0; B],
            filled: 0,
            length: 0,
        }
    }

    pub(crate) const fn bit_length(&self) -> u64 {
        self.length.wrapping_mul(8)
    }

    pub(crate) fn update(&mut self, data: &[u8], mut compress: impl FnMut(&[[u8; B]])) {
        self.length = self.length.wrapping_add(data.len() as u64);
        let rest = if self.filled == 0 {
            data
        } else {
            let take = (B - self.filled).min(data.len());
            self.block[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            if self.filled < B {
                return;
            }
            compress(std::slice::from_ref(&self.block));
            self.filled = 0;
            &data[take..]
        };
        let (blocks, tail) = rest.as_chunks::<B>();
        if !blocks.is_empty() {
            compress(blocks);
        }
        self.block[..tail.len()].copy_from_slice(tail);
        self.filled = tail.len();
    }

    pub(crate) fn finish<const L: usize>(&self, length: [u8; L], compress: impl FnMut(&[[u8; B]])) {
        pad(&self.block[..self.filled], length, compress);
    }
}

pub(crate) const fn bit_length(data: &[u8]) -> u64 {
    (data.len() as u64).wrapping_mul(8)
}

pub(crate) fn oneshot<const B: usize, const L: usize>(
    data: &[u8],
    length: [u8; L],
    mut compress: impl FnMut(&[[u8; B]]),
) {
    let (blocks, tail) = data.as_chunks::<B>();
    if !blocks.is_empty() {
        compress(blocks);
    }
    pad(tail, length, compress);
}

pub(crate) fn oneshot_lanes<const B: usize, const L: usize>(
    messages: [&[u8]; LANES],
    length: impl Fn(&[u8]) -> [u8; L],
    mut compress: impl FnMut([&[u8; B]; LANES]),
) -> bool {
    let count = (messages[0].len() + 1 + L).div_ceil(B);
    if messages
        .iter()
        .any(|message| (message.len() + 1 + L).div_ceil(B) != count)
    {
        return false;
    }
    let split = messages.map(<[u8]>::as_chunks::<B>);
    let tails: [_; LANES] =
        std::array::from_fn(|lane| padded(split[lane].1, length(messages[lane])).0);
    for index in 0..count {
        compress(std::array::from_fn(|lane| {
            let full = split[lane].0;
            full.get(index)
                .unwrap_or_else(|| &tails[lane][index - full.len()])
        }));
    }
    true
}

fn pad<const B: usize, const L: usize>(
    tail: &[u8],
    length: [u8; L],
    mut compress: impl FnMut(&[[u8; B]]),
) {
    let (last, count) = padded(tail, length);
    compress(&last[..count]);
}

fn padded<const B: usize, const L: usize>(tail: &[u8], length: [u8; L]) -> ([[u8; B]; 2], usize) {
    let mut last = [[0; B]; 2];
    let count = if tail.len() < B - L { 1 } else { 2 };
    let flat = last.as_flattened_mut();
    flat[..tail.len()].copy_from_slice(tail);
    flat[tail.len()] = 0x80;
    flat[count * B - L..count * B].copy_from_slice(&length);
    (last, count)
}
