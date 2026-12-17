#[must_use]
pub fn rot13(input: &str) -> String {
    rotate(input, 13)
}

#[must_use]
pub fn rot47(input: &str) -> String {
    let mut bytes = input.as_bytes().to_vec();
    rot47_bytes(&mut bytes);
    String::from_utf8(bytes).expect("rot47: only ASCII bytes were modified")
}

// 符号付き比較と分岐なしの選択に揃えると、LLVM が SSE2 などのベクトル命令へ自動ベクトル化する
fn rot47_bytes(bytes: &mut [u8]) {
    for b in bytes {
        let c = *b;
        let rotated = c.wrapping_add(47).wrapping_sub(if c > 79 { 94 } else { 0 });
        *b = if c.wrapping_sub(33) < 94 { rotated } else { c };
    }
}

fn rotate_bytes(bytes: &mut [u8], shift: u8) {
    if shift == 0 {
        return;
    }
    let wrap_upper = (b'Z' - shift) as i8;
    let wrap_lower = (b'z' - shift) as i8;
    for b in bytes {
        let c = *b;
        let s = c as i8;
        let upper = (s > b'A' as i8 - 1) && (s < b'Z' as i8 + 1);
        let lower = (s > b'a' as i8 - 1) && (s < b'z' as i8 + 1);
        let wrap = (upper && (s > wrap_upper)) || (lower && (s > wrap_lower));
        let rotated = c
            .wrapping_add(shift)
            .wrapping_sub(if wrap { 26 } else { 0 });
        *b = if upper || lower { rotated } else { c };
    }
}

#[must_use]
pub fn rotate(input: &str, shift: u8) -> String {
    let mut bytes = input.as_bytes().to_vec();
    rotate_bytes(&mut bytes, shift % 26);
    String::from_utf8(bytes).expect("rotate: only ASCII bytes were modified")
}
