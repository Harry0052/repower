# RePower

[![Open the live demo](https://img.shields.io/badge/Open%20live%20demo-0f5c56)](https://harry0052.github.io/repower/)
[![CI](https://github.com/Harry0052/repower/actions/workflows/ci.yml/badge.svg)](https://github.com/Harry0052/repower/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**Live demo:** https://harry0052.github.io/repower/
Earlier deployment, kept as a secondary link: https://repower.harrymalhi.chatgpt.site/

RePower is a **Rust** screen for U.S. distribution-transformer efficiency floors. It reads the full codified tables in 10 CFR 431.196 (380 efficiency cells), the five representative units and the 2009 shipment table in DOE's 29 May 2012 supplemental, and eleven years of EIA Electric Power Annual Table 1.3. The command-line tool and the page's WebAssembly module are the same library. The page does not recompute a floor.

On the liquid-immersed three-phase floor for units manufactured on or after 23 April 2029, 500 kVA is required to be less efficient than 300 kVA: **99.38%** versus **99.42%** at 50 percent load. That 0.04 percentage-point drop is the largest backward step in the codified 2029 floors. DOE's 2009 shipment table lists **6,650** units at 500 kVA and **7,340** at 300 kVA. A unit manufactured on 4 December 2026 is still on the earlier floor, where 500 kVA (99.35%) must be more efficient than 300 kVA (99.27%).

![RePower showing the 300 kVA and 500 kVA floors crossing](docs/demo-desktop.png)

## What it will and will not say

A declared efficiency either meets the published floor, falls below it, or sits outside the table. Meeting the floor is not a certification, a test report, or permission to install or energize anything. EIA's "losses and unaccounted for" line is not a transformer measurement: the agency defines it as transmission and distribution losses plus unaccounted volumes and balancing discrepancies. For 2025 that rate, using EIA's own method, is 5.127 percent. The low in this file is 4.675 percent in 2023.

## Architecture

```mermaid
flowchart LR
  ECFR["eCFR 10 CFR 431.196"] --> EX["scripts/extract_sources.py"]
  DOE["DOE supplemental PDF, 29 May 2012"] --> EX
  EIA["EIA Table 1.3 workbook"] --> EX
  EX --> CSV["Strict CSVs and row counts"]
  CSV --> RUST["Rust engine"]
  RUST --> CAT["dist/catalog.json"]
  RUST --> WASM["dist/repower.wasm"]
  CAT --> PAGE["Static page"]
  WASM --> PAGE
```

The Python script only unpacks the pinned files. Every comparison, the allowed-loss figure, and the sentence on the first screen are produced by the Rust engine. CI builds that engine, checks the catalog against a fresh run, and runs the page tests against the WebAssembly module.

Language: Rust 2021 edition, no crates.io dependencies. The static page is HTML, CSS, and a small module that calls the engine.

## Run locally

```bash
cargo run --offline -- catalog dist/catalog.json
cargo build --offline --lib --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/repower.wasm dist/repower.wasm
python3 -m http.server 8080 --directory dist
```

Open http://127.0.0.1:8080/. The page uses relative URLs so it also works at the GitHub Pages base path `/repower/`.

Screen one rating from the terminal:

```bash
cargo run --offline -- screen --class liquid --phase 3 --kva 500 --as-of 2029-04-23 --efficiency 99.40
```

## Verify

```bash
python3 scripts/extract_sources.py --check   # needs poppler-utils
cargo test --offline
cargo run --offline -- check dist/catalog.json
node --test tests/engine.test.mjs
```

`scripts/fetch_sources.py` re-downloads the three public files and refuses to continue if a hash moves.

## Data, in one line

380 codified cells (110 liquid-immersed, 60 low-voltage dry-type, 210 medium-voltage dry-type), 5 DOE representative units, 38 modeled efficiency levels, 27 shipment rows of which 24 have a unit count, and 11 EIA years. Licences, hashes, and the retrieval dates are in [docs/data-sources.md](docs/data-sources.md). The checks that lock those numbers are in [docs/validation.md](docs/validation.md).

[Architecture](docs/ARCHITECTURE.md) · [Threat model](docs/THREAT_MODEL.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [MIT license](LICENSE)
