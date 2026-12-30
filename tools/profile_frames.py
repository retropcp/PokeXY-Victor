"""Compare completed F7 captures without extracting game data or reading saves."""
import argparse
import csv
from collections import Counter
from io import TextIOWrapper
from pathlib import Path
from statistics import median, quantiles
from zipfile import ZipFile


def timings(values):
    if not values:
        return "unavailable"
    percentiles = quantiles(values, n=100, method="inclusive") if len(values) > 1 else values * 99
    return " / ".join(f"{n/1000:.2f}" for n in (median(values), percentiles[94], percentiles[98], max(values)))


def report(path):
    with ZipFile(path) as archive:
        with archive.open("frames.csv") as stream:
            rows = list(csv.DictReader(TextIOWrapper(stream, encoding="utf-8-sig")))
        if not rows:
            return
        duplicates = Counter()
        if "evaluators.csv" in archive.namelist():
            with archive.open("evaluators.csv") as stream:
                for row in csv.DictReader(TextIOWrapper(stream, encoding="utf-8-sig")):
                    if row["kind"] == "clip" and row["extra_pass"] == "1" and int(row["calls"]) > 1:
                        duplicates[row["source"]] += 1
    print(f"\n{path.name}  frames {rows[0]['frame']}-{rows[-1]['frame']}")
    print("Milliseconds, median / p95 / p99 / maximum")
    for label, key, logic in [
        ("Game step", "emulation_us", None),
        ("Logic due", "emulation_us", "1"),
        ("Extra draw", "emulation_us", "0"),
        ("GPU busy", "gpu_busy_us", None),
        ("Presenter", "presenter_us", None),
        ("Submit interval", "present_interval_us", None),
    ]:
        values = [int(r[key]) for r in rows if r[key] and
                  (logic is None or r["logic_due"] == logic)]
        print(f"  {label:<17} {timings(values)}")
    late = [r for r in rows if int(r["emulation_us"]) * int(r["scheduled_hz"]) > 1_000_000]
    print(f"Game steps over budget  {len(late)}/{len(rows)}")
    submitted = [r for r in rows if r["result"] == "submitted" and r["swaps"]]
    if submitted:
        stalled = [r["frame"] for r in submitted if r["swaps"] == "0"]
        print(f"Submissions without a swap  {len(stalled)}/{len(submitted)}")
        if stalled:
            print("  First affected frames  " + ", ".join(stalled[:10]))
    for key in ("interpreted", "fallbacks", "dropped_records"):
        values = [int(r[key]) for r in rows if r[key]]
        print(f"{key:<23} {sum(values) if values else 'unavailable'}")
    for source, count in duplicates.most_common():
        print(f"Repeated clip on extra draw  {source}  {count} records")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captures", nargs="+", type=Path, help="F7 ZIP or frame-dumps folder")
    for arg in parser.parse_args().captures:
        for capture in sorted(arg.glob("frames-*.zip")) if arg.is_dir() else [arg]:
            report(capture)
