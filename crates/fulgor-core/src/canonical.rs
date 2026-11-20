//! Bit-level canonicalization and unified hashing primitives for zero-allocation diffing.

/// Canonicalizes an integer value into a 16-byte Little-Endian slice.
#[inline(always)]
#[must_use]
pub const fn canonicalize_i128(val: i128) -> [u8; 16] {
    val.to_le_bytes()
}

/// Canonicalizes a floating-point number into an 8-byte Little-Endian slice.
/// If the number has no fractional component within `epsilon`, it is normalized
/// into the identical integer representation to ensure cross-engine parity
/// between SQLite integers (e.g. 100) and MSSQL/Postgres floats (e.g. 100.00).
#[inline(always)]
#[must_use]
pub fn canonicalize_f64(val: f64, epsilon: f64) -> [u8; 16] {
    let val = if val == 0.0 || val.abs() <= epsilon {
        0.0
    } else {
        val
    };
    let rounded = val.round();
    if (val - rounded).abs() <= epsilon
        && rounded >= (i128::MIN as f64)
        && rounded <= (i128::MAX as f64)
    {
        // Integer-equivalent: match canonicalize_i128
        canonicalize_i128(rounded as i128)
    } else {
        let scale = if (epsilon - 1e-6).abs() < 1e-9 {
            1_000_000.0
        } else {
            (1.0 / epsilon).round()
        };
        let quantized = (val * scale).round() as i128;
        quantized.to_le_bytes()
    }
}

/// Canonicalizes string data by optionally trimming trailing spaces.
/// This eliminates discrepancies between fixed-width CHAR(n) (MSSQL padding)
/// and dynamic VARCHAR text types.
#[inline(always)]
#[must_use]
pub fn canonicalize_str(s: &str, trim_trailing: bool) -> &[u8] {
    if trim_trailing {
        s.trim_end().as_bytes()
    } else {
        s.as_bytes()
    }
}

/// Normalizes dates and timestamps to uniform ASCII ISO-8601 strings.
#[inline(always)]
#[must_use]
pub fn normalize_iso_date(s: &str) -> &[u8] {
    s.trim().as_bytes()
}

/// Formats calendar date components into canonical `YYYY-MM-DD` form.
#[must_use]
pub fn format_canonical_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Formats timestamp components into canonical `YYYY-MM-DD HH:MM:SS` form.
/// When the time component is midnight (`00:00:00`), formats as `YYYY-MM-DD HH:MM:SS`
/// consistently across MSSQL `smalldatetime`/`datetime`/`datetime2`, PostgreSQL `timestamp`,
/// and MySQL `datetime`.
#[must_use]
pub fn format_canonical_datetime(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> String {
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// Formats time components into canonical `HH:MM:SS` form.
#[must_use]
pub fn format_canonical_time(hour: u32, minute: u32, second: u32) -> String {
    format!("{hour:02}:{minute:02}:{second:02}")
}

use crate::error::FulgorError;

/// Canonicalizes a floating-point number to an exact scaled integer representation.
/// Validates that `epsilon` is strictly within `(0.0, 1.0]`.
/// Uses `SCALE = round(1 / epsilon)` to scale the value, preventing collisions between
/// fractional values and integers.
///
/// # Errors
/// Returns `FulgorError::ConfigurationError` if `epsilon <= 0.0 || epsilon > 1.0 || epsilon.is_nan()`.
/// Returns `FulgorError::RuntimeError` if multiplying by scale overflows `i128`.
pub fn canonical_numeric(val: f64, epsilon: f64) -> Result<i128, FulgorError> {
    if epsilon <= 0.0 || epsilon > 1.0 || epsilon.is_nan() {
        return Err(FulgorError::ConfigurationError(
            "float_epsilon must be in (0, 1]".to_string(),
        ));
    }
    let scale = (1.0 / epsilon).round();
    let scaled = (val * scale).round();
    if scaled < i128::MIN as f64 || scaled > i128::MAX as f64 || scaled.is_nan() {
        return Err(FulgorError::RuntimeError(
            "numeric overflow in scale conversion".to_string(),
        ));
    }
    Ok(scaled as i128)
}

/// Canonicalizes an exact `i128` integer by the same scale factor as `canonical_numeric`.
///
/// # Errors
/// Returns `FulgorError::ConfigurationError` if `epsilon <= 0.0 || epsilon > 1.0 || epsilon.is_nan()`.
/// Returns `FulgorError::RuntimeError` if multiplying by scale overflows `i128`.
pub fn canonical_numeric_i128(val: i128, epsilon: f64) -> Result<i128, FulgorError> {
    if epsilon <= 0.0 || epsilon > 1.0 || epsilon.is_nan() {
        return Err(FulgorError::ConfigurationError(
            "float_epsilon must be in (0, 1]".to_string(),
        ));
    }
    let scale = (1.0 / epsilon).round() as i128;
    val.checked_mul(scale).ok_or_else(|| {
        FulgorError::RuntimeError("integer overflow in canonical numeric scale".to_string())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_unified_numeric_canonicalization() {
        let int_bytes = canonicalize_i128(100);
        let float_bytes = canonicalize_f64(100.0, 1e-6);
        let float_precise = canonicalize_f64(100.0000001, 1e-6);

        assert_eq!(
            int_bytes, float_bytes,
            "100 and 100.0 must hash to identical byte slices"
        );
        assert_eq!(
            int_bytes, float_precise,
            "100.0000001 within epsilon must match 100"
        );
    }

    #[test]
    fn test_trailing_space_trimming() {
        let fixed_char = "Engineering   ";
        let varchar = "Engineering";

        assert_eq!(
            canonicalize_str(fixed_char, true),
            canonicalize_str(varchar, true),
            "Trailing whitespace should be trimmed for fixed-length strings"
        );
    }

    #[test]
    fn test_canonical_numeric_scale_and_half() {
        let half = canonical_numeric(0.5, 1e-6).expect("valid");
        let zero = canonical_numeric_i128(0, 1e-6).expect("valid");
        let one = canonical_numeric_i128(1, 1e-6).expect("valid");

        assert_eq!(half, 500_000);
        assert_eq!(zero, 0);
        assert_eq!(one, 1_000_000);
        assert_ne!(half, zero);
        assert_ne!(half, one);

        let int_100 = canonical_numeric_i128(100, 1e-6).expect("valid");
        let float_100 = canonical_numeric(100.0, 1e-6).expect("valid");
        assert_eq!(int_100, float_100);

        // Invalid epsilon checks
        assert!(canonical_numeric(1.0, 0.0).is_err());
        assert!(canonical_numeric(1.0, -1.0).is_err());
        assert!(canonical_numeric(1.0, 1.5).is_err());
    }

    #[test]
    fn test_format_canonical_time() {
        assert_eq!(format_canonical_time(9, 5, 2), "09:05:02");
        assert_eq!(format_canonical_time(23, 59, 59), "23:59:59");
    }
}
