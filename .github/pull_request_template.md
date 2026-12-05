## What changed

## Data

- Sources touched, with licence and row counts:
- Does `docs/validation.md` still match the engine?

## Checks

- [ ] `python3 scripts/extract_sources.py --check`
- [ ] `cargo test --offline`
- [ ] `cargo run --offline -- check dist/catalog.json`
- [ ] `node --test tests/engine.test.mjs`
- [ ] The page was opened from a local server, including a narrow viewport

## Not a certification

This tool still does not approve equipment for installation or energization.
