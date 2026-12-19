# Roadmap

Keep the reference usable without a compiler checkout. Port one operation at a
time and compare identical inputs, output precision and validation rules.

## 1. Best-level features — working baseline

- [x] Integer midpoint, spread, OBI, weighted mid and event OFI; replay from stdin.
- [x] Cross-check against direct wide arithmetic, including extreme inputs.
- [x] Check the mathematical price bounds in AnTT and compile one native Rattle fixture.
- [x] Measure warm-buffer throughput separately for exact and decoded outputs.
- [x] Check the ARM64 sibling's callable spread against Rust, including one-tick
  and maximum spreads. This optional check needs a leaf-capable compiler.
- [ ] Pin a publicly available revision with `--leaf` once published.
- [ ] Port the weighted offset and depth next. Require agreement with the Rust
  integers before measuring the new backend. Keep a fixture-only result explicitly
  distinct from an arbitrary-input function or a verified executable.

## 2. Inventory-aware quotes

- [x] Fixed-spread control and the one-lot, zero-drift [GLFT approximation](https://arxiv.org/html/1105.3115v5#S4).
- [x] Separate parameter preparation from per-event repricing. Test symmetry,
  inventory adjustment and agreement with the direct formula.
- [x] Benchmark prepared quotes and full coefficient recomputation separately.
- [ ] Fit arrival and volatility parameters on training windows only, then
  measure on subsequent data. The examples use supplied parameters.

## 3. Quote guard

Round outward to ticks, reject crossed or invalid output, and cap each side using
filled inventory plus open orders and pending cancels. State the fill and cancel
assumptions before proving any inventory bound. Keep the guard independent of GLFT.

## 4. Adverse selection

Use chronological, gap-aware data from one spot market. Compare fixed spread,
GLFT, then GLFT with order flow. Evaluate buy and sell markouts separately at
10 ms, 100 ms and 1 s using only features available at decision time. Report
fees, latency, queue assumptions, fill rate and inventory exposure alongside
markouts. L1 snapshots alone cannot establish that a passive order filled.

## Release policy

The [Apache-2.0](LICENSE) research preview is distributed as source only. Keep
examples reproducible with synthetic inputs and check redistribution rights
before adding any market data. Treat measured speed, checked mathematics and
trading outcomes as three independent claims.
