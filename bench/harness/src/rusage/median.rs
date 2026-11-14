use super::RunSample;

pub(super) fn median_f64(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    }
}

pub(super) fn median_u64(xs: &mut [u64]) -> u64 {
    xs.sort_unstable();
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2
    }
}

pub(super) fn median_of<T: Copy, F: Fn(&RunSample) -> Option<T>>(
    samples: &[RunSample],
    get: F,
    reduce: fn(&mut [T]) -> T,
) -> Option<T> {
    let mut xs: Vec<T> = samples.iter().filter_map(&get).collect();
    if xs.is_empty() {
        None
    } else {
        Some(reduce(&mut xs))
    }
}
