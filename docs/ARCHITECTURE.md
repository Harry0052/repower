# Architecture

`scripts/extract_sources.py` is the only component that reads the XML, the PDF, and the workbook. It writes seven text files under `data/`:

- `standards.csv`, one row per published efficiency cell
- `shipments.csv`
- `design_lines.csv` and `design_line_levels.csv`
- `eia_disposition.csv`
- `sources.csv` and `manifest.json`

`src/lib.rs` parses those CSVs with a quoted-field reader, rejects a bad header or a duplicate cell, and does the arithmetic. `src/main.rs` is the `repower` command: `catalog`, `check`, `tables`, and `screen`. The same library exports five numeric functions for WebAssembly. Those exports are the only place the `unsafe_code` lint is allowed, and only so the wasm ABI can be named. The function bodies do not use `unsafe`.

`dist/catalog.json` is the catalog command's output. `dist/repower.wasm` is the release build for `wasm32-unknown-unknown`. `dist/app.mjs` draws the page from the catalog and calls the module for a manufacture date, a kVA, and an optional declared efficiency. `dist/format.mjs` filters catalog rows and formats ratios. It does not decide whether a declaration meets the floor. `tests/engine.test.mjs` checks that the filter and the module agree.

```mermaid
erDiagram
  STANDARD ||--o{ SCREEN : "floor for a manufacture date"
  SHIPMENT ||--o{ FINDING : "joins on phase and kVA"
  DESIGN_LINE ||--|{ LEVEL : "has modeled levels"
  EIA_YEAR ||--|| RATE : "losses over grid-bound supply"
```

There is no account, no upload, and no network call from the page except the same-origin catalog and module. A kVA between two published rows uses the linear interpolation 10 CFR 431.196 specifies. A kVA outside the table returns an out-of-range code.

The review date hard-coded as `REVIEW_DATE` is 2026-12-04. It selects which codified floor a unit manufactured on that date would be judged against. It is not a measurement date.
