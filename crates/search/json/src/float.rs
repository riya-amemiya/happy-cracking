use std::hint::select_unpredictable;

const LIMBS: usize = 13;
const SMALLEST: usize = 293;
const LARGEST: usize = 324;
const HIDDEN: u64 = 1 << 52;
const SHORT: u64 = 1_000_000_000_000_000;

const fn width(limbs: &[u64; LIMBS]) -> u32 {
    let mut index = LIMBS;
    while index > 0 {
        index -= 1;
        if limbs[index] != 0 {
            return index as u32 * 64 + 64 - limbs[index].leading_zeros();
        }
    }
    0
}

const fn limb(limbs: &[u64; LIMBS], index: usize) -> u128 {
    if index < LIMBS {
        limbs[index] as u128
    } else {
        0
    }
}

const fn leading(limbs: &[u64; LIMBS]) -> [u64; 2] {
    let width = width(limbs);
    let bits = if width <= 128 {
        (limb(limbs, 0) | limb(limbs, 1) << 64) << (128 - width)
    } else {
        let index = ((width - 128) / 64) as usize;
        let shift = (width - 128) % 64;
        let low = limb(limbs, index) | limb(limbs, index + 1) << 64;
        if shift == 0 {
            low
        } else {
            (low >> shift) | limb(limbs, index + 2) << (128 - shift)
        }
    };
    [(bits >> 64) as u64, bits as u64]
}

const fn powers() -> [[u64; 2]; SMALLEST + LARGEST + 1] {
    let mut table = [[0; 2]; SMALLEST + LARGEST + 1];
    let mut power = [0; LIMBS];
    power[0] = 1;
    let mut exponent = 0;
    while exponent <= LARGEST {
        table[SMALLEST + exponent] = leading(&power);
        let mut carry = 0;
        let mut index = 0;
        while index < LIMBS {
            let wide = power[index] as u128 * 5 + carry;
            power[index] = wide as u64;
            carry = wide >> 64;
            index += 1;
        }
        exponent += 1;
    }
    let mut inverse = [u64::MAX; LIMBS];
    let mut exponent = 1;
    while exponent <= SMALLEST {
        let mut rest = 0;
        let mut index = LIMBS;
        while index > 0 {
            index -= 1;
            let wide = rest << 64 | inverse[index] as u128;
            inverse[index] = (wide / 5) as u64;
            rest = wide % 5;
        }
        table[SMALLEST - exponent] = leading(&inverse);
        exponent += 1;
    }
    table
}

static POWERS: [[u64; 2]; SMALLEST + LARGEST + 1] = powers();

pub(crate) struct Shortest {
    pub(crate) whole: u64,
    pub(crate) last: u8,
    pub(crate) more: bool,
    pub(crate) power: i32,
}

struct Scaled {
    whole: u64,
    fraction: u64,
    step: u64,
}

fn scaled(mantissa: u64, binary: i32, power: i32) -> Scaled {
    let shift = binary + ((-(power + 1) * 217_707) >> 16) + 7;
    let [high, low] = POWERS[(SMALLEST as i32 - 1 - power) as usize];
    let value = u128::from(mantissa << shift);
    let wide = u128::from(high) * value + ((u128::from(low) * value) >> 64);
    Scaled {
        whole: (wide >> 70) as u64,
        fraction: (wide >> 6) as u64,
        step: high >> (7 - shift),
    }
}

fn regular(mantissa: u64, binary: i32) -> Shortest {
    let power = (binary * 315_653) >> 20;
    let Scaled {
        whole,
        fraction,
        step,
    } = scaled(mantissa, binary, power);
    let half = step + 1 - (mantissa & 1);
    let up = half > u64::MAX - fraction;
    let more = !up && half <= fraction;
    let digit = select_unpredictable(
        fraction == 1 << 62,
        2,
        ((u128::from(fraction) * 10 + (1 << 63) + 6) >> 64) as u8,
    );
    Shortest {
        whole: whole + u64::from(up),
        last: select_unpredictable(more, digit, 0),
        more,
        power,
    }
}

fn irregular(mantissa: u64, binary: i32) -> Shortest {
    let power = (binary * 315_653 - 131_072) >> 20;
    let Scaled {
        whole,
        fraction,
        step,
    } = scaled(mantissa, binary, power);
    let up = step > u64::MAX - fraction;
    let more = !up && step >> 1 <= fraction;
    let nearest = ((u128::from(fraction) * 10 + (1 << 63) - 1) >> 64) as u8;
    let inside =
        ((u128::from(fraction.wrapping_sub(step >> 1)) * 10 + u128::from(u64::MAX)) >> 64) as u8;
    Shortest {
        whole: whole + u64::from(up),
        last: if more { nearest.max(inside) } else { 0 },
        more,
        power,
    }
}

fn subnormal(fraction: u64) -> Shortest {
    let found = regular(fraction, -1074);
    let mut digits = found.whole * 10 + u64::from(found.last);
    let mut power = found.power;
    while digits != 0 && digits < SHORT {
        digits *= 10;
        power -= 1;
    }
    Shortest {
        whole: digits / 10,
        last: (digits % 10) as u8,
        more: !digits.is_multiple_of(10),
        power,
    }
}

pub(crate) fn shortest(value: f64) -> Shortest {
    let bits = value.to_bits();
    let fraction = bits & (HIDDEN - 1);
    let raw = ((bits >> 52) & 0x7ff) as i32;
    if raw == 0 {
        subnormal(fraction)
    } else if fraction == 0 {
        irregular(HIDDEN, raw - 1075)
    } else {
        regular(fraction | HIDDEN, raw - 1075)
    }
}
