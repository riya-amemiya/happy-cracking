#[derive(Clone, Debug)]
pub(crate) struct SparseSet {
    dense: Vec<u32>,
    sparse: Vec<u32>,
}

impl SparseSet {
    pub(crate) fn new(capacity: usize) -> SparseSet {
        SparseSet {
            dense: Vec::with_capacity(capacity),
            sparse: vec![0; capacity],
        }
    }

    #[inline]
    pub(crate) fn contains(&self, id: u32) -> bool {
        let i = self.sparse[id as usize] as usize;
        i < self.dense.len() && self.dense[i] == id
    }

    #[inline]
    pub(crate) fn insert(&mut self, id: u32) -> bool {
        if self.contains(id) {
            return false;
        }
        self.sparse[id as usize] = self.dense.len() as u32;
        self.dense.push(id);
        true
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.dense.clear();
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.dense.len()
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.dense.is_empty()
    }

    #[inline]
    pub(crate) fn get(&self, index: usize) -> u32 {
        self.dense[index]
    }

    pub(crate) fn as_slice(&self) -> &[u32] {
        &self.dense
    }
}
