# When does a passive trade move against the maker?

This experiment asks whether the sign of pressure **before** a public spot
trade separates favorable from adverse subsequent price moves. The trade's
aggressor identifies the opposite, passive side after the fact. It is not an
input available to a quoting model in advance.

## Run without a network

From the repository root, feed one instrument in nondecreasing receipt time
(microseconds). A book row is `B time bid bid_lots ask ask_lots`; a trade is
`T time aggressor price lots`. Prices and quantities are positive integer ticks
and lots. The side is the taker, not the maker. Ties retain input order.

```sh
cargo run --quiet --release --offline --example markouts <<'TAPE'
B 0 100 5 102 5
B 150000 100 1 102 8
T 200000 sell 100 1
B 210000 99 3 100 2
B 300000 101 1 102 3
B 800000 101 8 103 8
B 1200000 102 3 103 9
TAPE
```

The seller hits a passive buyer at 100. The three midpoints are 99.5, 101.5
and 102.5, so the buyer's gross markouts are **−0.5, +1.5 and +2.5 ticks**.
CSV goes to stdout, coverage counts to stderr. Empty groups are omitted.

## Measurement rules

1. For each print at `t`, set the feature cutoff to `c = t − 1 ms`. This is a
   fixed information lag on the capture clock, not a measured exchange latency.
   Exclude every event at or after `c` from the features, including ties.
2. `obi` is relative size imbalance in the last book before `c`. `ofi` sums
   [best-level flow](../README.md#exact-representation) over `[c − 100 ms, c)`.
   `trade_flow` is buy-initiated minus sell-initiated lots in the same window.
   Each signal is evaluated separately. Negative pressure is `against` a passive
   buyer; positive pressure is `against` a passive seller. Zero is `neutral`.
3. At each horizon use the **last** book at or before `t + h`, never the next
   price update. Markout is `mid(t+h) − trade_price` for a maker buy and the
   reverse for a maker sell. Integer half-ticks preserve the sign exactly.
   Report the arithmetic mean in ticks and the percent strictly below zero.
4. Use the same prints at every horizon. Require a book strictly before the
   window and book coverage through `t + 1 s`. Drop any window spanning a gap
   over 500 ms between successive books. This conservative filter can exclude
   quiet periods; it cannot detect all missing messages. Split known outages
   into separate tapes. No forward filling past the end of a recording.

Each trade counts once per signal regardless of size. A sweep may produce many
correlated prints, and neighboring windows overlap. We neither assume a print
was at our quote nor simulate fills, queue position, fees, inventory or network
delays. Mean markouts are **not** strategy P&L or independent observations.

## BTC/USDT spot: first hour of 2025-01-01 UTC

The optional [Python 3 adapter](../tools/spot_sample.py) streams the public
first-of-month [Tardis.dev sample](https://docs.tardis.dev/downloadable-csv-files/api)
for Binance spot `BTCUSDT`. It merges the native `book_ticker` and `trades`
[CSVs](https://docs.tardis.dev/downloadable-csv-files/data-types) on
`local_timestamp`, preserving each feed's order and putting books first on ties.
Price ticks are 0.01 USDT and size lots are 0.00001 BTC. No API key, third-party
Python packages or redistribution of the source data is required.

```sh
# Bash or zsh. Only analyze the file if both feeds completed successfully.
(
  set -eo pipefail
  tape=$(mktemp)
  trap 'rm -f "$tape"' EXIT
  python3 tools/spot_sample.py --minutes 60 > "$tape"
  cargo build --release --locked --offline --example markouts
  report=target/release/examples/markouts
  "$report" < "$tape"
  # Independent tapes at 00:30 UTC; no lookback or labels across the cut.
  awk '$2 <  1735691400000000' "$tape" | "$report"
  awk '$2 >= 1735691400000000' "$tape" | "$report"
)
```

For this liquid pair the adapter requires activity in each minute of each feed.
That does not prove every message was received. The Rust analysis holds the
merged tape in memory. The input above contained 203,717 book updates and
93,525 prints. Of those prints 91,721 qualified; 5 lacked boundary coverage and
1,799 spanned long book gaps.

**OFI sign versus passive side.** Percentages are the fraction of prints with
negative gross markout, not a directional prediction accuracy.

| Maker | OFI pressure | Prints | 10 ms | 100 ms | 1 s | Mean at 100 ms (ticks) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Buy | Against | 32,277 | 83.34% | 88.89% | 90.87% | −433.82 |
| Buy | Neutral | 2,365 | 37.63% | 38.65% | 43.68% | −218.30 |
| Buy | With | 4,215 | 36.73% | 39.15% | 45.67% | −109.36 |
| Sell | Against | 44,519 | 86.93% | 88.89% | 88.49% | −511.57 |
| Sell | Neutral | 3,517 | 48.14% | 48.79% | 52.91% | −359.78 |
| Sell | With | 4,828 | 44.57% | 47.10% | 52.38% | −223.53 |

The 100 ms difference (**against minus with**) stayed positive when replaying
the halves separately: 52.37 then 46.93 percentage points for passive buys,
53.86 then 33.57 for passive sells. The second half was not a held-out model
test. No model parameters were fitted. Splitting removes additional observations
at the boundary, so the half-hour counts need not sum to the full-hour count.

Two limitations matter for a possible guard. First, pressure was against the
maker for 83.7% of eligible prints. Skipping those events in hindsight would
remove most of the sample, not establish a better fill rate. Second, even the
`with` groups had negative mean markouts at 100 ms. Before using a signal to
change quotes, compare independent days, group correlated prints, and model
which orders could actually have been resting and filled.
