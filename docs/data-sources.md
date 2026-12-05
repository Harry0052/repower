# Data sources

No row in this repository was typed in by hand. `scripts/extract_sources.py` reads the three pinned files below and writes the CSVs. It exits if a hash, a title, a spot-checked cell, or a row count moves. The Rust engine then refuses a CSV whose header or grammar is wrong.

| id | Rows the engine keeps | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| ecfr | 380 efficiency cells | 52,834 | `a81c36b25e66fe6aba10dd973139ba2e7ad606d73017504855b7062df4baa5af` |
| doe | 5 design lines, 38 modeled levels, 27 shipment rows (24 with a count, 3 unreported) | 449,069 | `f59da31e7e41ae23acdb9974aca8daa8e3fcff4723b8916a0f1e8de39f3f8f53` |
| eia | 11 year rows, 2015–2025 | 13,553 | `4fc40d70058d842c9b3c91232898c772bee2b55d7d84d9fc2f5ce58f124ef198` |

## eCFR, 10 CFR 431.196

- File: `data/raw/ecfr-10cfr-431.196-2025-12-01.xml`
- URL: https://www.ecfr.gov/api/versioner/v1/full/2025-12-01/title-10.xml?part=431&section=431.196
- Version date requested: 2025-12-01
- Citation: 10 CFR 431.196, Energy conservation standards and their effective dates
- Licence: U.S. government work, public domain, 17 USC 105
- What was kept: all ten efficiency tables. That is low-voltage dry-type (manufacture from 2007, 2016, and 2029), liquid-immersed (2010, 2016, and the 2029 split between ordinary and submersible units), and medium-voltage dry-type (2010, 2016, and 2029, including the three BIL bands). Empty BIL cells are omitted rather than filled. One-decimal efficiencies such as 97.7 are stored as 97.70 hundredths of a percent, which is the same value.
- Counts by class: 110 liquid-immersed, 60 low-voltage dry-type, 210 medium-voltage dry-type.

The load fraction is the one printed on the table or in the sentence that follows it: 35 percent for low-voltage dry-type, 50 percent otherwise.

## DOE supplemental, 29 May 2012

- File: `data/raw/doe-dt-nopm-tsd-2012.pdf`
- URL: https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf
- Title, from the PDF properties: Energy Conservation Standard for Distribution Transformers: Summary of Supplemental Post-Notice of Proposed Rulemaking Analysis for Distribution Transformers. Issued 29 May 2012. 24 pages.
- Licence: U.S. government work, public domain, 17 USC 105
- What was kept:
  - Table 1-A.3.1's five representative-unit specifications (design lines 1–5), from PDF page 8.
  - The efficiency row of each "Summary Life-Cycle Cost Results for Design Line N" table (38 levels).
  - Table 1-A.7.1, estimated shipments of liquid-immersed medium-voltage transformers in 2009. The PDF says this reproduces Table 9.3.2 of the NOPR technical support document. An en dash in that table is stored as an unreported cell, not as zero.

This is the same PDF the previous release pinned. That release kept three single-phase nameplates from page 8. This release keeps every representative unit on that page, the modeled efficiency levels, and the shipment table.

The regulations.gov docket EERE-2019-BT-STD-0018 hosts later engineering-analysis workbooks. A request for the 2021 preliminary TSD from this environment returned HTTP 403, so those workbooks are not in the repository and no number from them is shown.

The kVA *ranges* printed beside the representative units were not machine-extracted. On that page the columns collide with the prose, and the prose also describes a wider span than the table. Publishing a parsed range would have been a guess. The representative-unit kVA, voltages, and BIL were extracted and are checked against the strings on the page.

## EIA Table 1.3

- File: `data/raw/eia-epa-01-03.xlsx`
- URL: https://www.eia.gov/electricity/annual/xls/epa_01_03.xlsx
- Title inside the workbook: Table 1.3. Supply and Disposition of Electricity, 2015 through 2025
- Retrieved for this release: 2026-12-04
- Licence: U.S. government work, public domain. EIA asks users to acknowledge the agency and the publication date. See https://www.eia.gov/about/copyrights_reuse.php
- Unit: thousand megawatthours, as printed. The extractor does not rescale.
- Check: for each of the 11 years, total supply equals total disposition. The 2025 losses-and-unaccounted-for cell is 221,419. The 2024 cell is 212,029.

The loss rate on the page is losses and unaccounted for, divided by total disposition minus direct use. That is the method in EIA's FAQ "How much electricity is lost in electricity transmission and distribution in the United States?" Direct use never goes on the grid, so it is not part of the denominator.

## What is not in the data

There is no utility inventory, no nameplate photograph, and no simulated fleet. Tests do not invent extra transformers. A kVA that falls between two published rows is interpolated because 10 CFR 431.196 says to do that, and a kVA outside the table is rejected because the section does not say to extrapolate.
