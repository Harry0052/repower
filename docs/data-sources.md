# Data sources

Source: U.S. Department of Energy, supplemental distribution-transformer technical
support material, [Table 1-A.3.1, printed page 1-A-5 / PDF page 8](https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf#page=8).

The federal technical document supplies public factual reference ratings.
RePower extracts only numerical reference facts in the DL1, DL2 and DL3 rows
plus the cited design-line identifiers. No manufacturer drawings, equipment
inventory, actual utility records, detailed operating data or real-world locations
are retained. No source material is reproduced verbatim beyond dataset facts.

Rebuild: `python3 scripts/fetch_data.py` or supply a local copy of the source PDF.
The extractor requires Poppler `pdftotext` already installed, checks the SHA-256
before lookup, and refuses to silently accept changed source bytes.

| Artifact | SHA-256 |
| --- | --- |
| DOE source PDF | `f59da31e7e41ae23acdb9974aca8daa8e3fcff4723b8916a0f1e8de39f3f8f53` |
| Reference CSV | `3d8ffab13a4c88a262d15cd6a1e507faa4fc1ed1d4066642b0f5656ece565fb7` |

The three rows are design examples, not evidence about three physical assets.
No simulated system or fake inventory is shipped. Unit tests create evidence
boundary mutations from the pinned as-of date solely to exercise the validator;
they are not observations or engineering calibration. No modeled accuracy is claimed.
