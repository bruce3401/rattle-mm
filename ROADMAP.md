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

## 3. Quote guard — snapshot checks

- [x] Reject invalid pairs, round outward and reject orders that would trade
  against the opposite best price in the supplied snapshot.
- [x] Cap new lots independently using filled inventory, working orders and
  pending cancels. [Document the caller's obligations](README.md#guard-new-orders).
- [x] Prove the integer grid, partial-fill and arithmetic bounds in AnTT and
  independently test the Rust guard. Benchmark the combined pricing and guard path.
- [ ] Model asynchronous order acknowledgements and reconcile fills across cancel
  and replace events. The current guard is deliberately stateless.

## 4. Adverse selection

- [x] Replay a spot market on the receipt clock with pre-print features and
  gap-aware maker-side markouts at 10 ms, 100 ms and 1 s. Publish [measurement
  rules and an initial BTC/USDT comparison](research/markouts.md), not raw data.
- [x] [Test five separate dates](research/toxicity.md) with chronological splits,
  three information lags and same-aggressor burst grouping. Compare side-specific
  logistic scores with constant and imbalance-only baselines.
- [ ] Estimate expected adverse cost, not only its probability. Validate on new
  days and trading hours before using scores to change any quote.
- [ ] Compare fixed spread, GLFT and GLFT with order flow under a common fill
  model. Report fees, latency, queue assumptions, fill rate and inventory
  exposure. Public prints do not establish that our own quotes would fill.

## Release policy

The [Apache-2.0](LICENSE) research preview is distributed as source only. Keep
examples reproducible with synthetic inputs and check redistribution rights
before adding any market data. Treat measured speed, checked mathematics and
trading outcomes as three independent claims.
