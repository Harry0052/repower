#!/usr/bin/env python3
"""Turn the pinned public files into strict CSVs.

The Rust engine reads those CSVs. This script does not invent rows: every
standard cell comes from the eCFR XML, every shipment and design-line cell
comes from the DOE PDF, and every EIA cell comes from the workbook. If a
layout check fails, the script exits rather than writing a partial table.
"""

from __future__ import annotations

import csv
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import zipfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RAW = ROOT / "data" / "raw"
DATA = ROOT / "data"

ECFR = RAW / "ecfr-10cfr-431.196-2025-12-01.xml"
EIA = RAW / "eia-epa-01-03.xlsx"
DOE = RAW / "doe-dt-nopm-tsd-2012.pdf"

PINS = {
    "ecfr": {
        "path": ECFR,
        "sha256": "a81c36b25e66fe6aba10dd973139ba2e7ad606d73017504855b7062df4baa5af",
        "bytes": 52834,
        "url": "https://www.ecfr.gov/api/versioner/v1/full/2025-12-01/title-10.xml?part=431&section=431.196",
        "retrieved": "2025-12-01",
        "title": "10 CFR 431.196, eCFR version dated 2025-12-01",
        "licence": "US government work, public domain (17 USC 105)",
    },
    "eia": {
        "path": EIA,
        "sha256": "4fc40d70058d842c9b3c91232898c772bee2b55d7d84d9fc2f5ce58f124ef198",
        "bytes": 13553,
        "url": "https://www.eia.gov/electricity/annual/xls/epa_01_03.xlsx",
        "retrieved": "2026-12-04",
        "title": "EIA Electric Power Annual Table 1.3, Supply and Disposition of Electricity, 2015 through 2025",
        "licence": "US government work, public domain. Acknowledge EIA and the publication.",
    },
    "doe": {
        "path": DOE,
        "sha256": "f59da31e7e41ae23acdb9974aca8daa8e3fcff4723b8916a0f1e8de39f3f8f53",
        "bytes": 449069,
        "url": "https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf",
        "retrieved": "2012-05-29",
        "title": "DOE supplemental post-NOPR analysis for distribution transformers, 29 May 2012",
        "licence": "US government work, public domain (17 USC 105)",
    },
}

NS = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
MONTHS = {
    "January": "01",
    "February": "02",
    "March": "03",
    "April": "04",
    "May": "05",
    "June": "06",
    "July": "07",
    "August": "08",
    "September": "09",
    "October": "10",
    "November": "11",
    "December": "12",
}


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 16), b""):
            digest.update(chunk)
    return digest.hexdigest()


def check_pins() -> None:
    for pin in PINS.values():
        path = pin["path"]
        if not path.is_file():
            raise SystemExit(f"missing pinned source {path}")
        size = path.stat().st_size
        digest = sha256(path)
        if size != pin["bytes"] or digest != pin["sha256"]:
            raise SystemExit(
                f"pin mismatch for {path.name}: size {size} sha {digest}"
            )


def text_of(fragment: str) -> str:
    raw = re.sub(r"<[^>]+>", "", fragment)
    raw = (
        raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&#x2014;", "—")
        .replace("&#8212;", "—")
    )
    return re.sub(r"\s+", " ", raw).strip()


def cells_of(row: str) -> list[str]:
    found = re.findall(r"<T[DH][^>]*>([\s\S]*?)</T[DH]>", row)
    return [text_of(cell) for cell in found]


def iso_date(phrase: str) -> str:
    match = re.fullmatch(r"(January|February|March|April|May|June|July|August|September|October|November|December) (\d{1,2}), (\d{4})", phrase)
    if not match:
        raise ValueError(f"unparsed date {phrase}")
    month, day, year = match.groups()
    return f"{year}-{MONTHS[month]}-{int(day):02d}"


def governing_dates(paragraph: str) -> tuple[str, str]:
    both = re.search(
        r"on or after ([A-Z][a-z]+ \d{1,2}, \d{4}), but before ([A-Z][a-z]+ \d{1,2}, \d{4})",
        paragraph,
    )
    if both:
        return iso_date(both.group(1)), iso_date(both.group(2))
    one = re.search(r"on or after ([A-Z][a-z]+ \d{1,2}, \d{4})", paragraph)
    if not one:
        raise ValueError(f"no effective date in: {paragraph[:180]}")
    return iso_date(one.group(1)), ""


def governing_class(paragraph: str) -> tuple[str, str]:
    if "Low-Voltage Dry-Type" in paragraph or "low-voltage dry-type" in paragraph or "low-voltage, dry-type" in paragraph:
        return "low-voltage-dry-type", "not-applicable"
    if re.search(r"not a submersible", paragraph):
        return "liquid-immersed", "non-submersible"
    if re.search(r"efficiency of a submersible", paragraph):
        return "liquid-immersed", "submersible-only"
    if "Medium-Voltage Dry-Type" in paragraph or "medium-voltage dry-type" in paragraph:
        return "medium-voltage-dry-type", "not-applicable"
    if "Liquid-Immersed" in paragraph or "liquid-immersed" in paragraph:
        return "liquid-immersed", "all"
    raise ValueError(f"unrecognized equipment class: {paragraph[:180]}")


def load_percent(note: str) -> str:
    if re.search(r"35 percent", note):
        return "35"
    if re.search(r"50 percent", note):
        return "50"
    raise ValueError(f"no load fraction in note: {note[:180]}")


def hundredths(token: str) -> str:
    if not re.fullmatch(r"\d{2}\.\d{1,2}", token):
        raise ValueError(f"efficiency is not one or two decimals: {token}")
    whole, frac = token.split(".")
    frac = frac.ljust(2, "0")
    value = int(whole) * 100 + int(frac)
    if not 9000 <= value <= 10000:
        raise ValueError(f"efficiency outside 90.00 to 100.00: {token}")
    return str(value)


def cell_kind(token: str) -> str:
    if token == "":
        return "empty"
    if re.fullmatch(r"\d{2}\.\d{1,2}", token) and float(token) >= 90:
        return "efficiency"
    if re.fullmatch(r"\d+(?:\.\d)?", token):
        return "kva"
    return "other"


def is_data_row(values: list[str]) -> bool:
    kinds = [cell_kind(value) for value in values]
    if any(kind == "other" for kind in kinds):
        return False
    return "kva" in kinds and "efficiency" in kinds


def kva_token(token: str) -> str:
    if not re.fullmatch(r"\d+(?:\.\d)?", token):
        raise ValueError(f"unexpected kVA token: {token}")
    return token


def parse_standards(xml: str) -> list[dict[str, str]]:
    blocks = list(re.finditer(r"<P>[\s\S]*?</P>|<TABLE[\s\S]*?</TABLE>", xml))
    context = ""
    pending: list[dict[str, object]] = []
    for found in blocks:
        block = found.group(0)
        if block.startswith("<TABLE"):
            pending.append({"paragraph": context, "table": block, "notes": []})
            continue
        prose = text_of(block)
        if "shall be no less" in prose:
            context = prose
        elif prose.startswith("All efficiency values are at") and pending:
            pending[-1]["notes"].append(prose)
    if len(pending) != 10:
        raise SystemExit(f"expected 10 CFR tables, found {len(pending)}")

    rows: list[dict[str, str]] = []
    for index, item in enumerate(pending, 1):
        paragraph = str(item["paragraph"])
        equipment, scope = governing_class(paragraph)
        start, end = governing_dates(paragraph)
        notes = [text_of(item["table"])]
        notes.extend(item["notes"])
        joined = " ".join(notes)
        # The table body itself may not contain the load sentence; the following
        # paragraph does for the 2007 and 2010 tables. Require exactly one fraction.
        fractions = set(re.findall(r"(35|50) percent", joined))
        if len(fractions) != 1:
            raise SystemExit(f"table {index} load fraction ambiguous: {fractions}")
        load = fractions.pop()
        table_rows = re.findall(r"<TR[\s\S]*?</TR>", str(item["table"]))
        data_rows = []
        for raw_row in table_rows:
            values = cells_of(raw_row)
            if not values or not is_data_row(values):
                continue
            data_rows.append(values)
        if not data_rows:
            raise SystemExit(f"table {index} has no data rows")
        width = len(data_rows[0])
        if any(len(values) != width for values in data_rows):
            raise SystemExit(f"table {index} has uneven rows")
        if width == 4:
            series = [(0, 1, "single", ""), (2, 3, "three", "")]
        elif width == 8:
            bils = ("20-45", "46-95", "ge-96")
            series = [(0, 1, "single", bils[0]), (0, 2, "single", bils[1]), (0, 3, "single", bils[2]),
                      (4, 5, "three", bils[0]), (4, 6, "three", bils[1]), (4, 7, "three", bils[2])]
        else:
            raise SystemExit(f"table {index} width {width} is not a known CFR shape")
        for values in data_rows:
            for kva_at, eff_at, phase, bil in series:
                kva = values[kva_at]
                eff = values[eff_at]
                if eff == "":
                    if kva == "" or bil:
                        continue
                    raise SystemExit(f"table {index} has a kVA with no efficiency: {values}")
                if kva == "":
                    raise SystemExit(f"table {index} has an efficiency with no kVA: {values}")
                rows.append(
                    {
                        "table_index": str(index),
                        "class": equipment,
                        "scope": scope,
                        "effective_start": start,
                        "effective_end": end,
                        "load_percent": load,
                        "phase": phase,
                        "bil": bil,
                        "kva": kva_token(kva),
                        "efficiency_hundredths": hundredths(eff),
                    }
                )
        # Spot-lock the cells the finding depends on, against this parse.
        if index == 5:
            expect_cell(rows, index, "three", "", "300", "9927")
            expect_cell(rows, index, "three", "", "500", "9935")
        if index == 6:
            expect_cell(rows, index, "three", "", "300", "9942")
            expect_cell(rows, index, "three", "", "500", "9938")
    return rows


def expect_cell(rows, table, phase, bil, kva, hundredths_value) -> None:
    hits = [
        row
        for row in rows
        if row["table_index"] == str(table)
        and row["phase"] == phase
        and row["bil"] == bil
        and row["kva"] == kva
        and row["efficiency_hundredths"] == hundredths_value
    ]
    if len(hits) != 1:
        raise SystemExit(f"spot check failed for table {table} {phase} {kva} -> {hundredths_value}")


def parse_eia(path: Path) -> list[dict[str, str]]:
    with zipfile.ZipFile(path) as workbook:
        shared_root = ET.fromstring(workbook.read("xl/sharedStrings.xml"))
        shared = []
        for item in shared_root.findall("m:si", NS):
            shared.append(
                "".join(
                    node.text or ""
                    for node in item.iter("{http://schemas.openxmlformats.org/spreadsheetml/2006/main}t")
                )
            )
        sheet = ET.fromstring(workbook.read("xl/worksheets/sheet1.xml"))
    grid = []
    for row in sheet.findall("m:sheetData/m:row", NS):
        values = []
        for cell in row.findall("m:c", NS):
            node = cell.find("m:v", NS)
            if node is None or node.text is None:
                values.append("")
                continue
            if cell.get("t") == "s":
                values.append(shared[int(node.text)])
            else:
                values.append(node.text)
        grid.append(values)
    title = grid[0][0] if grid else ""
    if "Table 1.3" not in title or "2015 through 2025" not in title:
        raise SystemExit(f"unexpected EIA title: {title}")
    supply = {}
    disposition = {}
    mode = ""
    for values in grid:
        head = values[0] if values else ""
        if head.startswith("(From Chapter 3"):
            mode = "supply"
            continue
        if head.startswith("(From Chapter 2"):
            mode = "disposition"
            continue
        if head == "Year" or not re.fullmatch(r"20\d\d", head):
            continue
        numbers = values[1:8]
        if len(numbers) != 7 or any(not re.fullmatch(r"\d+", item) for item in numbers):
            raise SystemExit(f"non-integer EIA row {values}")
        target = supply if mode == "supply" else disposition
        target[head] = numbers
    if sorted(supply) != sorted(disposition) or list(supply) != [str(year) for year in range(2015, 2026)]:
        raise SystemExit(f"EIA years are not 2015-2025 once each: {sorted(supply)} {sorted(disposition)}")
    rows = []
    for year in range(2015, 2026):
        key = str(year)
        s_util, s_ipp, s_chp, s_com, s_ind, s_imp, s_total = supply[key]
        d_full, d_energy, d_facility, d_direct, d_exp, d_loss, d_total = disposition[key]
        if s_total != d_total:
            raise SystemExit(f"{year} supply {s_total} does not balance disposition {d_total}")
        rows.append(
            {
                "year": key,
                "electric_utilities_thousand_mwh": s_util,
                "ipp_non_chp_thousand_mwh": s_ipp,
                "ipp_chp_thousand_mwh": s_chp,
                "commercial_thousand_mwh": s_com,
                "industrial_thousand_mwh": s_ind,
                "total_imports_thousand_mwh": s_imp,
                "total_supply_thousand_mwh": s_total,
                "full_service_thousand_mwh": d_full,
                "energy_only_thousand_mwh": d_energy,
                "facility_direct_thousand_mwh": d_facility,
                "direct_use_thousand_mwh": d_direct,
                "total_exports_thousand_mwh": d_exp,
                "losses_unaccounted_thousand_mwh": d_loss,
                "total_disposition_thousand_mwh": d_total,
            }
        )
    if rows[-1]["losses_unaccounted_thousand_mwh"] != "221419":
        raise SystemExit("2025 losses cell is not the published 221419")
    if rows[-2]["losses_unaccounted_thousand_mwh"] != "212029":
        raise SystemExit("2024 losses cell is not the published 212029")
    return rows


def pdf_text(first: int, last: int) -> str:
    return subprocess.check_output(
        ["pdftotext", "-layout", "-f", str(first), "-l", str(last), str(DOE), "-"],
        text=True,
    )


def strip_volts(token: str) -> str:
    if not token.endswith("V"):
        raise ValueError(f"voltage marking has no V suffix: {token}")
    return token[:-1]


def parse_design_lines() -> list[dict[str, str]]:
    page = pdf_text(8, 8)
    right = []
    for line in page.splitlines():
        right.append(line[42:] if len(line) > 42 else "")
    blob = re.sub(r"\s+", " ", " ".join(right))
    pattern = re.compile(
        r"(\d+)\s*kVA,\s*65°C,\s*(single-phase|three-phase),\s*60Hz,\s*"
        r"([0-9A-Za-z/]+)\s*primary,\s*([0-9A-Za-z/]+)\s*secondary"
        r"(?:,\s*([A-Za-z ]*?)\s*tank)?,\s*(\d+)\s*kV\s*BIL",
        re.I,
    )
    found = list(pattern.finditer(blob))
    if len(found) != 5:
        raise SystemExit(f"expected 5 representative units on PDF page 8, found {len(found)}")
    expected_kva = ["50", "25", "500", "150", "1500"]
    rows = []
    for index, match in enumerate(found, 1):
        kva, phase, primary, secondary, tank, bil = match.groups()
        if kva != expected_kva[index - 1]:
            raise SystemExit(f"design line {index} kVA {kva} is not in the published order")
        rows.append(
            {
                "id": f"DOE-DL{index}",
                "kva": kva,
                "phase": "single" if phase.lower().startswith("single") else "three",
                "frequency_hz": "60",
                "primary_marking": strip_volts(primary),
                "secondary_marking": strip_volts(secondary),
                "bil_kv": bil,
                "tank": (tank or "").strip().lower(),
            }
        )
    return rows


def parse_levels() -> list[dict[str, str]]:
    text = pdf_text(1, 24)
    found = list(
        re.finditer(
            r"Summary Life-Cycle Cost Results for Design Line (\d+)[\s\S]{0,900}?Efficiency \(%\)\s+((?:[0-9]+\.[0-9]+\s*)+)",
            text,
        )
    )
    rows = []
    seen = []
    for match in found:
        design_id = match.group(1)
        values = re.findall(r"[0-9]+\.[0-9]+", match.group(2))
        seen.append((design_id, values))
        for level, value in enumerate(values, 1):
            rows.append(
                {
                    "id": f"DOE-DL{design_id}",
                    "level_index": str(level),
                    "efficiency_hundredths": hundredths(value),
                }
            )
    if [item[0] for item in seen] != ["1", "2", "3", "4", "5"]:
        raise SystemExit(f"design line headings out of order: {seen}")
    counts = [len(item[1]) for item in seen]
    if counts != [7, 8, 8, 8, 7]:
        raise SystemExit(f"unexpected efficiency-level counts: {counts}")
    if seen[2][1][0] != "99.50" or seen[2][1][1] != "99.48":
        raise SystemExit("design line 3 no longer starts 99.50, 99.48; refusing to guess")
    return rows


def parse_shipments() -> list[dict[str, str]]:
    page = pdf_text(23, 23)
    if "Table 1-A.7.1" not in page or "2009" not in page:
        raise SystemExit("shipment table anchor missing on PDF page 23")
    rows = []
    started = False
    for line in page.splitlines():
        if "Units Shipped" in line:
            started = True
            continue
        if not started:
            continue
        if "1-A-" in line:
            break
        if not line.strip():
            continue
        match = re.match(
            r"\s*((?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?|[–—-])\s+(\d[\d,]*|[–—-])\s+((?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?|[–—-])\s+(\d[\d,]*|[–—-])\s*$",
            line,
        )
        trailing = re.match(r"\s*[–—-]\s+((?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?)\s+(\d[\d,]*)\s*$", line)
        if match:
            single_kva, single_units, three_kva, three_units = match.groups()
            rows.extend(
                [
                    shipment_row("single", single_kva, single_units),
                    shipment_row("three", three_kva, three_units),
                ]
            )
            continue
        if trailing:
            rows.append(shipment_row("three", trailing.group(1), trailing.group(2)))
            continue
        raise SystemExit(f"unparsed shipment line: {line!r}")
    rows = [row for row in rows if row is not None]
    numeric = [row for row in rows if row["units"] != ""]
    single_25 = [row for row in numeric if row["phase"] == "single" and row["kva"] == "25"]
    three_300 = [row for row in numeric if row["phase"] == "three" and row["kva"] == "300"]
    three_500 = [row for row in numeric if row["phase"] == "three" and row["kva"] == "500"]
    if not single_25 or single_25[0]["units"] != "243583":
        raise SystemExit("25 kVA single-phase shipments are not the published 243,583")
    if not three_300 or three_300[0]["units"] != "7340":
        raise SystemExit("300 kVA three-phase shipments are not the published 7,340")
    if not three_500 or three_500[0]["units"] != "6650":
        raise SystemExit("500 kVA three-phase shipments are not the published 6,650")
    if len(rows) != 27 or len(numeric) != 24:
        raise SystemExit(f"shipment shape changed: rows {len(rows)} numeric {len(numeric)}")
    return rows


def shipment_row(phase: str, kva: str, units: str) -> dict[str, str] | None:
    dash = kva in {"–", "—", "-"}
    units_dash = units in {"–", "—", "-"}
    if dash and units_dash:
        return None
    if dash or units_dash and kva in {"–", "—", "-"}:
        return None
    return {
        "phase": phase,
        "kva": kva_token(kva.replace(",", "")) if kva not in {"–", "—", "-"} else "",
        "units": "" if units_dash else units.replace(",", ""),
    }


def write_csv(path: Path, rows: list[dict[str, str]], fields: list[str]) -> None:
    with path.open("w", newline="", encoding="utf-8") as handle:
        writer = csv.DictWriter(handle, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({key: row[key] for key in fields})


def build(target: Path) -> dict:
    check_pins()
    standards = parse_standards(ECFR.read_text(encoding="utf-8"))
    eia = parse_eia(EIA)
    design_lines = parse_design_lines()
    levels = parse_levels()
    shipments = parse_shipments()
    target.mkdir(parents=True, exist_ok=True)
    write_csv(
        target / "standards.csv",
        standards,
        [
            "table_index",
            "class",
            "scope",
            "effective_start",
            "effective_end",
            "load_percent",
            "phase",
            "bil",
            "kva",
            "efficiency_hundredths",
        ],
    )
    write_csv(
        target / "eia_disposition.csv",
        eia,
        [
            "year",
            "electric_utilities_thousand_mwh",
            "ipp_non_chp_thousand_mwh",
            "ipp_chp_thousand_mwh",
            "commercial_thousand_mwh",
            "industrial_thousand_mwh",
            "total_imports_thousand_mwh",
            "total_supply_thousand_mwh",
            "full_service_thousand_mwh",
            "energy_only_thousand_mwh",
            "facility_direct_thousand_mwh",
            "direct_use_thousand_mwh",
            "total_exports_thousand_mwh",
            "losses_unaccounted_thousand_mwh",
            "total_disposition_thousand_mwh",
        ],
    )
    write_csv(
        target / "design_lines.csv",
        design_lines,
        ["id", "kva", "phase", "frequency_hz", "primary_marking", "secondary_marking", "bil_kv", "tank"],
    )
    write_csv(target / "design_line_levels.csv", levels, ["id", "level_index", "efficiency_hundredths"])
    write_csv(target / "shipments.csv", shipments, ["phase", "kva", "units"])
    sources = []
    for key, pin in PINS.items():
        sources.append(
            {
                "id": key,
                "sha256": pin["sha256"],
                "bytes": pin["bytes"],
                "retrieved": pin["retrieved"],
                "url": pin["url"],
                "licence": pin["licence"],
                "title": pin["title"],
            }
        )
    write_csv(
        target / "sources.csv",
        sources,
        ["id", "sha256", "bytes", "retrieved", "url", "licence", "title"],
    )
    manifest = {
        "standard_rows": len(standards),
        "eia_rows": len(eia),
        "design_lines": len(design_lines),
        "design_line_levels": len(levels),
        "shipment_rows": len(shipments),
        "shipment_numeric_rows": sum(1 for row in shipments if row["units"]),
        "shipment_unreported_rows": sum(1 for row in shipments if row["units"] == ""),
    }
    (target / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest


def main() -> None:
    check_only = "--check" in sys.argv
    if check_only:
        with tempfile.TemporaryDirectory() as temporary:
            fresh = Path(temporary)
            manifest = build(fresh)
            for name in [
                "standards.csv",
                "eia_disposition.csv",
                "design_lines.csv",
                "design_line_levels.csv",
                "shipments.csv",
                "sources.csv",
                "manifest.json",
            ]:
                got = (fresh / name).read_bytes()
                have = (DATA / name).read_bytes()
                if got != have:
                    raise SystemExit(f"{name} does not match a fresh extraction")
        print(json.dumps({"check": "ok", **manifest}))
        return
    manifest = build(DATA)
    print(json.dumps(manifest))


if __name__ == "__main__":
    main()
