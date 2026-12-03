# RePower

[![Open the live demo](https://img.shields.io/badge/Open%20live%20demo-087B63)](https://repower.harrymalhi.chatgpt.site/)

RePower compares published transformer markings and identifies missing evidence.
The demo uses the three single-phase, liquid-immersed reference designs in a U.S.
Department of Energy publication, not a real utility inventory.

## Run locally

```bash
python3 -m http.server 8080 --bind 127.0.0.1 --directory dist
```

Open http://127.0.0.1:8080/. Select different design references, compare the recorded
markings, and download the CSV or JSON review packet. Enter `14.4` with the `kV` unit
to compare an alternate representation of the published 14,400 V primary marking.
No browser inputs are sent to the host.

## Verify or rebuild

- Browser engine: `node --experimental-test-coverage --test tests/*.test.mjs`.
- Rebuild the source table: `python3 scripts/fetch_data.py` (Python and Poppler).
- Rust CLI source: `cargo test --offline` and `cargo run --offline -- DOE-DL1 DOE-DL3`.
  Cargo/Rust were not present in the publication workspace. The Rust reference
  CLI is supplied for local verification; the live demo runs the tested JS engine.

## Scope

This is document screening, not operating or installation guidance. RePower
does not evaluate actual condition, site compatibility, safety, compliance,
equipment loading or engineering approval. A match in public reference records
never advances the demo beyond **Hold: asset evidence needed**. The workflow
never labels a physical asset safe or ready to install.

## Design

```mermaid
flowchart LR
  DOE[Pinned public DOE PDF] --> E[SHA-256 and bounded extraction]
  E --> C[Reference CSV]
  C --> R[Rust reference CLI]
  C --> W[Browser screening rules]
  W --> D[Provenance, gaps, and CSV or JSON packet]
```

[Sources and extraction](docs/data-sources.md) · [Architecture and schema](docs/ARCHITECTURE.md) ·
[Foundation choices](docs/foundation.md) · [Threat model](docs/THREAT_MODEL.md) · [MIT license](LICENSE)

## Contributing

Keep changes offline and dependency-light. Use test-derived cases, name source
citations, preserve bounds, and do not include private production records or
instructions for energized equipment. The next milestone is independent Rust
build validation and parity tests against the browser reference cases.
