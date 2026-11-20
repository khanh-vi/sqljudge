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
pub const TAG_NULL: u8 = 0x00;
pub const TAG_NUM: u8 = 0x01;
pub const TAG_TEXT: u8 = 0x02;

/// Fast stack-allocated one-shot row scratchpad buffer avoiding per-row Xxh3 struct initialization.
/// Expands from a 512-byte aligned stack buffer into streaming xxHash3 whenever a wide row exceeds 512 bytes.
#[repr(C, align(64))]
pub struct FastRowBuffer {
    buf: [u8; 512],
    len: usize,
    spill: Option<Xxh3>,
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
            .field("spilled", &self.spill.is_some())
            .finish()
    }
}

impl FastRowBuffer {
    #[inline(always)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            buf: [0; 512],
            len: 0,
            spill: None,
        }
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
        self.spill = None;
    }

    #[inline(always)]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline(always)]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    pub fn push_bytes(&mut self, bytes: &[u8]) {
        if let Some(ref mut spill) = self.spill {
            spill.update(bytes);
            self.len = self.len.saturating_add(bytes.len());
            return;
        }

        if self.len + bytes.len() <= self.buf.len() {
            self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
            self.len += bytes.len();
        } else {
            let mut hasher = Xxh3::new();
            hasher.update(&self.buf[..self.len]);
            hasher.update(bytes);
            self.spill = Some(hasher);
            self.len = self.len.saturating_add(bytes.len());
        }
    }

    /// Pushes a NULL cell indicator (TAG_NULL = 0x00).
    #[inline(always)]
    pub fn push_null(&mut self) {
        self.push_bytes(&[TAG_NULL]);
    }

    /// Pushes a tagged scaled integer or numeric cell (TAG_NUM = 0x01 + 16 bytes LE).
    #[inline(always)]
    pub fn push_num(&mut self, val: i128) {
        let mut num_buf = [0u8; 17];
        num_buf[0] = TAG_NUM;
        num_buf[1..17].copy_from_slice(&val.to_le_bytes());
        self.push_bytes(&num_buf);
    }

    /// Pushes a tagged text cell (TAG_TEXT = 0x02 + 4 bytes LE length + UTF-8 bytes).
    ///
    /// # Errors
    /// Returns `FulgorError::OutputLimitExceeded` if cell text exceeds 10 MB.
    #[inline(always)]
    pub fn push_text(&mut self, text: &str) -> Result<(), fulgor_core::FulgorError> {
        const MAX_CELL_BYTES: usize = 10_000_000;
        if text.len() > MAX_CELL_BYTES {
            return Err(fulgor_core::FulgorError::OutputLimitExceeded(format!(
                "Cell text length {} exceeds max allowed {} bytes",
                text.len(),
                MAX_CELL_BYTES
            )));
        }
        let len_bytes = (text.len() as u32).to_le_bytes();
        let mut header = [0u8; 5];
        header[0] = TAG_TEXT;
        header[1..5].copy_from_slice(&len_bytes);
        self.push_bytes(&header);
        self.push_bytes(text.as_bytes());
        Ok(())
    }

    /// Backwards-compatible integer push.
    #[inline(always)]
    pub fn push_i128(&mut self, val: i128) {
        self.push_num(val);
    }

    /// Finalizes and returns the 64-bit row hash.
    #[inline(always)]
    #[must_use]
    pub fn finish(&self) -> u64 {
        if let Some(ref spill) = self.spill {
            spill.digest()
        } else {
            xxhash_rust::xxh3::xxh3_64(&self.buf[..self.len])
        }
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

    // 2. Column names verification
    match problem.effective_column_name_mode() {
        fulgor_core::ColumnNameMode::Ignore => {
            // Position-based matching: do not compare column names, only column count checked in step 1.
        }
        fulgor_core::ColumnNameMode::CaseSensitive => {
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
        }
        fulgor_core::ColumnNameMode::Match => {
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
            let mut actual_sorted = actual_hashes.clone();
            radix_sort_u64(&mut actual_sorted);
            let mut expected_sorted = dataset.expected_hashes.clone();
            radix_sort_u64(&mut expected_sorted);

            let hint = if actual_sorted == expected_sorted {
                "Data content matches but row order is incorrect (check ORDER BY)".to_string()
            } else {
                "Data content mismatch".to_string()
            };

            return VerificationOutput::wrong_answer(
                actual_hashes.len(),
                actual_columns,
                actual_preview,
                execution_time_ms,
                Some(hint),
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

    #[test]
    fn spill_equals_oneshot() {
        // Create 700 bytes of deterministic test data
        let mut data = Vec::with_capacity(700);
        for i in 0..700 {
            data.push(((i * 37 + 13) % 256) as u8);
        }

        let mut buf = FastRowBuffer::new();
        // Push in two chunks to trigger buffer spill (chunk 1: 300 bytes, chunk 2: 400 bytes)
        buf.push_bytes(&data[..300]);
        buf.push_bytes(&data[300..]);
        let spilled_hash = buf.finish();

        let oneshot_hash = xxhash_rust::xxh3::xxh3_64(&data);
        assert_eq!(
            spilled_hash, oneshot_hash,
            "Streaming spill hasher must equal one-shot xxh3_64 over identical bytes"
        );
    }

    #[test]
    fn cell_framing_prevents_concat_collision() {
        let mut b1 = FastRowBuffer::new();
        b1.push_text("foo").expect("valid text");
        b1.push_text("bar").expect("valid text");
        let h1 = b1.finish();

        let mut b2 = FastRowBuffer::new();
        b2.push_text("foobar").expect("valid text");
        b2.push_text("").expect("valid text");
        let h2 = b2.finish();

        assert_ne!(
            h1, h2,
            "Tagged cell framing must prevent cross-column concatenation collision"
        );
    }

    #[test]
    fn half_does_not_collide_with_int() {
        use fulgor_core::{canonical_numeric, canonical_numeric_i128};

        let epsilon = 1e-6;
        let mut b_half = FastRowBuffer::new();
        let half_num = canonical_numeric(0.5, epsilon).expect("valid");
        b_half.push_num(half_num);
        let h_half = b_half.finish();

        let mut b_zero = FastRowBuffer::new();
        let zero_num = canonical_numeric_i128(0, epsilon).expect("valid");
        b_zero.push_num(zero_num);
        let h_zero = b_zero.finish();

        let mut b_one = FastRowBuffer::new();
        let one_num = canonical_numeric_i128(1, epsilon).expect("valid");
        b_one.push_num(one_num);
        let h_one = b_one.finish();

        assert_ne!(h_half, h_zero);
        assert_ne!(h_half, h_one);
    }

    #[test]
    fn ignore_mode_accepts_count_star_and_aliases() {
        use fulgor_core::{ColumnNameMode, Verdict};

        let problem = ProblemSpec {
            column_name_mode: ColumnNameMode::Ignore,
            ..Default::default()
        };

        let dataset = DatasetSpec {
            id: 1,
            problem_id: 1,
            dialect: fulgor_core::Dialect::Sqlite,
            schema_namespace: "sj_test".into(),
            is_public: true,
            weight_score: 100,
            ddl_script: "".into(),
            seed_script: "".into(),
            expected_columns: vec!["total_count".into()],
            expected_row_count: 1,
            expected_hashes: vec![12345],
            expected_preview: None,
        };

        // Student returns "COUNT(*)" or alias "cnt" instead of "total_count"
        let output = verify_hashes(
            &problem,
            &dataset,
            vec!["COUNT(*)".into()],
            vec![12345],
            None,
            10,
        );
        assert_eq!(output.verdict, Verdict::Accepted);
    }

    #[test]
    fn match_mode_rejects_renamed_column() {
        use fulgor_core::{ColumnNameMode, Verdict};

        let problem = ProblemSpec {
            column_name_mode: ColumnNameMode::Match,
            ..Default::default()
        };

        let dataset = DatasetSpec {
            id: 1,
            problem_id: 1,
            dialect: fulgor_core::Dialect::Sqlite,
            schema_namespace: "sj_test".into(),
            is_public: true,
            weight_score: 100,
            ddl_script: "".into(),
            seed_script: "".into(),
            expected_columns: vec!["total_count".into()],
            expected_row_count: 1,
            expected_hashes: vec![12345],
            expected_preview: None,
        };

        let output = verify_hashes(
            &problem,
            &dataset,
            vec!["wrong_name".into()],
            vec![12345],
            None,
            10,
        );
        assert_eq!(output.verdict, Verdict::WrongAnswer);

        // Case-insensitive match succeeds under Match
        let output_case = verify_hashes(
            &problem,
            &dataset,
            vec!["TOTAL_COUNT".into()],
            vec![12345],
            None,
            10,
        );
        assert_eq!(output_case.verdict, Verdict::Accepted);
    }

    #[test]
    fn test_strict_order_content_mismatch_vs_order_mismatch() {
        use fulgor_core::Verdict;

        let problem = ProblemSpec {
            strict_order: true,
            ..Default::default()
        };

        let dataset = DatasetSpec {
            id: 1,
            problem_id: 1,
            dialect: fulgor_core::Dialect::Sqlite,
            schema_namespace: "test".into(),
            is_public: true,
            weight_score: 100,
            ddl_script: "".into(),
            seed_script: "".into(),
            expected_columns: vec!["val".into()],
            expected_row_count: 2,
            expected_hashes: vec![100, 200],
            expected_preview: None,
        };

        // Permuted values -> True order mismatch
        let out_order = verify_hashes(
            &problem,
            &dataset,
            vec!["val".into()],
            vec![200, 100],
            None,
            5,
        );
        assert_eq!(out_order.verdict, Verdict::WrongAnswer);
        assert_eq!(
            out_order.message.as_deref(),
            Some("Data content matches but row order is incorrect (check ORDER BY)")
        );

        // Different values -> Content mismatch
        let out_content = verify_hashes(
            &problem,
            &dataset,
            vec!["val".into()],
            vec![300, 400],
            None,
            5,
        );
        assert_eq!(out_content.verdict, Verdict::WrongAnswer);
        assert_eq!(
            out_content.message.as_deref(),
            Some("Data content mismatch")
        );
    }
}
