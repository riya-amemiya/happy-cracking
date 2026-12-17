use hc_tls_provider::aead::{Aead, TAG_LEN};

use crate::Error;
use crate::suites::Cipher;

pub const CHANGE_CIPHER_SPEC: u8 = 20;
pub const ALERT: u8 = 21;
pub const HANDSHAKE: u8 = 22;
pub const APPLICATION_DATA: u8 = 23;
pub const MAX_PLAINTEXT: usize = 16384;
pub const MAX_CIPHERTEXT: usize = MAX_PLAINTEXT + 2048;
pub const MAX_TLS13_CIPHERTEXT: usize = MAX_PLAINTEXT + 256;
pub const HEADER_LEN: usize = 5;

fn nonce(iv: &[u8; 12], seq: u64) -> [u8; 12] {
    let mut out = *iv;
    for (byte, seq_byte) in out[4..].iter_mut().zip(seq.to_be_bytes()) {
        *byte ^= seq_byte;
    }
    out
}

fn tls12_aad(seq: u64, typ: u8, len: usize) -> [u8; 13] {
    let mut aad = [0u8; 13];
    aad[..8].copy_from_slice(&seq.to_be_bytes());
    aad[8] = typ;
    aad[9] = 3;
    aad[10] = 3;
    aad[11..].copy_from_slice(&u16::try_from(len).unwrap_or(u16::MAX).to_be_bytes());
    aad
}

fn header(typ: u8, version: u16, len: usize) -> [u8; HEADER_LEN] {
    let [major, minor] = version.to_be_bytes();
    let [high, low] = u16::try_from(len).unwrap_or(u16::MAX).to_be_bytes();
    [typ, major, minor, high, low]
}

pub fn plain(typ: u8, version: u16, data: &[u8], out: &mut Vec<u8>) {
    for chunk in data.chunks(MAX_PLAINTEXT) {
        out.extend_from_slice(&header(typ, version, chunk.len()));
        out.extend_from_slice(chunk);
    }
}

pub enum Sealer {
    Plain,
    Tls13 {
        aead: Aead,
        iv: [u8; 12],
        seq: u64,
    },
    Tls12 {
        aead: Aead,
        iv: [u8; 12],
        explicit: bool,
        seq: u64,
    },
}

impl Sealer {
    pub fn tls13(cipher: Cipher, key: &[u8], iv: [u8; 12]) -> Result<Self, Error> {
        Ok(Self::Tls13 {
            aead: cipher.aead(key).ok_or(Error::Internal)?,
            iv,
            seq: 0,
        })
    }

    pub fn tls12(cipher: Cipher, key: &[u8], iv: &[u8], extra: &[u8]) -> Result<Self, Error> {
        let mut full = [0u8; 12];
        full[..iv.len()].copy_from_slice(iv);
        full[iv.len()..iv.len() + extra.len()].copy_from_slice(extra);
        Ok(Self::Tls12 {
            aead: cipher.aead(key).ok_or(Error::Internal)?,
            iv: full,
            explicit: !extra.is_empty(),
            seq: 0,
        })
    }

    pub fn seq(&self) -> u64 {
        match self {
            Self::Plain => 0,
            Self::Tls13 { seq, .. } | Self::Tls12 { seq, .. } => *seq,
        }
    }

    pub fn seal(&mut self, typ: u8, data: &[u8], out: &mut Vec<u8>) -> Result<(), Error> {
        for chunk in data.chunks(MAX_PLAINTEXT) {
            self.seal_one(typ, chunk, out)?;
        }
        Ok(())
    }

    fn seal_one(&mut self, typ: u8, data: &[u8], out: &mut Vec<u8>) -> Result<(), Error> {
        match self {
            Self::Plain => plain(typ, 0x0303, data, out),
            Self::Tls13 { aead, iv, seq } => {
                let head = header(APPLICATION_DATA, 0x0303, data.len() + 1 + TAG_LEN);
                out.extend_from_slice(&head);
                let start = out.len();
                out.extend_from_slice(data);
                out.push(typ);
                let tag = aead.seal(&nonce(iv, *seq), &head, &mut out[start..]);
                out.extend_from_slice(&tag);
                *seq = seq.checked_add(1).ok_or(Error::Internal)?;
            }
            Self::Tls12 {
                aead,
                iv,
                explicit,
                seq,
            } => {
                let explicit_len = if *explicit { 8 } else { 0 };
                out.extend_from_slice(&header(typ, 0x0303, explicit_len + data.len() + TAG_LEN));
                let nonce = nonce(iv, *seq);
                if *explicit {
                    out.extend_from_slice(&nonce[4..]);
                }
                let start = out.len();
                out.extend_from_slice(data);
                let tag = aead.seal(&nonce, &tls12_aad(*seq, typ, data.len()), &mut out[start..]);
                out.extend_from_slice(&tag);
                *seq = seq.checked_add(1).ok_or(Error::Internal)?;
            }
        }
        Ok(())
    }
}

pub enum Opener {
    Plain,
    Tls13 { aead: Aead, iv: [u8; 12], seq: u64 },
    Tls12Gcm { aead: Aead, salt: [u8; 4], seq: u64 },
    Tls12ChaCha { aead: Aead, iv: [u8; 12], seq: u64 },
}

impl Opener {
    pub fn tls13(cipher: Cipher, key: &[u8], iv: [u8; 12]) -> Result<Self, Error> {
        Ok(Self::Tls13 {
            aead: cipher.aead(key).ok_or(Error::Internal)?,
            iv,
            seq: 0,
        })
    }

    pub fn tls12(cipher: Cipher, key: &[u8], iv: &[u8]) -> Result<Self, Error> {
        let aead = cipher.aead(key).ok_or(Error::Internal)?;
        if cipher.tls12_explicit_len() == 0 {
            let mut full = [0u8; 12];
            full.copy_from_slice(iv);
            Ok(Self::Tls12ChaCha {
                aead,
                iv: full,
                seq: 0,
            })
        } else {
            let mut salt = [0u8; 4];
            salt.copy_from_slice(iv);
            Ok(Self::Tls12Gcm { aead, salt, seq: 0 })
        }
    }

    pub fn is_tls13(&self) -> bool {
        matches!(self, Self::Tls13 { .. })
    }

    pub fn is_plain(&self) -> bool {
        matches!(self, Self::Plain)
    }

    pub fn open(&mut self, typ: u8, payload: &mut [u8]) -> Result<(u8, usize, usize), Error> {
        let len = payload.len();
        let (inner, start, end) = match self {
            Self::Plain => (typ, 0, len),
            Self::Tls13 { aead, iv, seq } => {
                if typ != APPLICATION_DATA {
                    return Err(Error::UnexpectedMessage);
                }
                let head = header(APPLICATION_DATA, 0x0303, len);
                let text = aead
                    .open_appended(&nonce(iv, *seq), &head, payload)
                    .map_err(|_| Error::BadRecordMac)?;
                *seq = seq.checked_add(1).ok_or(Error::Internal)?;
                if text.len() > MAX_PLAINTEXT + 1 {
                    return Err(Error::RecordOverflow);
                }
                let content = text
                    .iter()
                    .rposition(|&byte| byte != 0)
                    .ok_or(Error::UnexpectedMessage)?;
                if text[content] == CHANGE_CIPHER_SPEC {
                    return Err(Error::UnexpectedMessage);
                }
                (text[content], 0, content)
            }
            Self::Tls12Gcm { aead, salt, seq } => {
                let plain_len = len.checked_sub(8 + TAG_LEN).ok_or(Error::BadRecordMac)?;
                let mut nonce = [0u8; 12];
                nonce[..4].copy_from_slice(salt);
                nonce[4..].copy_from_slice(&payload[..8]);
                aead.open_appended(&nonce, &tls12_aad(*seq, typ, plain_len), &mut payload[8..])
                    .map_err(|_| Error::BadRecordMac)?;
                *seq = seq.checked_add(1).ok_or(Error::Internal)?;
                (typ, 8, 8 + plain_len)
            }
            Self::Tls12ChaCha { aead, iv, seq } => {
                let plain_len = len.checked_sub(TAG_LEN).ok_or(Error::BadRecordMac)?;
                aead.open_appended(&nonce(iv, *seq), &tls12_aad(*seq, typ, plain_len), payload)
                    .map_err(|_| Error::BadRecordMac)?;
                *seq = seq.checked_add(1).ok_or(Error::Internal)?;
                (typ, 0, plain_len)
            }
        };
        if end - start > MAX_PLAINTEXT {
            return Err(Error::RecordOverflow);
        }
        Ok((inner, start, end))
    }
}
