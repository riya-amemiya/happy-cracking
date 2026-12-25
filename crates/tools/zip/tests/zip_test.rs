use std::io::{Cursor, Write};
use std::sync::OnceLock;

use hc_encoding::hex::decode_hex;
use hc_zip::{Archive, Encryption, Error, LANES, Method, Strength};
use zip::unstable::write::FileOptionsExt;
use zip::write::{FileOptionExtension, FileOptions, FullFileOptions, SimpleFileOptions, ZipWriter};
use zip::{AesMode, CompressionMethod};

const FLAG: &[u8] = b"flag{hc_zip_reads_this_entry}";
const SHORT: &[u8] = b"flag{ae2}";
const LIMIT: usize = 1 << 24;
const CENTRAL: &[u8] = b"PK\x01\x02";
const UNICODE_PATH: u16 = 0x7075;

fn single<T: FileOptionExtension>(
    name: &str,
    options: FileOptions<'_, '_, T>,
    content: &[u8],
) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file(name, options).unwrap();
    writer.write_all(content).unwrap();
    writer.finish().unwrap().into_inner()
}

fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
}

fn deflated() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}

fn password() -> [u8; 6] {
    decode_hex("733363726574").unwrap().try_into().unwrap()
}

fn wrong_password() -> [u8; 5] {
    decode_hex("77726f6e67").unwrap().try_into().unwrap()
}

fn no_password() -> [u8; 0] {
    decode_hex("").unwrap().try_into().unwrap()
}

fn password_text() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| String::from_utf8(password().to_vec()).unwrap())
}

fn zipcrypto(options: SimpleFileOptions) -> SimpleFileOptions {
    options
        .with_deprecated_encryption(password_text().as_bytes())
        .unwrap()
}

fn aes(mode: AesMode) -> SimpleFileOptions {
    deflated().with_aes_encryption(mode, password_text())
}

fn noise(len: usize) -> Vec<u8> {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

fn central(bytes: &[u8]) -> usize {
    bytes
        .windows(CENTRAL.len())
        .position(|window| window == CENTRAL)
        .unwrap()
}

fn read(bytes: &[u8], password: &[u8]) -> Option<Vec<u8>> {
    Archive::parse(bytes, 16).ok()?.entries()[0].decrypt(password, LIMIT)
}

fn crc_byte(crc: u32, byte: u8) -> u32 {
    (0..8).fold(crc ^ u32::from(byte), |crc, _| {
        (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
    })
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |crc, &byte| crc_byte(crc, byte))
}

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
        self.0[0] = crc_byte(self.0[0], byte);
        self.0[1] = self.0[1]
            .wrapping_add(self.0[0] & 0xFF)
            .wrapping_mul(0x0808_8405)
            .wrapping_add(1);
        self.0[2] = crc_byte(self.0[2], self.0[1].to_be_bytes()[0]);
    }

    fn encrypt(&mut self, byte: u8) -> u8 {
        let [low, high, ..] = self.0[2].to_le_bytes();
        let stream = u16::from_le_bytes([low, high]) | 2;
        let cipher = byte ^ stream.wrapping_mul(stream ^ 1).to_be_bytes()[0];
        self.update(byte);
        cipher
    }
}

fn zipcrypto_checked_by_crc(content: &[u8]) -> Vec<u8> {
    let crc = crc32(content);
    let mut keys = Keys::new(&password());
    let mut header = [0x5A; 12];
    header[11] = crc.to_be_bytes()[0];
    let body: Vec<u8> = header
        .iter()
        .chain(content)
        .map(|&byte| keys.encrypt(byte))
        .collect();
    let name = b"flag.txt";
    let size = u32::try_from(content.len()).unwrap().to_le_bytes();
    let packed = u32::try_from(body.len()).unwrap().to_le_bytes();
    let common = [
        &1_u16.to_le_bytes()[..],
        &0_u16.to_le_bytes(),
        &0_u16.to_le_bytes(),
        &0_u16.to_le_bytes(),
        &crc.to_le_bytes(),
        &packed,
        &size,
        &8_u16.to_le_bytes(),
        &0_u16.to_le_bytes(),
    ]
    .concat();
    let local = [
        &b"PK\x03\x04"[..],
        &20_u16.to_le_bytes(),
        &common,
        name,
        &body,
    ]
    .concat();
    let directory = [
        CENTRAL,
        &20_u16.to_le_bytes(),
        &20_u16.to_le_bytes(),
        &common,
        &[0; 14],
        name,
    ]
    .concat();
    let end = [
        &b"PK\x05\x06"[..],
        &[0; 4],
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &u32::try_from(directory.len()).unwrap().to_le_bytes(),
        &u32::try_from(local.len()).unwrap().to_le_bytes(),
        &[0; 2],
    ]
    .concat();
    [local, directory, end].concat()
}

#[test]
fn bytes_without_an_end_record_are_refused() {
    assert_eq!(
        Archive::parse(b"flag{not a zip}", 16).err(),
        Some(Error::NoEndRecord)
    );
}

#[test]
fn archive_with_more_entries_than_the_limit_is_refused() {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for name in ["a.txt", "b.txt"] {
        writer.start_file(name, stored()).unwrap();
        writer.write_all(FLAG).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    assert_eq!(
        Archive::parse(&bytes, 1).err(),
        Some(Error::TooManyEntries { count: 2, limit: 1 })
    );
}

#[test]
fn archive_without_its_central_directory_is_malformed() {
    let mut bytes = single("flag.txt", stored(), FLAG);
    let at = central(&bytes);
    bytes[at..at + 4].fill(0);
    assert_eq!(
        Archive::parse(&bytes, 16).err(),
        Some(Error::Malformed("central directory not found"))
    );
}

#[test]
fn error_messages_name_the_problem() {
    assert_eq!(
        [
            Error::NoEndRecord.to_string(),
            Error::TooManyEntries { count: 9, limit: 4 }.to_string(),
            Error::Malformed("central directory not found").to_string(),
        ],
        [
            "no end of central directory record",
            "the archive holds 9 entries, more than 4",
            "central directory not found",
        ]
    );
}

#[test]
fn plain_stored_entry_reads_back_its_bytes() {
    assert_eq!(
        read(&single("flag.txt", stored(), FLAG), &no_password()).as_deref(),
        Some(FLAG)
    );
}

#[test]
fn plain_deflated_entry_reads_back_its_bytes() {
    assert_eq!(
        read(&single("flag.txt", deflated(), FLAG), &no_password()).as_deref(),
        Some(FLAG)
    );
}

#[test]
fn empty_entry_reads_back_as_no_bytes() {
    assert_eq!(
        read(&single("empty.txt", deflated(), b""), &no_password()),
        Some(Vec::new())
    );
}

#[test]
fn plain_entry_reports_its_name_method_and_sizes() {
    let bytes = single("flag.txt", stored(), FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.name().into_owned(),
            entry.method(),
            entry.encryption(),
            entry.encrypted(),
            entry.size(),
            entry.compressed_size(),
            entry.crc32(),
        ),
        (
            String::from("flag.txt"),
            Method::Stored,
            Encryption::None,
            false,
            FLAG.len() as u64,
            FLAG.len() as u64,
            crc32(FLAG),
        )
    );
}

#[test]
fn check_on_a_plain_entry_accepts_any_password() {
    let bytes = single("flag.txt", stored(), FLAG);
    assert!(Archive::parse(&bytes, 16).unwrap().entries()[0].check(&wrong_password()));
}

#[test]
fn entry_with_a_wrong_crc_is_refused() {
    let mut bytes = single("flag.txt", stored(), FLAG);
    let at = central(&bytes) + 16;
    bytes[at..at + 4].fill(0xFF);
    assert_eq!(read(&bytes, &no_password()), None);
}

#[test]
fn deflated_output_past_the_limit_is_refused() {
    let bytes = single("flag.txt", deflated(), FLAG);
    assert_eq!(
        Archive::parse(&bytes, 16).unwrap().entries()[0].decrypt(&no_password(), FLAG.len() - 1),
        None
    );
}

#[test]
fn stored_output_past_the_limit_is_refused() {
    let bytes = single("flag.txt", stored(), FLAG);
    assert_eq!(
        Archive::parse(&bytes, 16).unwrap().entries()[0].decrypt(&no_password(), FLAG.len() - 1),
        None
    );
}

#[test]
fn unsupported_method_is_reported_and_not_read() {
    let mut bytes = single("flag.txt", stored(), FLAG);
    let at = central(&bytes) + 10;
    bytes[at..at + 2].copy_from_slice(&12_u16.to_le_bytes());
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (entry.method(), entry.decrypt(&no_password(), LIMIT)),
        (Method::Unsupported(12), None)
    );
}

#[test]
fn entry_without_its_local_header_keeps_the_error_in_its_data() {
    let mut bytes = single("flag.txt", stored(), FLAG);
    bytes[..4].fill(0);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.data(),
            entry.check(&no_password()),
            entry.decrypt(&no_password(), LIMIT)
        ),
        (
            Err(Error::Malformed("local file header without its signature")),
            false,
            None
        )
    );
}

#[test]
fn archive_after_a_prefix_is_read_through_the_shift() {
    let bytes = [&[0x90; 64][..], &single("flag.txt", deflated(), FLAG)].concat();
    assert_eq!(read(&bytes, &no_password()).as_deref(), Some(FLAG));
}

#[test]
fn zip64_entry_reads_back_its_bytes() {
    assert_eq!(
        read(
            &single("flag.txt", deflated().large_file(true), FLAG),
            &no_password()
        )
        .as_deref(),
        Some(FLAG)
    );
}

#[test]
fn zipcrypto_entry_is_reported_with_its_data_descriptor() {
    let bytes = single("flag.txt", zipcrypto(deflated()), FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (entry.encryption(), entry.encrypted(), entry.flags() & 8),
        (Encryption::ZipCrypto, true, 8)
    );
}

#[test]
fn zipcrypto_check_accepts_the_password() {
    let bytes = single("flag.txt", zipcrypto(deflated()), FLAG);
    assert!(Archive::parse(&bytes, 16).unwrap().entries()[0].check(&password()));
}

#[test]
fn zipcrypto_deflated_entry_decrypts_with_the_password() {
    assert_eq!(
        read(
            &single("flag.txt", zipcrypto(deflated()), FLAG),
            &password()
        )
        .as_deref(),
        Some(FLAG)
    );
}

#[test]
fn zipcrypto_stored_entry_decrypts_with_the_password() {
    assert_eq!(
        read(&single("flag.txt", zipcrypto(stored()), FLAG), &password()).as_deref(),
        Some(FLAG)
    );
}

#[test]
fn zipcrypto_decrypt_refuses_a_wrong_password() {
    assert_eq!(
        read(
            &single("flag.txt", zipcrypto(deflated()), FLAG),
            &wrong_password()
        ),
        None
    );
}

#[test]
fn zipcrypto_entry_longer_than_every_probe_decrypts_with_the_password() {
    let content = noise(300_000);
    assert_eq!(
        read(
            &single("noise.bin", zipcrypto(deflated()), &content),
            &password()
        ),
        Some(content)
    );
}

#[test]
fn zipcrypto_entry_longer_than_every_probe_refuses_wrong_passwords() {
    let bytes = single("noise.bin", zipcrypto(deflated()), &noise(300_000));
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert!((0..2000).all(|index| {
        entry
            .decrypt(format!("w{index}").as_bytes(), LIMIT)
            .is_none()
    }));
}

#[test]
fn zipcrypto_entry_checked_against_its_crc_decrypts_with_the_password() {
    let bytes = zipcrypto_checked_by_crc(FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.flags() & 8,
            entry.check(&password()),
            entry.decrypt(&password(), LIMIT).as_deref()
        ),
        (0, true, Some(FLAG))
    );
}

#[test]
fn zipcrypto_entry_checked_against_its_crc_refuses_a_wrong_password() {
    assert_eq!(
        read(&zipcrypto_checked_by_crc(FLAG), &wrong_password()),
        None
    );
}

#[test]
fn aes128_entry_decrypts_with_the_password() {
    let bytes = single("flag.txt", aes(AesMode::Aes128), FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.method(),
            entry.encryption(),
            entry.decrypt(&password(), LIMIT).as_deref()
        ),
        (
            Method::Deflated,
            Encryption::Aes {
                strength: Strength::Aes128,
                version: 1
            },
            Some(FLAG)
        )
    );
}

#[test]
fn aes192_entry_decrypts_with_the_password() {
    let bytes = single("flag.txt", aes(AesMode::Aes192), FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.encryption(),
            entry.decrypt(&password(), LIMIT).as_deref()
        ),
        (
            Encryption::Aes {
                strength: Strength::Aes192,
                version: 1
            },
            Some(FLAG)
        )
    );
}

#[test]
fn aes256_entry_decrypts_with_the_password() {
    let bytes = single("flag.txt", aes(AesMode::Aes256), FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.encryption(),
            entry.decrypt(&password(), LIMIT).as_deref()
        ),
        (
            Encryption::Aes {
                strength: Strength::Aes256,
                version: 1
            },
            Some(FLAG)
        )
    );
}

#[test]
fn aes_check_accepts_the_password() {
    let bytes = single("flag.txt", aes(AesMode::Aes256), FLAG);
    assert!(Archive::parse(&bytes, 16).unwrap().entries()[0].check(&password()));
}

#[test]
fn aes_check_lanes_accepts_only_the_password() {
    for mode in [AesMode::Aes128, AesMode::Aes192, AesMode::Aes256] {
        let bytes = single("flag.txt", aes(mode), FLAG);
        let archive = Archive::parse(&bytes, 16).unwrap();
        let (right, wrong) = (password(), wrong_password());
        let mut passwords: [&[u8]; LANES] = [&wrong; LANES];
        passwords[5] = &right;
        let checks = archive.entries()[0].check_lanes(passwords);
        assert!(checks[5]);
        assert_eq!(
            checks,
            passwords.map(|word| archive.entries()[0].check(word))
        );
    }
}

#[test]
fn zipcrypto_check_lanes_agrees_with_check() {
    let bytes = single("flag.txt", zipcrypto(stored()), FLAG);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let (right, wrong) = (password(), wrong_password());
    let mut passwords: [&[u8]; LANES] = [&wrong; LANES];
    passwords[2] = &right;
    let checks = archive.entries()[0].check_lanes(passwords);
    assert!(checks[2]);
    assert_eq!(
        checks,
        passwords.map(|word| archive.entries()[0].check(word))
    );
}

#[test]
fn aes_decrypt_refuses_a_wrong_password() {
    assert_eq!(
        read(
            &single("flag.txt", aes(AesMode::Aes256), FLAG),
            &wrong_password()
        ),
        None
    );
}

#[test]
fn aes_entry_longer_than_one_counter_batch_decrypts_with_the_password() {
    let content = noise(10_000);
    assert_eq!(
        read(
            &single("noise.bin", aes(AesMode::Aes128), &content),
            &password()
        ),
        Some(content)
    );
}

#[test]
fn ae2_entry_decrypts_without_its_crc() {
    let mut bytes = single("flag.txt", aes(AesMode::Aes256), SHORT);
    let at = central(&bytes) + 16;
    bytes[at..at + 4].fill(0xFF);
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (
            entry.encryption(),
            entry.decrypt(&password(), LIMIT).as_deref()
        ),
        (
            Encryption::Aes {
                strength: Strength::Aes256,
                version: 2
            },
            Some(SHORT)
        )
    );
}

#[test]
fn ae1_entry_with_a_wrong_crc_is_refused() {
    let mut bytes = single("flag.txt", aes(AesMode::Aes256), FLAG);
    let at = central(&bytes) + 16;
    bytes[at..at + 4].fill(0xFF);
    assert_eq!(read(&bytes, &password()), None);
}

#[test]
fn utf8_name_is_read_as_utf8() {
    let name = "\u{30d5}\u{30e9}\u{30b0}.txt";
    let bytes = single(name, stored(), FLAG);
    assert_eq!(
        Archive::parse(&bytes, 16).unwrap().entries()[0].name(),
        name
    );
}

#[test]
fn name_that_is_not_utf8_is_decoded_as_cp437() {
    let mut bytes = single("x.txt", stored(), FLAG);
    let at = central(&bytes) + 46;
    bytes[at] = 0x82;
    let archive = Archive::parse(&bytes, 16).unwrap();
    let entry = &archive.entries()[0];
    assert_eq!(
        (entry.name().into_owned(), entry.name_raw()),
        (String::from("\u{e9}.txt"), &b"\x82.txt"[..])
    );
}

fn with_unicode_path(crc: u32) -> Vec<u8> {
    let mut options = FullFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .validate_extra_fields(false);
    let field = [&[1][..], &crc.to_le_bytes(), "\u{e9}.txt".as_bytes()].concat();
    options.add_extra_field(UNICODE_PATH, field, true).unwrap();
    single("x.txt", options, FLAG)
}

#[test]
fn unicode_path_field_names_the_entry_when_its_crc_matches() {
    let bytes = with_unicode_path(crc32(b"x.txt"));
    assert_eq!(
        Archive::parse(&bytes, 16).unwrap().entries()[0].name(),
        "\u{e9}.txt"
    );
}

#[test]
fn unicode_path_field_with_another_crc_is_ignored() {
    let bytes = with_unicode_path(crc32(b"y.txt"));
    assert_eq!(
        Archive::parse(&bytes, 16).unwrap().entries()[0].name(),
        "x.txt"
    );
}

#[test]
fn strength_lengths_follow_the_key_size() {
    assert_eq!(
        [Strength::Aes128, Strength::Aes192, Strength::Aes256]
            .map(|strength| (strength.key_len(), strength.salt_len())),
        [(16, 8), (24, 12), (32, 16)]
    );
}
