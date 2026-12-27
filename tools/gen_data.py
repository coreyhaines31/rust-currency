#!/usr/bin/env python3
"""Rebuilds the bundled currency data from a local copy of Unicode CLDR JSON.

  python3 tools/gen_data.py --from-cldr DIR

Rewrites data/currencies.tsv and data/symbols.tsv from the CLDR JSON files in DIR
(see data/NOTICE for the exact files and version). Runs offline. The library
embeds the TSV files at compile time (src/data.rs), so there is no generated
source to update afterwards.

The ISO 4217 facts below (minor units where CLDR's display digits differ, and
numeric codes CLDR does not map yet) are encoded by hand as facts; no ISO
standard text is copied.
"""

import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CURRENCIES_TSV = os.path.join(ROOT, "data", "currencies.tsv")
SYMBOLS_TSV = os.path.join(ROOT, "data", "symbols.tsv")

# ISO 4217 minor units that differ from CLDR's display digits
# (CLDR rounds some currencies to whole units for display).
ISO_MINOR_UNITS = {
    "AFN": "2", "ALL": "2", "COP": "2", "HUF": "2", "IDR": "2", "IQD": "3",
    "IRR": "2", "KPW": "2", "LAK": "2", "LBP": "2", "MGA": "2", "MMK": "2",
    "SOS": "2", "SYP": "2", "YER": "2",
    # Codes with no minor unit ("N.A." in ISO 4217).
    "XAG": "-", "XAU": "-", "XPD": "-", "XPT": "-", "XBA": "-", "XBB": "-",
    "XBC": "-", "XBD": "-", "XDR": "-", "XSU": "-", "XUA": "-", "XTS": "-",
    "XXX": "-",
}

# ISO 4217 numeric codes that CLDR 49.1 does not map yet.
ISO_NUMERIC = {"BYN": "933", "SLE": "925", "XCG": "532", "ZWG": "924"}

# Codes CLDR lists as current that are not ISO 4217 codes, or have no English
# name in CLDR yet.
EXCLUDE = {"CNH", "XAD"}

# ISO 4217 codes CLDR marks as no longer current in any region.
EXTRA = {"SVC": ("222", "2")}

FUNDS = {"BOV", "CHE", "CHW", "CLF", "COU", "MXV", "USN", "UYI", "UYW"}
METALS = {"XAG", "XAU", "XPD", "XPT"}
SPECIAL = {"XBA", "XBB", "XBC", "XBD", "XDR", "XSU", "XUA", "XTS", "XXX"}

NAME_FIXES = {"XCG": "Caribbean Guilder"}

# Supported locale -> CLDR locale files, most specific first.
LOCALES = [
    ("en-US", ["en"]),
    ("de-DE", ["de"]),
    ("fr-FR", ["fr"]),
    ("ja-JP", ["ja"]),
    ("en-IN", ["en-IN", "en"]),
]


def kind_of(code):
    if code in FUNDS:
        return "fund"
    if code in METALS:
        return "metal"
    if code in SPECIAL:
        return "special"
    return "circulating"


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def from_cldr(src):
    data = load(os.path.join(src, "currencyData.json"))["supplemental"]["currencyData"]
    maps = load(os.path.join(src, "codeMappings.json"))["supplemental"]["codeMappings"]
    names = load(os.path.join(src, "en", "currencies.json"))["main"]["en"]["numbers"]["currencies"]

    current = set()
    for entries in data["region"].values():
        for entry in entries:
            for code, info in entry.items():
                if "_to" not in info:
                    current.add(code)
    for code in maps:
        if len(code) == 3 and code.startswith("X"):
            current.add(code)
    current -= EXCLUDE

    fractions = data["fractions"]
    rows = []
    for code in sorted(current | set(EXTRA)):
        numeric = ISO_NUMERIC.get(code) or maps.get(code, {}).get("_numeric")
        if code in EXTRA:
            numeric, digits = EXTRA[code]
        else:
            digits = ISO_MINOR_UNITS.get(code, fractions.get(code, fractions["DEFAULT"])["_digits"])
        if numeric is None:
            sys.exit(f"no numeric code for {code}")
        name = NAME_FIXES.get(code) or names[code]["displayName"]
        rows.append((code, numeric.zfill(3), digits, kind_of(code), name))

    with open(CURRENCIES_TSV, "w", encoding="utf-8") as f:
        f.write("# code\tnumeric\tminor_units\tkind\tname\n")
        for row in rows:
            f.write("\t".join(row) + "\n")

    codes = {row[0] for row in rows}
    with open(SYMBOLS_TSV, "w", encoding="utf-8") as f:
        f.write("# locale\tcode\tsymbol\n")
        for tag, files in LOCALES:
            merged = {}
            for name in reversed(files):
                cur = load(os.path.join(src, name, "currencies.json"))["main"][name]["numbers"]["currencies"]
                for code, info in cur.items():
                    sym = info.get("symbol")
                    if sym is not None:
                        merged[code] = sym
            for code in sorted(codes):
                sym = merged.get(code)
                if sym and sym != code and sym != "¤":
                    f.write(f"{tag}\t{code}\t{sym}\n")


def main(argv):
    if len(argv) != 3 or argv[1] != "--from-cldr":
        sys.exit(__doc__)
    from_cldr(argv[2])


if __name__ == "__main__":
    main(sys.argv)
