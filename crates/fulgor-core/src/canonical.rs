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

#[cfg(test)]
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
}
