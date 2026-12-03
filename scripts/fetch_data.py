"""Extract the three single-phase DOE design-line reference records."""
import csv
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import urllib.request

URL = "https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf"
SHA = "f59da31e7e41ae23acdb9974aca8daa8e3fcff4723b8916a0f1e8de39f3f8f53"
MAX = 10 * 1024 * 1024
ROOT = Path(__file__).resolve().parents[1]


def extract(pdf):
    with pdf.open("rb") as f:
        raw = f.read(MAX + 1)
    if len(raw) > MAX or hashlib.sha256(raw).hexdigest() != SHA:
        raise ValueError("source size or pinned SHA-256 mismatch")
    page = subprocess.check_output(["pdftotext", "-layout", "-f", "8", "-l", "8", str(pdf), "-"], text=True)
    title = "Table 1-A.3.1"
    if title not in page:
        raise ValueError("source table not found")
    representative = "\n".join(line[44:].strip() for line in page.splitlines()[:26])
    rows = re.findall(r"(\d+) kVA, 65°C, single-phase, (\d+)Hz, (\d+)V\s*primary, ([0-9/]+)V secondary", representative)
    if len(rows) != 3:
        raise ValueError("unexpected single-phase reference row count")
    with (ROOT / "dist" / "reference.csv").open("w", newline="", encoding="utf-8") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(("id", "family", "rating_kva", "frequency_hz", "primary_v", "secondary_v"))
        for i, (kva, hz, primary, secondary) in enumerate(rows, 1):
            writer.writerow((f"DOE-DL{i}", "liquid-immersed-single-phase", kva, hz, primary, secondary))


if len(sys.argv) == 2:
    extract(Path(sys.argv[1]))
else:
    with tempfile.TemporaryDirectory() as d:
        pdf = Path(d) / "source.pdf"
        with urllib.request.urlopen(URL, timeout=30) as response:
            pdf.write_bytes(response.read(MAX + 1))
        extract(pdf)
