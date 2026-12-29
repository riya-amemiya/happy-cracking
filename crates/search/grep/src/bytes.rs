use std::fmt::Write as _;

pub use decodin::{Decoded, decode, decode_utf8};

#[must_use]
pub fn debug_bytes(bytes: &[u8]) -> String {
    let mut out = String::from("\"");
    let mut pos = 0;
    while pos < bytes.len() {
        let (ch, len) = decode_utf8(&bytes[pos..]);
        let chunk = &bytes[pos..pos + len];
        match ch {
            Some('\0') => out.push_str("\\0"),
            Some(c @ '\x01'..='\x7f') => {
                let _ = write!(out, "{}", (c as u8).escape_ascii());
            }
            Some(c) => {
                let _ = write!(out, "{}", c.escape_debug());
            }
            None => {
                for &b in chunk {
                    let _ = write!(out, "\\x{b:02x}");
                }
            }
        }
        pos += len;
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_bytes_matches_bstr() {
        assert_eq!(debug_bytes(b"\x00"), "\"\\0\"");
        assert_eq!(debug_bytes(b"\xff"), "\"\\xff\"");
        assert_eq!(debug_bytes(b"a\tb\n"), "\"a\\tb\\n\"");
        assert_eq!(debug_bytes("\u{2603}".as_bytes()), "\"\u{2603}\"");
        assert_eq!(debug_bytes(b"\x7f\""), "\"\\x7f\\\"\"");
    }
}
