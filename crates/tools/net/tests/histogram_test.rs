use hc_net::httpload::histogram::Histogram;

const MAX: u64 = 60_000_000_000;

fn filled(values: &[u64]) -> Histogram {
    let mut hist = Histogram::new(MAX);
    for &value in values {
        hist.record(value);
    }
    hist
}

#[test]
fn empty_histogram_reports_zero() {
    let hist = Histogram::new(MAX);
    assert_eq!(hist.value_at_quantile(0.5), 0);
    assert_eq!(hist.value_at_quantile(0.99), 0);
    assert!(hist.stdev().abs() < f64::EPSILON);
}

#[test]
fn values_below_2048_keep_unit_resolution() {
    let values: Vec<u64> = (1..=2000).collect();
    let hist = filled(&values);
    assert_eq!(hist.value_at_quantile(0.5), 1000);
    assert_eq!(hist.value_at_quantile(0.99), 1980);
    assert_eq!(hist.value_at_quantile(1.0), 2000);
}

#[test]
fn quantile_returns_the_highest_value_of_its_bin() {
    assert_eq!(filled(&[2049]).value_at_quantile(0.5), 2049);
    assert_eq!(filled(&[4096]).value_at_quantile(0.5), 4099);
    assert_eq!(filled(&[1_000_000]).value_at_quantile(0.5), 1_000_447);
}

#[test]
fn quantile_zero_returns_the_lowest_value_of_its_bin() {
    assert_eq!(filled(&[4099, 9000]).value_at_quantile(0.0), 4096);
}

#[test]
fn quantile_above_one_is_capped() {
    let hist = filled(&[10, 20, 30]);
    assert_eq!(hist.value_at_quantile(1.5), 30);
}

#[test]
fn quantile_rounds_the_rank_up() {
    let hist = filled(&[10, 20, 30, 40]);
    assert_eq!(hist.value_at_quantile(0.5), 20);
    assert_eq!(hist.value_at_quantile(0.51), 30);
}

#[test]
fn values_above_the_maximum_count_as_the_maximum() {
    let above = filled(&[MAX + 1_000_000]);
    let at = filled(&[MAX]);
    assert_eq!(above.value_at_quantile(0.5), at.value_at_quantile(0.5));
}

#[test]
fn add_matches_recording_every_value_in_one_histogram() {
    let mut left = filled(&[5, 70_000, 3_000_000]);
    let right = filled(&[12, 12, 900_000_000]);
    left.add(&right);
    let all = filled(&[5, 70_000, 3_000_000, 12, 12, 900_000_000]);
    for quantile in [0.0, 0.25, 0.5, 0.75, 0.9, 1.0] {
        assert_eq!(
            left.value_at_quantile(quantile),
            all.value_at_quantile(quantile)
        );
    }
    assert_eq!(left.stdev().to_bits(), all.stdev().to_bits());
}

#[test]
fn stdev_of_one_value_is_zero() {
    assert!(filled(&[123_456]).stdev().abs() < f64::EPSILON);
}

#[test]
fn stdev_of_exact_values() {
    assert!((filled(&[1, 3]).stdev() - 1.0).abs() < f64::EPSILON);
}

#[test]
fn stdev_takes_the_middle_of_each_bin() {
    assert!((filled(&[4096, 4100]).stdev() - 2.0).abs() < f64::EPSILON);
}
