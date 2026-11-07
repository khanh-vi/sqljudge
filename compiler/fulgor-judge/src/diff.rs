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
        // Unordered multiset comparison: sort hashes in-place and compare slices
        actual_hashes.sort_unstable();
        let mut expected_sorted = dataset.expected_hashes.clone();
        expected_sorted.sort_unstable();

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
