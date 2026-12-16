const HALF_MAGNITUDE: u32 = 10;
const SUB_BUCKET_MASK: u64 = (1 << (HALF_MAGNITUDE + 1)) - 1;
const LEADING_ZERO_BASE: u32 = 64 - (HALF_MAGNITUDE + 1);

pub struct Histogram {
    counts: Vec<u64>,
    max: u64,
    total: u64,
}

impl Histogram {
    #[must_use]
    pub fn new(max: u64) -> Self {
        let buckets = (64 - (max | SUB_BUCKET_MASK).leading_zeros()) - HALF_MAGNITUDE;
        Self {
            counts: vec![0; ((buckets + 1) as usize) << HALF_MAGNITUDE],
            max,
            total: 0,
        }
    }

    pub fn record(&mut self, value: u64) {
        let value = value.min(self.max);
        let bucket = LEADING_ZERO_BASE - (value | SUB_BUCKET_MASK).leading_zeros();
        let index = ((value >> bucket) as usize) + ((bucket as usize) << HALF_MAGNITUDE);
        self.counts[index] += 1;
        self.total += 1;
    }

    pub fn add(&mut self, other: &Self) {
        for (count, more) in self.counts.iter_mut().zip(&other.counts) {
            *count = count.saturating_add(*more);
        }
        self.total = self.total.saturating_add(other.total);
    }

    #[must_use]
    pub fn value_at_quantile(&self, quantile: f64) -> u64 {
        let quantile = if quantile > 1.0 { 1.0 } else { quantile };
        let target = ((quantile * self.total as f64).ceil() as u64).max(1);
        let mut seen = 0u64;
        let (chunks, _) = self.counts.as_chunks::<8>();
        let mut base = 0;
        for chunk in chunks {
            let sum: u64 = chunk.iter().sum();
            if seen + sum >= target {
                break;
            }
            seen += sum;
            base += 8;
        }
        for (offset, count) in self.counts[base..].iter().enumerate() {
            seen += count;
            if seen >= target {
                let (low, width) = bin(base + offset);
                return if quantile == 0.0 {
                    low
                } else {
                    low + width - 1
                };
            }
        }
        0
    }

    #[must_use]
    pub fn stdev(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        let total = self.total as f64;
        let recorded = || {
            self.counts
                .iter()
                .enumerate()
                .filter(|(_, count)| **count != 0)
                .map(|(index, count)| {
                    let (low, width) = bin(index);
                    ((low + (width >> 1)) as f64, *count as f64)
                })
        };
        let mean = recorded().fold(0.0, |sum, (value, count)| sum + value * count / total);
        let spread = recorded().fold(0.0, |sum, (value, count)| {
            let deviation = value - mean;
            sum + (deviation * deviation) * count
        });
        (spread / total).sqrt()
    }
}

fn bin(index: usize) -> (u64, u64) {
    let bucket = (index >> HALF_MAGNITUDE).saturating_sub(1);
    let sub = index - (bucket << HALF_MAGNITUDE);
    ((sub as u64) << bucket, 1 << bucket)
}
