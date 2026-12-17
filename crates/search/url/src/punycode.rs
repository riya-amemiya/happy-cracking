const BASE: u32 = 36;
const T_MIN: u32 = 1;
const T_MAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
const INITIAL_N: u32 = 128;
const DIRECT: usize = 64;

fn adapt(delta: u32, count: u32, first: bool) -> u32 {
    let mut delta = if first { delta / DAMP } else { delta / 2 };
    delta += delta / count;
    let mut k = 0;
    while delta > ((BASE - T_MIN) * T_MAX) / 2 {
        delta /= BASE - T_MIN;
        k += BASE;
    }
    k + (BASE - T_MIN + 1) * delta / (delta + SKEW)
}

fn threshold(k: u32, bias: u32) -> u32 {
    k.saturating_sub(bias).clamp(T_MIN, T_MAX)
}

fn digit(value: u32) -> char {
    char::from(if value < 26 {
        b'a' + value as u8
    } else {
        b'0' + (value - 26) as u8
    })
}

fn value(byte: u8) -> Option<u32> {
    match byte {
        b'a'..=b'z' => Some(u32::from(byte - b'a')),
        b'A'..=b'Z' => Some(u32::from(byte - b'A')),
        b'0'..=b'9' => Some(u32::from(byte - b'0') + 26),
        _ => None,
    }
}

pub(crate) fn encode(label: &str, out: &mut String) -> Option<()> {
    let mut direct = [0; DIRECT];
    let mut long = Vec::new();
    let points = if label.len() <= DIRECT {
        let len = direct
            .iter_mut()
            .zip(label.chars())
            .map(|(slot, c)| *slot = u32::from(c))
            .count();
        &direct[..len]
    } else {
        long.extend(label.chars().map(u32::from));
        &long[..]
    };
    let basic = points.iter().filter(|&&c| c < INITIAL_N).count() as u32;
    out.extend(label.chars().filter(char::is_ascii));
    if basic > 0 {
        out.push('-');
    }
    let total = points.len() as u32;
    let mut n = INITIAL_N;
    let mut delta = 0u32;
    let mut bias = INITIAL_BIAS;
    let mut handled = basic;
    while handled < total {
        let next = points.iter().copied().filter(|&c| c >= n).min()?;
        delta = delta.checked_add((next - n).checked_mul(handled + 1)?)?;
        n = next;
        for &c in points {
            if c < n {
                delta = delta.checked_add(1)?;
            }
            if c == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = threshold(k, bias);
                    if q < t {
                        break;
                    }
                    out.push(digit(t + (q - t) % (BASE - t)));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                out.push(digit(q));
                bias = adapt(delta, handled + 1, handled == basic);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta.checked_add(1)?;
        n += 1;
    }
    Some(())
}

pub(crate) fn decode(input: &[u8]) -> Option<String> {
    let (basic, extended) = match input.iter().rposition(|&byte| byte == b'-') {
        Some(at) if at > 0 => (&input[..at], &input[at + 1..]),
        _ => (&input[..0], input),
    };
    if !basic.is_ascii() {
        return None;
    }
    let mut inserts = Vec::with_capacity(extended.len());
    let mut length = basic.len() as u32;
    let mut n = INITIAL_N;
    let mut i = 0u32;
    let mut bias = INITIAL_BIAS;
    let mut at = 0;
    while at < extended.len() {
        let old = i;
        let mut w = 1u32;
        let mut k = BASE;
        loop {
            let digit = value(*extended.get(at)?)?;
            at += 1;
            i = i.checked_add(digit.checked_mul(w)?)?;
            let t = threshold(k, bias);
            if digit < t {
                break;
            }
            w = w.checked_mul(BASE - t)?;
            k += BASE;
        }
        length += 1;
        bias = adapt(i - old, length, old == 0);
        n = n.checked_add(i / length)?;
        i %= length;
        inserts.push((i, char::from_u32(n)?));
        i += 1;
    }
    Some(place(basic, &inserts))
}

fn place(basic: &[u8], inserts: &[(u32, char)]) -> String {
    let total = basic.len() + inserts.len();
    if total <= DIRECT {
        let mut label = [' '; DIRECT];
        let mut len = basic.len();
        label
            .iter_mut()
            .zip(basic)
            .for_each(|(slot, &byte)| *slot = char::from(byte));
        for &(at, c) in inserts {
            let at = at as usize;
            label.copy_within(at..len, at + 1);
            label[at] = c;
            len += 1;
        }
        return label[..len].iter().collect();
    }
    let mut slots = vec![None; total];
    let mut tree = Fenwick::full(total);
    for &(at, c) in inserts.iter().rev() {
        slots[tree.take(at as usize)] = Some(c);
    }
    let mut basic = basic.iter().map(|&byte| char::from(byte));
    slots
        .into_iter()
        .filter_map(|slot| slot.or_else(|| basic.next()))
        .collect()
}

struct Fenwick {
    counts: Vec<u32>,
}

impl Fenwick {
    fn full(len: usize) -> Self {
        let mut counts = vec![1u32; len + 1];
        counts[0] = 0;
        for i in 1..=len {
            let parent = (i | (i - 1)) + 1;
            if parent <= len {
                counts[parent] += counts[i];
            }
        }
        Self { counts }
    }

    fn take(&mut self, rank: usize) -> usize {
        let len = self.counts.len() - 1;
        let mut position = 0;
        let mut left = rank as u32 + 1;
        let mut step = len.next_power_of_two();
        while step > 0 {
            let next = position + step;
            if next <= len && self.counts[next] < left {
                position = next;
                left -= self.counts[next];
            }
            step >>= 1;
        }
        let mut i = position + 1;
        while i <= len {
            self.counts[i] -= 1;
            i = (i | (i - 1)) + 1;
        }
        position
    }
}
