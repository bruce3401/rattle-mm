#!/usr/bin/env python3
"""Stream a public Binance BTCUSDT sample from Tardis starting at UTC midnight."""

import argparse
import csv
import gzip
import heapq
from datetime import date
from decimal import Decimal, InvalidOperation
from urllib.request import urlopen


MINUTE_US = 60_000_000
TICK = Decimal("0.01")
LOT = Decimal("0.00001")
PREFIX = ["exchange", "symbol", "timestamp", "local_timestamp"]
HEADERS = {
    "book_ticker": PREFIX + ["ask_amount", "ask_price", "bid_price", "bid_amount"],
    "trades": PREFIX + ["id", "side", "price", "amount"],
}


def sample_date(text):
    try:
        day = date.fromisoformat(text)
    except ValueError as exc:
        raise argparse.ArgumentTypeError("expected a valid date (YYYY-MM-01)") from exc
    if day.day != 1 or day.isoformat() != text:
        raise argparse.ArgumentTypeError("expected the first of a month (YYYY-MM-01)")
    return day


def units(text, step):
    if "_" in text or text != text.strip():
        raise ValueError(f"unexpected separator in decimal {text!r}")
    try:
        value = Decimal(text)
    except InvalidOperation as exc:
        raise ValueError(f"invalid decimal {text!r}") from exc
    if not value.is_finite() or not step <= value <= step * (2**32 - 1):
        raise ValueError(f"{text!r} outside positive u32 range in units of {step}")
    # Both steps are powers of ten. Compare before converting so no digits are lost.
    if value.quantize(step) != value:
        raise ValueError(f"{text!r} is not a multiple of {step}")
    return int(value / step)


def event(name, ts, fields):
    if name == "book_ticker":
        ask_size, ask_price, bid_price, bid_size = fields
        bid, ask = units(bid_price, TICK), units(ask_price, TICK)
        if bid >= ask:
            raise ValueError("locked or crossed book")
        return "B", ts, bid, units(bid_size, LOT), ask, units(ask_size, LOT)

    trade_id, side, price, amount = fields
    if not trade_id.isdigit() or side not in ("buy", "sell"):
        raise ValueError("invalid trade id or aggressor side")
    return "T", ts, side, units(price, TICK), units(amount, LOT)


def read_rows(rows, name, start_us, minutes):
    if next(rows, None) != HEADERS[name]:
        raise ValueError("unexpected CSV header")
    previous = start_us
    last_minute = -1
    for row in rows:
        if len(row) != 8 or row[:2] != ["binance", "BTCUSDT"]:
            raise ValueError("expected eight fields for binance BTCUSDT")
        if not row[2].isdigit() or not row[3].isdigit():
            raise ValueError("invalid timestamp")
        ts = int(row[3])
        minute = (ts - start_us) // MINUTE_US
        if ts < previous or minute >= 1440:
            raise ValueError(f"decreasing or out-of-day local_timestamp: {ts}")
        if minute >= minutes:
            break
        # Require activity in every requested minute for BTCUSDT.
        if minute > last_minute + 1:
            raise ValueError(f"missing data in minute {last_minute + 1}")
        previous, last_minute = ts, minute
        yield event(name, ts, row[4:])
    else:
        # Only the full day can end at gzip EOF without a record past the cutoff.
        if minutes < 1440:
            raise ValueError("unexpected EOF before the requested cutoff")
    if last_minute != minutes - 1:
        raise ValueError("incomplete slice: missing final minute")


def feed(name, day, minutes):
    path = day.isoformat().replace("-", "/")
    start_us = (day - date(1970, 1, 1)).days * 1440 * MINUTE_US
    url = f"https://datasets.tardis.dev/v1/binance/{name}/{path}/BTCUSDT.csv.gz"
    with urlopen(url, timeout=30) as response, gzip.open(
        response, "rt", encoding="ascii", newline=""
    ) as stream:
        rows = csv.reader(stream, strict=True)
        try:
            yield from read_rows(rows, name, start_us, minutes)
        except (ValueError, csv.Error) as exc:
            raise ValueError(f"{name} line {rows.line_num}: {exc}") from exc


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--date", type=sample_date, metavar="YYYY-MM-01", default="2025-01-01",
        help="first day of a UTC month (default: %(default)s)",
    )
    parser.add_argument("--minutes", type=int, default=60, help="1..1440 (default: 60)")
    args = parser.parse_args(argv)
    if not 1 <= args.minutes <= 1440:
        parser.error("--minutes must be in 1..1440")

    books = feed("book_ticker", args.date, args.minutes)
    trades = feed("trades", args.date, args.minutes)
    # Preserve CSV order; on equal arrival times, books precede trades.
    for record in heapq.merge(books, trades, key=lambda row: row[1]):
        print(*record)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, EOFError) as exc:
        raise SystemExit(f"spot_sample: {exc}") from exc
