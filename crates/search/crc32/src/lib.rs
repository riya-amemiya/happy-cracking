#[cfg(test)]
mod tests;

const POLY: u32 = 0xEDB8_8320;
const LANE: usize = 4096;
const LANES: usize = 4;

static TABLES: [[u32; 256]; 8] = slice8();

static SHIFTS: [u32; LANES] = shifts();

const fn slice8() -> [[u32; 256]; 8] {
    let mut tables = [[0; 256]; 8];
    let mut index = 0;
    while index < 256 {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ POLY
            };
            bit += 1;
        }
        tables[0][index] = crc;
        index += 1;
    }
    let mut index = 0;
    while index < 256 {
        let mut crc = tables[0][index];
        let mut table = 1;
        while table < 8 {
            crc = (crc >> 8) ^ tables[0][(crc & 0xFF) as usize];
            tables[table][index] = crc;
            table += 1;
        }
        index += 1;
    }
    tables
}

const fn multiply(a: u32, mut b: u32) -> u32 {
    let mut product = 0;
    let mut bit = 1 << 31;
    while bit != 0 {
        if a & bit != 0 {
            product ^= b;
        }
        b = if b & 1 == 0 { b >> 1 } else { (b >> 1) ^ POLY };
        bit >>= 1;
    }
    product
}

const fn shifts() -> [u32; LANES] {
    let mut shifts = [0; LANES];
    let mut lane = 0;
    while lane < LANES {
        let mut power = 1 << 31;
        let mut square = 1 << 23;
        let mut left = (LANES - 1 - lane) * LANE;
        while left > 0 {
            if left & 1 != 0 {
                power = multiply(power, square);
            }
            square = multiply(square, square);
            left >>= 1;
        }
        shifts[lane] = power;
        lane += 1;
    }
    shifts
}

fn fold_lanes(crc: u32, block: &[u8; LANE * LANES]) -> u32 {
    let tables = &TABLES;
    let lanes = block.as_chunks::<LANE>().0;
    let mut states = [0; LANES];
    states[0] = crc;
    for index in 0..LANE / 8 {
        for (state, lane) in states.iter_mut().zip(lanes) {
            *state = fold8(*state, lane.as_chunks::<8>().0[index], tables);
        }
    }
    states
        .iter()
        .zip(&SHIFTS)
        .fold(0, |sum, (&state, &shift)| sum ^ multiply(state, shift))
}

#[inline]
fn fold8(crc: u32, chunk: [u8; 8], tables: &[[u32; 256]; 8]) -> u32 {
    let [b0, b1, b2, b3, b4, b5, b6, b7] = chunk;
    let lo = crc ^ u32::from_le_bytes([b0, b1, b2, b3]);
    let hi = u32::from_le_bytes([b4, b5, b6, b7]);
    tables[7][(lo & 0xFF) as usize]
        ^ tables[6][((lo >> 8) & 0xFF) as usize]
        ^ tables[5][((lo >> 16) & 0xFF) as usize]
        ^ tables[4][(lo >> 24) as usize]
        ^ tables[3][(hi & 0xFF) as usize]
        ^ tables[2][((hi >> 8) & 0xFF) as usize]
        ^ tables[1][((hi >> 16) & 0xFF) as usize]
        ^ tables[0][(hi >> 24) as usize]
}

#[inline]
fn fold1(crc: u32, byte: u8, tables: &[[u32; 256]; 8]) -> u32 {
    (crc >> 8) ^ tables[0][((crc ^ u32::from(byte)) & 0xFF) as usize]
}

#[inline]
#[must_use]
pub fn fold_chunk8(crc: u32, chunk: [u8; 8]) -> u32 {
    fold8(crc, chunk, &TABLES)
}

#[inline]
#[must_use]
pub fn fold_byte(crc: u32, byte: u8) -> u32 {
    fold1(crc, byte, &TABLES)
}

#[must_use]
pub fn checksum(data: &[u8]) -> u32 {
    let tables = &TABLES;
    let (blocks, rest) = data.as_chunks::<{ LANE * LANES }>();
    let mut crc = blocks.iter().fold(0xFFFF_FFFFu32, fold_lanes);
    let (chunks, rest) = rest.as_chunks::<8>();
    for chunk in chunks {
        crc = fold8(crc, *chunk, tables);
    }
    let (words, tail) = rest.as_chunks::<4>();
    for word in words {
        let v = crc ^ u32::from_le_bytes(*word);
        crc = tables[3][(v & 0xFF) as usize]
            ^ tables[2][((v >> 8) & 0xFF) as usize]
            ^ tables[1][((v >> 16) & 0xFF) as usize]
            ^ tables[0][(v >> 24) as usize];
    }
    for &byte in tail {
        crc = fold1(crc, byte, tables);
    }
    crc ^ 0xFFFF_FFFF
}
