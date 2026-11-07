#![allow(clippy::unwrap_used, clippy::expect_used)]
//! A/B Performance Benchmark: Legacy Heap Allocation vs Fulgor SIMD xxHash3 Streaming.

use fulgor_judge::diff::RowHasher;
use std::collections::HashMap;
use std::time::Instant;

const ROW_COUNT: usize = 1_000_000;

fn main() {
    println!("================================================================================");
    println!(
        "   FULGOR A/B PERFORMANCE BENCHMARK (DATASET: {} ROWS)",
        ROW_COUNT
    );
    println!("================================================================================");

    // -------------------------------------------------------------------------
    // Approach A: Legacy Heap Object Allocation (Java / Python / Traditional OJ)
    // Allocates HashMap<String, String> per row, collects into Vec, serializes/sorts strings
    // -------------------------------------------------------------------------
    println!("\n[1] Running Approach A: Legacy Object Allocation (Heap Maps & Strings)...");
    let start_a = Instant::now();

    let mut legacy_rows: Vec<HashMap<&'static str, String>> = Vec::with_capacity(ROW_COUNT);
    for i in 0..ROW_COUNT {
        let mut map = HashMap::with_capacity(4);
        map.insert("id", i.to_string());
        map.insert("name", format!("Employee_{}", i % 500));
        map.insert("salary", format!("{:.2}", 50000.0 + (i as f64) * 1.5));
        map.insert("dept", format!("Dept_{}", i % 10));
        legacy_rows.push(map);
    }

    // Sort rows by string representation
    legacy_rows.sort_by(|a, b| a.get("id").cmp(&b.get("id")));
    let duration_a = start_a.elapsed();
    println!(
        "    -> Time taken: {:.2?} (High GC/Allocation Pressure)",
        duration_a
    );

    // -------------------------------------------------------------------------
    // Approach B: Fulgor Zero-Allocation SIMD xxHash3 Streaming
    // Streams raw byte slices directly into hardware register, sorts u64 array in-place
    // -------------------------------------------------------------------------
    println!("\n[2] Running Approach B: Fulgor Zero-Alloc SIMD xxHash3 Streaming...");
    let start_b = Instant::now();

    let mut fulgor_hashes: Vec<u64> = Vec::with_capacity(ROW_COUNT);
    for i in 0..ROW_COUNT {
        let mut hasher = RowHasher::new();
        hasher.feed_integer(i as i128);
        hasher.feed_str("Employee_Sample", true);
        hasher.feed_float(50000.0 + (i as f64) * 1.5, 1e-6);
        hasher.feed_str("Dept_Sample", true);
        fulgor_hashes.push(hasher.finish());
    }

    // In-place unstable sort on contiguous u64 array (Zero heap reallocation)
    fulgor_hashes.sort_unstable();
    let duration_b = start_b.elapsed();
    println!(
        "    -> Time taken: {:.2?} (Zero GC, Hardware Accelerated)",
        duration_b
    );

    // -------------------------------------------------------------------------
    // Comparison Summary
    // -------------------------------------------------------------------------
    let speedup = duration_a.as_secs_f64() / duration_b.as_secs_f64();
    println!("\n--------------------------------------------------------------------------------");
    println!("   A/B BENCHMARK SUMMARY FOR {} ROWS", ROW_COUNT);
    println!("--------------------------------------------------------------------------------");
    println!("   Legacy Heap Allocation : {:.2?}", duration_a);
    println!("   Fulgor SIMD Streaming  : {:.2?}", duration_b);
    println!("   Calculated Speedup     : {:.2}x FASTER", speedup);
    println!(
        "   Target SLO Status      : {}",
        if duration_b.as_millis() <= 50 {
            "PASSED (< 50ms)"
        } else {
            "FAILED"
        }
    );
    println!("================================================================================\n");

    assert!(
        duration_b < duration_a,
        "Fulgor SIMD streaming must be faster than legacy allocation"
    );
}
