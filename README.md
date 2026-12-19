# rattle-mm

[![Rust CI](https://github.com/bruce3401/rattle-mm/actions/workflows/ci.yml/badge.svg)](https://github.com/bruce3401/rattle-mm/actions/workflows/ci.yml)
[Apache-2.0](LICENSE) · [Roadmap](ROADMAP.md)

**Research preview · 0.1.0-dev.** Compute exact top-of-book features, then turn a reference
price and inventory into a pair of theoretical quotes. Compare a fixed spread
with the one-lot GLFT approximation, [guard new orders](#guard-new-orders) and
[measure adverse selection](#measure-adverse-selection) without placing orders.

The working library is dependency-free Rust. [Rattle on ARM64](#optional-rattle-and-antt-checks)
is an optional experiment. The [AnTT proofs](proofs/src/Lib.antt) cover specific
integer identities and bounds, **not** GLFT, the compiler or a trading strategy.

## Compare inventory-aware quotes

With stable Rust and Cargo, run the example from source. No Rattle compiler,
exchange account or market data download is needed.

```sh
git clone https://github.com/bruce3401/rattle-mm.git
cd rattle-mm
cargo run --offline --example quotes
```

```text
inventory  fixed bid/ask      GLFT bid/ask (raw ticks)
       -2   99.00 / 101.00    102.3069 / 105.6931
        0   99.00 / 101.00     98.3069 / 101.6931
        2   99.00 / 101.00     94.3069 /  97.6931
```

Here the fair price stays at 100 ticks. Each extra lot of inventory lowers both
GLFT prices by two ticks. The fixed control ignores inventory. These exaggerated
parameters make the effect visible: a price can cross the opposite best price.
The pricing model returns **raw prices**, not orders. The optional guard below
checks a snapshot; it does not submit orders or simulate execution.

[`Glft::prepare`](src/quoting.rs) implements the zero-drift, symmetric,
unit-lot asymptotic approximation in [Guéant, Lehalle & Fernandez-Tapia §4](https://arxiv.org/html/1105.3115v5#S4).
At distance `δ` ticks the assumed one-lot arrival rate is `A exp(-k δ)` per
second. `γ` is risk aversion per tick of one-lot P&L and `σ` is absolute
volatility in ticks per square-root second, not annualized return volatility.

```text
skew = σ sqrt(γ / (2 k A) · (1 + γ/k)^(1 + k/γ))
half = ln(1 + γ/k) / γ + skew / 2
center = fair - inventory · skew
bid = center - half                  ask = center + half
```

Supply finite `A, k, γ > 0` and `σ ≥ 0`. Prepare once when parameters change;
call `Quoter::quote` on each price or inventory update. The example uses
`A = 2, k = γ = 1, σ = 2`. Preparation rejects a non-normal `γ/k` or coefficients
outside the supported numerical range. Quotes must be finite, positive and
strictly ordered. No parameters are fitted from data here.

The default `std` feature enables GLFT preparation. Top-of-book features, fixed
quotes and `Quoter::from_coefficients` also work with `--no-default-features`.

## Guard new orders

[`QuoteGuard::apply`](src/guard.rs) takes a validated book, raw bid/ask, exposure
and requested sizes. It works without `std` and does not depend on GLFT.

```sh
cargo run --offline --example guard
```

Suppose the position limit is ±10 lots. You're long 6, with 3 buys outstanding,
and want to buy 5 more. Canceling one of the 3 does **not** immediately free a lot:

| Alternative snapshot | Position | Working buys | Awaiting cancel | New buys allowed |
| --- | ---: | ---: | ---: | ---: |
| Before cancel | 6 | 3 | 0 | 1 |
| Cancel pending | 6 | 2 | 1 | 1 |
| Canceled without filling | 6 | 2 | 0 | 2 |
| Filled before cancel | 7 | 2 | 0 | 1 |

* **Prices.** Use the same base ticks for both prices and the book. Grid step 1
  means prices are already in venue ticks. The guard rejects an off-grid book
  or an invalid raw pair, rounds the bid down and ask up, then rejects the whole
  pair if either would touch or cross the opposite best price. Both prices must
  be valid even if only one side requests size.
* **Sizes.** With limit `L`, filled position `q`, and remaining live quantities
  `B` and `S`, buy capacity is `L - q - B` and sell capacity is `L + q - S`.
  Negative capacity rejects the request. Otherwise each side is clipped to its
  own capacity. `None` means no new order on that side, not a cancel instruction.
* **Caller obligations.** Count each remaining lot once, including unacknowledged
  submissions and pending cancels. Use a consistent snapshot, serialize decisions
  and reserve accepted sizes before the next check. An old snapshot can approve
  the same capacity twice. Reconcile fills before releasing a canceled remainder.
  The exchange book can move after validation; enforce post-only at the venue.

The [guard proofs](proofs/src/Guard.antt) show that any partial fills of those
outstanding and newly capped quantities stay within the inventory bound. They
also cover arithmetic magnitude bounds and outward price rounding at a shared
integer scale. They do **not** prove the Rust float conversions, snapshot freshness
or the exchange's behavior. The [Rust tests](tests/guard.rs) independently enumerate
small fill scenarios and check floating-point and machine-width boundaries.

## Replay three snapshots

From this directory with stable Rust and Cargo, no market data account required:

```sh
cargo test --offline
printf '20 3 25 2\n20 4 25 1\n21 3 25 1\n' | cargo run --quiet --offline --example replay
```

```text
mid_ticks spread_ticks imbalance weighted_mid_ticks ofi_lots
22.5 5 0.2 23 -
22.5 5 0.6 24 2
23 4 0.5 24 3
```

Each row is `bid_ticks bid_lots ask_ticks ask_lots`. Feed consecutive snapshots
of **one** instrument, not incremental deltas. All four inputs must be positive
`u32` integers and the bid must be below the ask. The example stops at the first
invalid row. Restart after a data gap: the first row has no previous observation.

In row two the prices haven't moved, but one lot joins the bid and one leaves
the ask. Order flow is +2 lots and the weighted mid rises by one tick. The third
row improves the bid; its new size contributes +3, not the difference in sizes
at two different prices.

## Exact representation

Let `(b, B)` be the best bid price and size, `(a, A)` the best ask, and
`D = B + A`. [`Book::features`](src/lib.rs) returns integers:

| Quantity | Mathematical value | Stored representation |
| --- | --- | --- |
| Spread | `a - b` | `spread` |
| Midpoint | `(b + a) / 2` | `mid_x2 / 2` |
| Size imbalance (OBI) | `(B - A) / D` | `imbalance_num / depth` |
| Weighted mid | `(a·B + b·A) / D` | `b + weighted_offset_num / depth` |

The direct weighted numerator can need **65 bits**. Keeping the bid separate
leaves only `(a - b)·B`, a product of two `u32` values that fits in `u64`.
The floating-point accessors are optional. Near a large price, even a strictly
interior weighted mid can round to an endpoint; use the integers for comparisons.

`current.ofi_since(previous)` returns one signed best-level order flow increment
in lots, not a rolling sum or a trade classification. For either side, count
the new size on price improvement, the size change at an unchanged price, or
the negative old size on deterioration. Subtract the ask contribution from the
bid contribution. See [Cont, Kukanov & Stoikov](https://arxiv.org/abs/1011.6402).

## Measure adverse selection

The [`markouts` example](examples/markouts.rs) groups historical prints by the
direction of book imbalance, order flow and aggressive trading **before** each
print. It reports maker-side markouts at 10 ms, 100 ms and 1 s. For a passive buy,
a future midpoint below the trade price is adverse; for a sale the sign reverses.

Start with the [single-hour replay and data format](research/markouts.md).
The [five-date experiment](research/toxicity.md) then fits separate buy and
sell logistic models and compares them with a constant forecast and a book-only
model. It tests 1, 10 and 50 ms information lags and groups bursts of trades.
These are retrospective studies of public prints, not backtests of our quotes.
The in-memory `Tape` and [risk model](src/toxicity.rs) require `std`; neither
is part of the quoting path.

## Measure the reference

```sh
cargo bench --offline --bench l1
cargo bench --offline --bench quotes
```

Both benchmarks process 8,192 synthetic inputs in chunks of 1, 8, 64 or 8,192.
The [shared harness](benches/support/mod.rs) reports the
median of 21 sample means in ns/update, after warmup, with 64 passes per sample.
Inputs and output buffers are reused. The one-element case includes per-chunk
benchmark overhead; it is **not** a distribution of single-event latencies.
Neither benchmark times parsing, networking or exchange execution.

The [quote benchmark](benches/quotes.rs) uses the same `(fair, inventory)` pairs
for fixed quotes, prepared GLFT quotes and recomputing the GLFT coefficients on
every update. Each path checks its prices. Recomputing also includes a per-event
compiler optimization barrier on the parameters. It does not include estimation
of order arrival rates or volatility. `prepared+guard` includes pricing, outward
rounding, opposite-touch checks and size clipping. It uses a fixed, wide book
and varies inventory to exercise full, clipped and suppressed sizes. It does
not measure rejection latency or order transmission.

Three consecutive runs on an Apple M4 Pro, macOS 27.3, `rustc 1.89.0` (LLVM
20.1.7, `aarch64-apple-darwin`), using `cargo bench --locked --offline --bench quotes`.
Ranges are the minimum and maximum reported medians in ns/update:

| Chunk size | Fixed | Prepared GLFT | Prepare + quote | Prepared GLFT + guard |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 1.534–2.753 | 1.516–1.915 | 16.027–16.272 | 3.476–3.517 |
| 8 | 1.297–3.855 | 2.097–4.026 | 15.712–15.805 | 3.096–3.114 |
| 64 | 1.244–1.295 | 1.269–1.308 | 15.575–15.589 | 3.039–3.088 |
| 8,192 | 1.195–1.297 | 1.211–1.309 | 15.537–15.573 | 3.163–3.172 |

Small chunks varied considerably. These measurements support reusing coefficients
when the parameters are unchanged, not a claim that GLFT outperforms fixed spreads.

The [L1 benchmark](benches/l1.rs) starts from validated snapshots and measures
integer features, decoded values, and decoded values plus OFI. It excludes quoting.

One run on the same host with `cargo bench --locked --offline --bench l1`:

| Chunk size | Exact (ns/update) | Decoded | Decoded + OFI |
| ---: | ---: | ---: | ---: |
| 1 | 2.777 | 2.173 | 2.120 |
| 8 | 0.794 | 1.268 | 1.563 |
| 64 | 0.609 | 1.232 | 1.448 |
| 8,192 | 0.741 | 1.276 | 1.522 |

Use both tables as a local reference, not a performance guarantee or a comparison
with other pricing engines. Larger chunks also change the output buffer's cache footprint.

## Optional Rattle and AnTT checks

Use a sibling checkout named [`../rattle-arm64`](https://github.com/bruce3401/rattle-arm64)
with its [native AnTT build](https://github.com/bruce3401/rattle-arm64/blob/main/rattle/tools/macos-arm64/README.md).
The proof and fixed example target revision `9810c35c3da90d57799e0645af5cd86f140fbfc2`.
Only run trusted inputs with this experimental toolchain.

```sh
(cd proofs && ../../rattle-arm64/antt/target/release/antt check --no-cache src)
sh rattle/check.sh    # Apple Silicon macOS; requires Xcode Command Line Tools
```

AnTT checks the offset identity, strict midpoint and weighted-mid bounds for
positive sizes, and the 64-bit bound on the offset product for 32-bit inputs.
These are theorems about natural numbers, not verification of the Rust code,
rounding, compiler or generated machine code. The ARM64
smoke test compiles a fixed byte-sized Rattle example for row one and checks
its exit value against `25·3 + 20·2 = 115`. Divide by 5 lots to obtain 23 ticks.

**Local experiment, not in CI:** `sh rattle/check-spread.sh` needs a development
version of the sibling compiler with `--leaf` and `spread.rt`. Skip this check
when using the public revision above.
It compiles the sibling's spread function once and calls it with runtime prices.
Seven open books are compared against Rust. Locked and crossed inputs must return
the experimental ABI's zero sentinel. The Rust library does not link this object.

## License

Licensed under the [Apache License, Version 2.0](LICENSE). No exchange data is
distributed. Optional external datasets are subject to their providers' terms.
