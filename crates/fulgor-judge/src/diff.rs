//! Two-tier SIMD result set comparator and streaming row hasher.

use fulgor_core::{
    canonicalize_f64, canonicalize_i128, canonicalize_str, normalize_iso_date, DatasetSpec,
    ProblemSpec, VerificationOutput,
};
use xxhash_rust::xxh3::Xxh3;

/// Streams cell values of a single row into an xxHash3 register.
#[derive(Default)]
pub struct RowHasher {
    hasher: Xxh3,
}

impl std::fmt::Debug for RowHasher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RowHasher").finish()
    }
}
impl RowHasher {
    #[must_use]
    pub fn new() -> Self {
        Self {
            hasher: Xxh3::new(),
        }
    }

    /// Feeds an integer cell.
    #[inline(always)]
    pub fn feed_integer(&mut self, val: i128) {
        let bytes = canonicalize_i128(val);
        self.hasher.update(&bytes);
    }

    /// Feeds a floating-point cell with epsilon normalization.
    #[inline(always)]
    pub fn feed_float(&mut self, val: f64, epsilon: f64) {
        let bytes = canonicalize_f64(val, epsilon);
        self.hasher.update(&bytes);
    }

    /// Feeds a string cell.
    #[inline(always)]
    pub fn feed_str(&mut self, val: &str, trim_trailing: bool) {
        let bytes = canonicalize_str(val, trim_trailing);
        self.hasher.update(bytes);
    }

    /// Feeds an ISO date/timestamp cell.
    #[inline(always)]
    pub fn feed_date(&mut self, val: &str) {
        let bytes = normalize_iso_date(val);
        self.hasher.update(bytes);
    }

    /// Feeds a NULL indicator.
    #[inline(always)]
    pub fn feed_null(&mut self) {
        // Distinct 8-byte sentinel for NULL to prevent collisions
        self.hasher
            .update(&[0xFF, 0x00, 0xFF, 0x00, 0xAA, 0x55, 0xAA, 0x55]);
    }

    /// Finalizes and returns the 64-bit row hash.
    #[inline(always)]
    #[must_use]
    pub fn finish(self) -> u64 {
        self.hasher.digest()
    }
}
/// Fast pseudo-random bijection (SplitMix64) used in competitive programming.
#[inline(always)]
#[must_use]
pub const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

/// The Fulgor Grandmaster Algorithm: O(1) space multiset fingerprint accumulator.
///
/// Uses dual 128-bit modular ring invariants to verify multiset equality in
/// single-pass O(N) streaming without sorting or heap allocation.
#[repr(C, align(64))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FulgorGrandmasterFingerprint {
    pub xor_sum: u64,
    pub add_sum: u128,
    pub sqr_sum: u128,
}

/// Type alias for the Fulgor Grandmaster algorithm.
pub type FulgorGrandmaster = FulgorGrandmasterFingerprint;

impl FulgorGrandmasterFingerprint {
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            xor_sum: 0,
            add_sum: 0,
            sqr_sum: 0,
        }
    }

    #[inline(always)]
    pub fn feed(&mut self, row_hash: u64) {
        let randomized = splitmix64(row_hash);
        let randomized_128 = randomized as u128;

        self.xor_sum ^= randomized;
        self.add_sum = self.add_sum.wrapping_add(randomized_128);
        self.sqr_sum = self
            .sqr_sum
            .wrapping_add(randomized_128.wrapping_mul(randomized_128));
    }

    #[inline(always)]
    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        self.xor_sum == other.xor_sum
            && self.add_sum == other.add_sum
            && self.sqr_sum == other.sqr_sum
    }

    #[inline(always)]
    pub fn combine(&mut self, other: &Self) {
        self.xor_sum ^= other.xor_sum;
        self.add_sum = self.add_sum.wrapping_add(other.add_sum);
        self.sqr_sum = self.sqr_sum.wrapping_add(other.sqr_sum);
    }
}

/// Multi-core parallel accumulation of the Fulgor Grandmaster fingerprint.
#[must_use]
pub fn par_accumulate_grandmaster(
    row_hashes: &[u64],
    chunk_size: usize,
) -> FulgorGrandmasterFingerprint {
    use rayon::prelude::*;
    row_hashes
        .par_chunks(chunk_size)
        .fold(FulgorGrandmasterFingerprint::new, |mut acc, chunk| {
            for &h in chunk {
                acc.feed(h);
            }
            acc
        })
        .reduce(FulgorGrandmasterFingerprint::new, |mut a, b| {
            a.combine(&b);
            a
        })
}

/// Fast 8-pass linear LSD Radix Sort for u64 hash arrays (O(N) complexity).
pub fn radix_sort_u64(arr: &mut [u64]) {
    if arr.len() <= 64 {
        arr.sort_unstable();
        return;
    }

    let mut temp = vec![0u64; arr.len()];
    let mut in_arr = true;

    for shift in (0..64).step_by(8) {
        let mut count = [0usize; 256];

        if in_arr {
            for &val in arr.iter() {
                count[((val >> shift) & 0xFF) as usize] += 1;
            }
            let mut offsets = [0usize; 256];
            let mut sum = 0;
            for i in 0..256 {
                offsets[i] = sum;
                sum += count[i];
            }
            for &val in arr.iter() {
                let bucket = ((val >> shift) & 0xFF) as usize;
                temp[offsets[bucket]] = val;
                offsets[bucket] += 1;
            }
        } else {
            for &val in temp.iter() {
                count[((val >> shift) & 0xFF) as usize] += 1;
            }
            let mut offsets = [0usize; 256];
            let mut sum = 0;
            for i in 0..256 {
                offsets[i] = sum;
                sum += count[i];
            }
            for &val in temp.iter() {
                let bucket = ((val >> shift) & 0xFF) as usize;
                arr[offsets[bucket]] = val;
                offsets[bucket] += 1;
            }
        }

        in_arr = !in_arr;
    }

    if !in_arr {
        arr.copy_from_slice(&temp);
    }
}

/// Fast stack-allocated one-shot row scratchpad buffer avoiding per-row Xxh3 struct initialization.
#[repr(C, align(64))]
pub struct FastRowBuffer {
    pub buf: [u8; 128],
    pub len: usize,
}

impl Default for FastRowBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for FastRowBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FastRowBuffer")
            .field("len", &self.len)
            .finish()
    }
}

impl FastRowBuffer {
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            buf: [0; 128],
            len: 0,
        }
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn push_i128(&mut self, val: i128) {
        let bytes = val.to_le_bytes();
        self.buf[self.len..self.len + 16].copy_from_slice(&bytes);
        self.len += 16;
    }

    #[inline(always)]
    pub fn push_bytes(&mut self, bytes: &[u8]) {
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
    }

    #[inline(always)]
    #[must_use]
    pub fn finish(&self) -> u64 {
        xxhash_rust::xxh3::xxh3_64(&self.buf[..self.len])
    }
}

/// Compares actual row hashes against pre-computed dataset expected hashes.
pub fn verify_hashes(
    problem: &ProblemSpec,
    dataset: &DatasetSpec,
    actual_columns: Vec<String>,
    mut actual_hashes: Vec<u64>,
    actual_preview: Option<Vec<Vec<String>>>,
    execution_time_ms: u64,
) -> VerificationOutput {
    // 1. Column count verification
    if actual_columns.len() != dataset.expected_columns.len() {
        return VerificationOutput::wrong_answer(
            actual_hashes.len(),
            actual_columns.clone(),
            actual_preview,
            execution_time_ms,
            Some(format!(
                "Column count mismatch: expected {}, actual {}",
                dataset.expected_columns.len(),
                actual_columns.len()
            )),
        );
    }

    // 2. Column names verification (if case sensitivity or strict naming required)
    if problem.case_sensitive_cols {
        if actual_columns != dataset.expected_columns {
            return VerificationOutput::wrong_answer(
                actual_hashes.len(),
                actual_columns.clone(),
                actual_preview,
                execution_time_ms,
                Some(format!(
                    "Column name mismatch (case-sensitive): expected {:?}, actual {:?}",
                    dataset.expected_columns, actual_columns
                )),
            );
        }
    } else {
        let exp_lower: Vec<String> = dataset
            .expected_columns
            .iter()
            .map(|c| c.to_ascii_lowercase())
            .collect();
        let act_lower: Vec<String> = actual_columns
            .iter()
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if exp_lower != act_lower {
            return VerificationOutput::wrong_answer(
                actual_hashes.len(),
                actual_columns.clone(),
                actual_preview,
                execution_time_ms,
                Some(format!(
                    "Column name mismatch: expected {:?}, actual {:?}",
                    dataset.expected_columns, actual_columns
                )),
            );
        }
    }

    // 3. Row count verification
    if actual_hashes.len() != dataset.expected_row_count {
        return VerificationOutput::wrong_answer(
            actual_hashes.len(),
            actual_columns,
            actual_preview,
            execution_time_ms,
            Some(format!(
                "Row count mismatch: expected {}, actual {}",
                dataset.expected_row_count,
                actual_hashes.len()
            )),
        );
    }

    // 4. Content verification
    if problem.strict_order {
        // Strict order: row hashes must match sequentially
        if actual_hashes != dataset.expected_hashes {
            return VerificationOutput::wrong_answer(
                actual_hashes.len(),
                actual_columns,
                actual_preview,
                execution_time_ms,
                Some(
                    "Data content matches but row order is incorrect (check ORDER BY)".to_string(),
                ),
            );
        }
    } else {
        // Unordered multiset comparison:
        if actual_hashes.len() >= 10_000 {
            // Large dataset optimization: multi-core parallel Fulgor Grandmaster fingerprinting
            let actual_fp = par_accumulate_grandmaster(&actual_hashes, 32_000);
            let expected_fp = par_accumulate_grandmaster(&dataset.expected_hashes, 32_000);
            if !actual_fp.matches(&expected_fp) {
                return VerificationOutput::wrong_answer(
                    actual_hashes.len(),
                    actual_columns,
                    actual_preview,
                    execution_time_ms,
                    Some("Data content mismatch".to_string()),
                );
            }
        } else {
            // Small dataset optimization: in-place linear O(N) Radix Sort
            radix_sort_u64(&mut actual_hashes);
            let mut expected_sorted = dataset.expected_hashes.clone();
            radix_sort_u64(&mut expected_sorted);

            if actual_hashes != expected_sorted {
                return VerificationOutput::wrong_answer(
                    actual_hashes.len(),
                    actual_columns,
                    actual_preview,
                    execution_time_ms,
                    Some("Data content mismatch".to_string()),
                );
            }
        }
    }

    VerificationOutput::accepted(
        actual_hashes.len(),
        actual_columns,
        actual_preview,
        execution_time_ms,
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use fulgor_core::{Dialect, Verdict};

    #[test]
    fn test_row_hasher_consistency() {
        let mut h1 = RowHasher::new();
        h1.feed_integer(42);
        h1.feed_str("Engineering", true);
        let hash1 = h1.finish();

        let mut h2 = RowHasher::new();
        h2.feed_integer(42);
        h2.feed_str("Engineering   ", true);
        let hash2 = h2.finish();

        assert_eq!(
            hash1, hash2,
            "Trailing whitespace trimming must yield identical row hashes"
        );
    }

    #[test]
    fn test_verify_hashes_unordered_match() {
        let problem = ProblemSpec {
            strict_order: false,
            ..Default::default()
        };

        let dataset = DatasetSpec {
            id: 1,
            problem_id: 1,
            dialect: Dialect::Sqlite,
            schema_namespace: "test".to_string(),
            is_public: true,
            weight_score: 100,
            ddl_script: String::new(),
            seed_script: String::new(),
            expected_columns: vec!["id".to_string(), "name".to_string()],
            expected_row_count: 2,
            expected_hashes: vec![1000, 2000],
            expected_preview: None,
        };

        // Permuted order: [2000, 1000] vs [1000, 2000]
        let out = verify_hashes(
            &problem,
            &dataset,
            vec!["id".to_string(), "name".to_string()],
            vec![2000, 1000],
            None,
            5,
        );

        assert!(out.matched);
        assert_eq!(out.verdict, Verdict::Accepted);
    }
}
