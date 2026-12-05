# Changelog

## 0.2.0

- Replaced the three-row nameplate viewer with the full 10 CFR 431.196 tables: 380 efficiency cells across liquid-immersed, low-voltage dry-type, and medium-voltage dry-type floors, including the 23 April 2029 amendments and the submersible split.
- Extracted all five DOE representative units from the 29 May 2012 supplemental, the 38 modeled efficiency levels, and the 2009 shipment table (27 rows, 24 with a count).
- Added EIA Electric Power Annual Table 1.3 for 2015–2025, with the agency's loss-rate method and an explicit statement that the line is not a transformer measurement.
- Made the Rust library the engine. The command line writes the catalog, and the page calls the same library compiled to WebAssembly. CI builds and tests both.
- Recorded the largest backward step in the 2029 floors: liquid-immersed three-phase, 500 kVA at 99.38% against 300 kVA at 99.42%, with the 2009 shipment counts beside it.
- Added validation, contribution, and security docs, issue and pull-request templates, Dependabot, pre-commit, and a GitHub Pages workflow.

## 0.1.0

- Added a public DOE reference viewer with independent mismatch and missing-document checks.
- Added provenance, CSV and JSON exports, and a reproducible data extractor.
- Added Rust reference CLI source for local verification. That CLI was not what the page ran.
