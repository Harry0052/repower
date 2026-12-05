#!/usr/bin/env python3
"""Re-download the three pinned files and stop if a hash has moved.

This does not overwrite data/raw. A mismatch means the upstream file changed
and a person has to look at it before any CSV is regenerated.
"""

from __future__ import annotations

import hashlib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PINS = [
    (
        "https://www.ecfr.gov/api/versioner/v1/full/2025-12-01/title-10.xml?part=431&section=431.196",
        ROOT / "data/raw/ecfr-10cfr-431.196-2025-12-01.xml",
        "a81c36b25e66fe6aba10dd973139ba2e7ad606d73017504855b7062df4baa5af",
        {"Accept": "application/xml", "Accept-Encoding": "gzip"},
    ),
    (
        "https://www.eia.gov/electricity/annual/xls/epa_01_03.xlsx",
        ROOT / "data/raw/eia-epa-01-03.xlsx",
        "4fc40d70058d842c9b3c91232898c772bee2b55d7d84d9fc2f5ce58f124ef198",
        {},
    ),
    (
        "https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf",
        ROOT / "data/raw/doe-dt-nopm-tsd-2012.pdf",
        "f59da31e7e41ae23acdb9974aca8daa8e3fcff4723b8916a0f1e8de39f3f8f53",
        {},
    ),
]


def main() -> None:
    for url, path, expected, headers in PINS:
        request = urllib.request.Request(url, headers={"User-Agent": "repower-fetch", **headers})
        with urllib.request.urlopen(request, timeout=60) as response:
            payload = response.read()
        digest = hashlib.sha256(payload).hexdigest()
        local = hashlib.sha256(path.read_bytes()).hexdigest()
        if digest != expected or local != expected:
            raise SystemExit(f"hash moved for {path.name}: remote {digest} local {local} pin {expected}")
        print(f"{path.name} matches {expected}")


if __name__ == "__main__":
    main()
