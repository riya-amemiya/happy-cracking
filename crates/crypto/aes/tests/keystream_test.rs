use hc_aes::{Aes, TableAes};
use hc_encoding::hex::decode_hex;

struct XorShift(u64);

impl XorShift {
    fn fill(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            *byte = self.0 as u8;
        }
    }
}

fn ciphers() -> ([u8; 12], [(Aes, TableAes); 3]) {
    let nonce = decode_hex("cafebabefacedbaddecaf888")
        .unwrap()
        .try_into()
        .unwrap();
    let mut random = XorShift(0x2545_f491_4f6c_dd1d);
    let ciphers = [16, 24, 32].map(|len| {
        let mut key = vec![0; len];
        random.fill(&mut key);
        (Aes::new(&key).unwrap(), TableAes::new(&key).unwrap())
    });
    (nonce, ciphers)
}

fn counter_blocks(table: &TableAes, nonce: &[u8; 12], first: u32, len: usize) -> Vec<[u8; 16]> {
    (0..len)
        .map(|index| {
            let mut block = [0; 16];
            block[..12].copy_from_slice(nonce);
            block[12..].copy_from_slice(&first.wrapping_add(index as u32).to_be_bytes());
            table.encrypt_block(&mut block);
            block
        })
        .collect()
}

#[test]
fn keystream_fills_counter_blocks_like_table_aes() {
    let (nonce, ciphers) = ciphers();
    for (aes, table) in &ciphers {
        for (first, len) in [
            (1, 0),
            (1, 1),
            (2, 31),
            (2, 32),
            (2, 33),
            (1, 127),
            (2, 126),
            (2, 300),
            (0, 128),
            (128, 256),
            (130, 126),
            (130, 200),
            (160, 96),
            (161, 200),
            (96, 160),
            (200, 600),
            (0xffff_ff80, 256),
            (u32::MAX - 40, 100),
        ] {
            let mut blocks = vec![[0; 16]; len];
            aes.keystream(&nonce).fill(first, &mut blocks);
            assert_eq!(
                blocks,
                counter_blocks(table, &nonce, first, len),
                "counter {first}, {len} blocks"
            );
        }
    }
}

#[test]
fn keystream_fills_consecutive_and_distant_counters_in_one_stream() {
    let (nonce, ciphers) = ciphers();
    for (aes, table) in &ciphers {
        let mut keystream = aes.keystream(&nonce);
        for (first, len) in [
            (1, 127),
            (128, 256),
            (384, 40),
            (424, 64),
            (0x0001_0000, 128),
            (0x0001_0080, 33),
            (2, 300),
        ] {
            let mut blocks = vec![[0; 16]; len];
            keystream.fill(first, &mut blocks);
            assert_eq!(
                blocks,
                counter_blocks(table, &nonce, first, len),
                "counter {first}, {len} blocks"
            );
        }
    }
}
