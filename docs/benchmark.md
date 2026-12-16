# Result comparison benchmark

This micro-benchmark measures how fast the judge can fingerprint and compare a result set of 1,000,000 synthetic rows in memory. It does not run any SQL, so the numbers say nothing about query time or end-to-end judging time, which are dominated by the database.

## Run it

```bash
cargo bench -p fulgor-judge --bench diff_bench
```

Source: [diff_bench.rs](../crates/fulgor-judge/benches/diff_bench.rs)

## Results

One recorded run. The machine was not recorded, so compare the approaches with each other rather than with other systems.

| Approach | What is timed | Time |
| --- | --- | --- |
| A. Heap objects | Build one hash map of strings per row, then sort the rows | 526.28 ms |
| B. Streaming row hash | Hash each row, then sort the hashes | 45.55 ms |
| C. One-shot row hash | Hash each row from a reused buffer, then radix sort the hashes | 30.12 ms |
| D. Order-independent fingerprint | Hash each row and fold it into a fixed-size fingerprint, without sorting | 18.53 ms |
| E. Parallel fingerprint | Fold hashes that are **already computed** into a fingerprint on several cores | 997.80 µs |

## How to read this

- D against A is the useful comparison: about 28 times faster, with constant memory for the fingerprint. The inputs are not identical, because A also formats a different string for each row.
- E is not comparable with A to D. It skips the row hashing step and only times the final accumulation.
