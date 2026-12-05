# Contributing

RePower is a standards screen. A change that adds a transformer, a shipment, or an efficiency which is not in the pinned sources will be rejected.

## Setup

- Rust 1.83, with the `wasm32-unknown-unknown` target
- Node.js 22
- Python 3
- Poppler `pdftotext`, only if you re-extract the DOE PDF

```bash
python3 scripts/extract_sources.py --check
cargo test --offline
cargo run --offline -- check dist/catalog.json
node --test tests/engine.test.mjs
```

Optional: `pre-commit install`. The hooks re-check the CSVs and run the Node tests.

## Data changes

1. Prefer `python3 scripts/fetch_sources.py` so a moved upstream file stops you before you parse it.
2. If a pin must change, update the hash in `scripts/extract_sources.py`, `scripts/fetch_sources.py`, and `docs/data-sources.md` in the same change, and say why.
3. Rebuild the catalog with `cargo run --offline -- catalog dist/catalog.json` and the wasm module, and commit both.
4. Update `docs/validation.md` if a locked number moves. Do not leave the README quoting a sentence the engine no longer produces. The Node test fails when the README drops the finding.

## Engine changes

Keep the loss figure an integer rearrangement of the published efficiency. Do not add a thermal model, a loading assumption, or an extrapolated kVA. The page copy should keep saying that a match is not a certification.

Conventional commits (`feat`, `fix`, `docs`, `test`, `chore`). Do not commit `target/`.
