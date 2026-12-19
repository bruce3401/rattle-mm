"""Offline tests for spot_sample.py using synthetic, in-memory CSV streams."""

import argparse
import gzip
import io
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

if __package__:
    from . import spot_sample as sample
else:
    import spot_sample as sample


def response(name, times):
    fields = "0.00002,1.01,1,0.00003" if name == "book_ticker" else "7,sell,1,0.00004"
    header = ",".join(sample.HEADERS[name]) + "\n"
    body = "".join(f"binance,BTCUSDT,{ts},{ts},{fields}\n" for ts in times)
    return io.BytesIO(gzip.compress((header + body).encode("ascii")))


class SpotSampleTest(unittest.TestCase):
    def test_default_and_leap_year_midnights(self):
        march = ["--date", "2024-03-01", "--minutes", "1"]
        for args, path, start, minutes in (
            ([], "2025/01/01", 1_735_689_600_000_000, 60),
            (march, "2024/03/01", 1_709_251_200_000_000, 1),
        ):
            with self.subTest(path=path):
                end = start + minutes * 60_000_000
                times = [*range(start, end, 60_000_000), end - 1, end]
                feeds = [response(name, times) for name in ("book_ticker", "trades")]
                out = io.StringIO()
                with patch.object(sample, "urlopen", side_effect=feeds) as fetch:
                    with redirect_stdout(out):
                        sample.main(args)
                for name in ("book_ticker", "trades"):
                    url = f"https://datasets.tardis.dev/v1/binance/{name}/{path}/BTCUSDT.csv.gz"
                    fetch.assert_any_call(url, timeout=30)
                expected = []
                for ts in times[:-1]:
                    expected.extend([f"B {ts} 100 3 101 2", f"T {ts} sell 100 4"])
                self.assertEqual(out.getvalue().splitlines(), expected)

    def test_invalid_dates(self):
        for text in ("2025-02-02", "2025-13-01", "2025-2-01", "20250101", "2024-W01-1"):
            with self.subTest(text=text), self.assertRaises(argparse.ArgumentTypeError):
                sample.sample_date(text)

    def test_slice_boundaries(self):
        start = 1_735_689_600_000_000
        day = sample.sample_date("2025-01-01")
        end = start + 86_400_000_000

        def trades(times, minutes):
            with patch.object(sample, "urlopen", return_value=response("trades", times)):
                return list(sample.feed("trades", day, minutes))

        self.assertEqual(len(trades(range(start, end, 60_000_000), 1440)), 1440)
        for times, minutes, error in (
            ([start - 1], 1, "out-of-day"),
            ([start + 1, start], 1, "decreasing"),
            ([start, end], 1, "out-of-day"),
            ([start], 1, "unexpected EOF"),
            ([start + 60_000_000], 1, "missing final minute"),
            ([start, start + 120_000_000], 3, "missing data in minute 1"),
        ):
            with self.subTest(times=times), self.assertRaisesRegex(ValueError, error):
                trades(times, minutes)

    def test_exact_positive_u32_units(self):
        for step, maximum in ((sample.TICK, "42949672.95"), (sample.LOT, "42949.67295")):
            self.assertEqual(sample.units(str(step), step), 1)
            self.assertEqual(sample.units(maximum + "00", step), 2**32 - 1)
            almost_one = "1." + "0" * 30 + "1"
            for bad in ("0", "-1", "NaN", "Inf", "1_0", "42949673", almost_one):
                with self.subTest(step=step, bad=bad), self.assertRaises(ValueError):
                    sample.units(bad, step)


if __name__ == "__main__":
    unittest.main()
