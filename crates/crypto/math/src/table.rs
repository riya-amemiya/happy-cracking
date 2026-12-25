const EMPTY: u32 = u32::MAX;

pub(crate) struct Table {
    keys: Vec<u64>,
    values: Vec<u32>,
    shift: u32,
}

impl Table {
    pub(crate) fn new(entries: usize) -> Self {
        let size = (entries + entries / 2 + 1).next_power_of_two().max(2);
        Self {
            keys: vec![0; size],
            values: vec![EMPTY; size],
            shift: 64 - size.trailing_zeros(),
        }
    }

    fn slot(&self, key: u64) -> usize {
        (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> self.shift) as usize
    }

    pub(crate) fn insert(&mut self, key: u64, value: u32) {
        let mask = self.keys.len() - 1;
        let mut at = self.slot(key);
        while self.values[at] != EMPTY {
            if self.keys[at] == key {
                return;
            }
            at = (at + 1) & mask;
        }
        self.keys[at] = key;
        self.values[at] = value;
    }

    pub(crate) fn get(&self, key: u64) -> Option<u32> {
        let mask = self.keys.len() - 1;
        let mut at = self.slot(key);
        while self.values[at] != EMPTY {
            if self.keys[at] == key {
                return Some(self.values[at]);
            }
            at = (at + 1) & mask;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_returns_inserted_value() {
        let mut table = Table::new(4);
        table.insert(10, 1);
        table.insert(u64::MAX, 2);
        assert_eq!(table.get(10), Some(1));
        assert_eq!(table.get(u64::MAX), Some(2));
    }

    #[test]
    fn test_get_misses_absent_key() {
        let mut table = Table::new(4);
        table.insert(10, 1);
        assert_eq!(table.get(11), None);
    }

    #[test]
    fn test_insert_keeps_first_value_of_key() {
        let mut table = Table::new(4);
        table.insert(10, 1);
        table.insert(10, 2);
        assert_eq!(table.get(10), Some(1));
    }

    #[test]
    fn test_table_of_no_entries_holds_one() {
        let mut table = Table::new(0);
        table.insert(0, 0);
        assert_eq!(table.get(0), Some(0));
    }

    #[test]
    fn test_colliding_keys_stay_apart() {
        let mut table = Table::new(1000);
        for key in 0..1000u64 {
            table.insert(key << 32, key as u32);
        }
        for key in 0..1000u64 {
            assert_eq!(table.get(key << 32), Some(key as u32));
        }
    }
}
