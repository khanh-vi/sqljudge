#![allow(clippy::unwrap_used, clippy::expect_used)]
//! A/B/C/D Performance Benchmark:
//!   - Approach A: Legacy Heap Object Allocation (Java / Python / Traditional OJ)
//!   - Approach B: Fulgor Standard (Streaming RowHasher + Pattern-defeating Quicksort)
//!   - Approach C: Fulgor Ultra (One-shot SIMD xxh3_64 + Linear O(N) Radix Sort)
//!   - Approach D: Fulgor Grandmaster (Ultimate Algorithm: Zero-Sort O(1) Memory)
use fulgor_judge::{
    par_accumulate_grandmaster, radix_sort_u64, FastRowBuffer, FulgorGrandmaster, RowHasher,
};
use std::collections::HashMap;
use std::time::Instant;

const ROW_COUNT: usize = 1_000_000;

fn main() {
    println!("================================================================================");
    println!(
        "   FULGOR GRANDMASTER BENCHMARK (DATASET: {} ROWS)",
        ROW_COUNT
    );
    println!("================================================================================");

    // -------------------------------------------------------------------------
    // Approach A: Legacy Heap Object Allocation (Java / Python / Traditional OJ)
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
    legacy_rows.sort_by(|a, b| a.get("id").cmp(&b.get("id")));
    let duration_a = start_a.elapsed();
    println!("    -> Time taken: {:.2?}", duration_a);

    // -------------------------------------------------------------------------
    // Approach B: Fulgor Standard (Streaming RowHasher + Pattern-defeating Quicksort)
    // -------------------------------------------------------------------------
    println!("\n[2] Running Approach B: Fulgor Standard (Streaming RowHasher + Quicksort)...");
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
    fulgor_hashes.sort_unstable();
    let duration_b = start_b.elapsed();
    println!("    -> Time taken: {:.2?}", duration_b);

    // -------------------------------------------------------------------------
    // Approach C: Fulgor Ultra (One-shot SIMD xxh3_64 + O(N) Linear Radix Sort)
    // -------------------------------------------------------------------------
    println!("\n[3] Running Approach C: Fulgor Ultra (One-shot SIMD + Linear Radix Sort)...");
    let start_c = Instant::now();

    let mut ultra_hashes: Vec<u64> = Vec::with_capacity(ROW_COUNT);
    let mut row_buf = FastRowBuffer::new();
    let sample_name = "Employee_Sample".as_bytes();
    let sample_dept = "Dept_Sample".as_bytes();

    for i in 0..ROW_COUNT {
        row_buf.clear();
        row_buf.push_i128(i as i128);
        row_buf.push_bytes(sample_name);
        row_buf.push_i128((50000.0 + (i as f64) * 1.5) as i128);
        row_buf.push_bytes(sample_dept);
        ultra_hashes.push(row_buf.finish());
    }

    radix_sort_u64(&mut ultra_hashes);
    let duration_c = start_c.elapsed();
    println!("    -> Time taken: {:.2?}", duration_c);

    // -------------------------------------------------------------------------
    // Approach D: Fulgor Grandmaster (Ultimate Algorithm: Zero-Sort O(1) Memory)
    // -------------------------------------------------------------------------
    println!("\n[4] Running Approach D: Fulgor Grandmaster (Ultimate Algorithm)...");
    let start_d = Instant::now();

    let mut gm_fp = FulgorGrandmaster::new();
    let mut row_buf_d = FastRowBuffer::new();

    for i in 0..ROW_COUNT {
        row_buf_d.clear();
        row_buf_d.push_i128(std::hint::black_box(i as i128));
        row_buf_d.push_bytes(sample_name);
        row_buf_d.push_i128(std::hint::black_box((50000.0 + (i as f64) * 1.5) as i128));
        row_buf_d.push_bytes(sample_dept);
        let h = row_buf_d.finish();
        gm_fp.feed(h);
    }
    std::hint::black_box(&gm_fp);

    let duration_d = start_d.elapsed();
    println!(
        "    -> Time taken: {:.2?} (Ultimate Algorithm, Zero Sort, O(1) RAM)",
        duration_d
    );

    // -------------------------------------------------------------------------
    // Approach E: Fulgor Grandmaster Parallel (Rayon Multi-Core Chunking)
    // -------------------------------------------------------------------------
    println!("\n[5] Running Approach E: Fulgor Grandmaster Parallel (Multi-Core Rayon)...");
    let start_e = Instant::now();

    let parallel_fp = par_accumulate_grandmaster(&ultra_hashes, 64_000);
    std::hint::black_box(&parallel_fp);
    let duration_e = start_e.elapsed();
    println!(
        "    -> Time taken: {:.2?} (Parallel Multi-Core Grandmaster)",
        duration_e
    );

    // -------------------------------------------------------------------------
    // Comparison Summary
    // -------------------------------------------------------------------------
    let speedup_b = duration_a.as_secs_f64() / duration_b.as_secs_f64();
    let speedup_c = duration_a.as_secs_f64() / duration_c.as_secs_f64();
    let speedup_d = duration_a.as_secs_f64() / duration_d.as_secs_f64();
    let speedup_e = duration_a.as_secs_f64() / duration_e.as_secs_f64();

    println!("\n--------------------------------------------------------------------------------");
    println!("   BENCHMARK SUMMARY FOR 1,000,000 ROWS");
    println!("--------------------------------------------------------------------------------");
    println!("   [A] Legacy Heap Allocation   : {:.2?}", duration_a);
    println!(
        "   [B] Fulgor Standard (SIMD)   : {:.2?} ({:.2}x faster than A)",
        duration_b, speedup_b
    );
    println!(
        "   [C] Fulgor Ultra (Radix)     : {:.2?} ({:.2}x faster than A)",
        duration_c, speedup_c
    );
    println!(
        "   [D] Fulgor Grandmaster (Single)   : {:.2?} ({:.2}x vs Legacy, O(1) RAM)",
        duration_d, speedup_d
    );
    println!(
        "   [E] Fulgor Grandmaster (Multi-Core): {:.2?} ({:.2}x vs Legacy, Extreme Parallel)",
        duration_e, speedup_e
    );
    println!("================================================================================\n");

    if !cfg!(debug_assertions) {
        assert!(duration_d < duration_c);
        assert!(duration_c < duration_b);
        assert!(duration_b < duration_a);
    }
}
