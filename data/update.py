"""Writes data/sweden.csv, the rates of the mortgage rules at the end of each month.

    pip install openpyxl
    python data/update.py FOLDER

FOLDER holds the monthly files of EIOPA, as downloaded, from "Monthly technical information" on
https://www.eiopa.europa.eu/tools-and-data/risk-free-interest-rate-term-structures_en
The yields of covered bonds come from the Riksbank while this runs. data/README.md explains the calculation.
"""

import csv
import io
import json
import re
import sys
import urllib.request
import zipfile
from datetime import datetime
from pathlib import Path

import openpyxl

YEARS = range(1, 11)
COVERED = {2: "SEMB2YCACOMB", 5: "SEMB5YCACOMB"}
API = "https://api.riksbank.se/swea/v1/Observations/{}/{}/{}"


def swaps(path):
    """The day of a file, and the swap rates that EIOPA started from, in percent."""
    with zipfile.ZipFile(path) as archive:
        name = next(name for name in archive.namelist() if "Term_Structures" in name)
        book = openpyxl.load_workbook(io.BytesIO(archive.read(name)), data_only=True, read_only=True)
    rows = list(book["RFR_spot_no_VA"].iter_rows(max_row=20, values_only=True))
    # The file of May 2023 has no day inside, so it comes from the name, such as EIOPA_RFR_20230531_Term_Structures.xlsx.
    day = datetime.strptime(re.search(r"\d{8}", name)[0], "%Y%m%d").date()
    column = rows[1].index("Sweden")
    cell = {row[1]: row[column] for row in rows}
    # Such as SE_30_11_2026_SWP_LLP_10_EXT_10_UFR_3.30: made from swaps
    if not (cell["Coupon_freq"] == 1 and "_SWP_" in rows[2][column]):
        raise ValueError(f"{path}: the curve is not made of swaps with yearly payments")
    discount = [(1 + cell[year]) ** -year for year in YEARS]
    par = [(1 - discount[year - 1]) / sum(discount[:year]) for year in YEARS]
    return day, [100 * rate + cell["CRA"] / 100 for rate in par]


def covered(series, first, last):
    with urllib.request.urlopen(API.format(series, first, last), timeout=60) as answer:
        return [(row["date"], row["value"]) for row in json.load(answer)]


def main():
    months = dict(sorted(swaps(path) for path in Path(sys.argv[1]).glob("*.zip")))
    first, last = min(months).replace(day=1), max(months)
    yields = {years: covered(series, first, last) for years, series in COVERED.items()}
    with open(Path(__file__).parent / "sweden.csv", "w", newline="") as file:
        file.write("# Swedish rates at the end of each month, in percent. README.md has the sources and the calculation.\n")
        out = csv.writer(file, lineterminator="\n")
        out.writerow(["date", *(f"swap_{year}" for year in YEARS), *(f"covered_{years}" for years in COVERED)])
        for day, rates in months.items():
            ends = [[value for date, value in series if date <= str(day)][-1] for series in yields.values()]
            out.writerow([day, *(f"{rate:.3f}" for rate in rates), *(f"{value:.3f}" for value in ends)])


main()
