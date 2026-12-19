# Does order flow improve a book-only forecast?

In two held-out BTC/USDT spot hours, adding flow reduced probability error
relative to book imbalance alone. The improvement shrank as the information
lag grew. **Even the lower-risk group had negative mean gross markout.**
This experiment does not change quotes or simulate passive fills.

## Fixed protocol

Each file covers 00:00–01:00 UTC on the **first day** of a different month,
not an entire month. We used Binance spot BTCUSDT from the [public Tardis.dev
sample](https://docs.tardis.dev/downloadable-csv-files/api). Units, receipt
timestamps, gap handling and as-of marks follow the [first experiment](markouts.md).

| Input | Date | Use | Book updates | Public prints |
| ---: | --- | --- | ---: | ---: |
| 1 | 2025-01-01 | Train (previously explored) | 203,717 | 93,525 |
| 2 | 2025-02-01 | Train | 232,969 | 97,185 |
| 3 | 2025-03-01 | Validation | 417,734 | 131,136 |
| 4 | 2025-04-01 | Test | 527,193 | 126,921 |
| 5 | 2025-05-01 | Test | 269,421 | 82,108 |

* **Target:** a strictly negative 100 ms markout conditional on a public trade
  with the specified passive side. Fit buys and sells separately. The trade
  identifies which model to evaluate, not a feature of either model. Zero is
  non-adverse. A tick is 0.01 USDT per BTC.
* **Timing:** use the last book strictly before `t − lag` and the preceding
  100 ms of flow. Vary lag over 1, 10 and 50 ms. Each recording stands alone.
  A longer lookback can cross a gap, so eligibility varies slightly by lag.
* **Sampling:** `burst` retains the first print in each consecutive run of
  same-aggressor prints whose adjacent arrival times are at most 1 ms apart.
  This is a proxy, not a reconstruction of parent orders. Group before coverage
  filtering; never replace an ineligible leader or use a later fill's price.
  All historical prints still contribute to trade flow. `print` keeps every
  eligible print as a sensitivity check. The two samples are not interchangeable.
* **Models:** the constant is the training adverse rate. OBI uses the continuous
  relative size imbalance. Full adds the signs of best-level OFI and net aggressive
  volume. The [Rust fitter](../src/toxicity.rs) starts at zero, takes 80 full-batch
  steps of size 0.8 on mean logistic loss, and adds `0.01 × weight` to each
  non-intercept gradient. No fitted scaling, class reweighting or threshold search.
  Refit per side, lag and sampling rule on days 1–2 only. Day 3 is diagnostic;
  it is not added to training, and no settings are selected from days 3–5.

## Held-out results

The Brier score is `mean((probability − outcome)²)` with outcomes 0 or 1.
**Lower is better.** Aggregate only `split=test`, weighting each side/day row by
its eligible observation count `n`. Improvement is `1 − full / OBI`.

| Sampling | Lag | Test n | Constant | OBI | Full | Improvement |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Burst | 1 ms | 25,460 | 0.2196 | 0.1367 | 0.1074 | 21.4% |
| Burst | 10 ms | 25,446 | 0.2196 | 0.1394 | 0.1187 | 14.9% |
| Burst | 50 ms | 25,341 | 0.2197 | 0.1490 | 0.1372 | 7.9% |
| Print | 1 ms | 203,974 | 0.1405 | 0.0996 | 0.0889 | 10.7% |
| Print | 10 ms | 203,817 | 0.1405 | 0.1008 | 0.0951 | 5.6% |
| Print | 50 ms | 203,025 | 0.1405 | 0.1077 | 0.1042 | 3.3% |

For the 1 ms burst model, the validation Brier scores (OBI → full) were
0.1346 → 0.1208 on buys and 0.1059 → 0.0881 on sells. The corresponding
test scores were 0.1510 → 0.1196 and 0.1743 → 0.1336 on April 1;
0.0989 → 0.0789 and 0.0961 → 0.0783 on May 1.

At a fixed 0.5 split on the full model, the two test hours combined gave:

| Burst, 1 ms | n | Negative markout | Mean gross markout (ticks) |
| --- | ---: | ---: | ---: |
| Score below 0.5 | 17,969 | 10.62% | −30.69 |
| Score at least 0.5 | 7,491 | 80.31% | −340.72 |

These are **observed frequencies**, not forecast probabilities. Use the band's
own count, not the whole row's `n`, to weight its rate and mean. The negative
mean in the first row shows why a probability alone cannot price downside.
Windows still overlap, capture streams can be offset, and two hours at the same
time of day do not establish generalization. No fees, fills of our orders,
queue priority or response time are modeled. Reserve new days for further tests.

## Reproduce from the repository root

The optional Python adapter downloads both public feeds. The Rust example
holds the five recordings in memory. Raw data stays in a temporary directory.

```sh
# Bash or zsh
(
  set -e
  d=$(mktemp -d)
  trap 'rm -rf "$d"' EXIT
  for day in 2025-01-01 2025-02-01 2025-03-01 2025-04-01 2025-05-01; do
    python3 -B tools/spot_sample.py --date "$day" --minutes 60 > "$d/$day"
  done
  cargo run --release --locked --offline --example toxicity -- "$d"/2025-*-01
)
```

The [runner](../examples/toxicity.rs) rejects repeated, mixed or out-of-order
UTC days. Stdout is CSV, with one row per evaluation day, sampling rule, lag and
maker side. `day` is the one-based input index. `low_negative` and `high_negative`
are fractions, not percentages. Empty bands have blank metrics. The deterministic
offline checks are `cargo test --offline --locked` and
`python3 -B -m unittest discover -s tools`.
