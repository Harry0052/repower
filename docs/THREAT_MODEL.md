# Threat model

RePower publishes public federal and statistical tables and compares a number the reader types with those tables. It does not certify equipment.

| STRIDE | What applies here |
| --- | --- |
| Spoofing | A published floor is never presented as a test report or an approval. The decision string is `meets_published_floor`, `below_published_floor`, or an out-of-range code. |
| Tampering | Each raw file has a pinned SHA-256. The extractor diffs a fresh parse against the committed CSVs. CI rebuilds the catalog and fails if it differs. |
| Repudiation | The catalog records the schema, the source URL, the hash, and the review date. A downloaded screen packet repeats the decision and the source URL. |
| Information disclosure | Nothing is uploaded. The page has no account and no analytics. Do not put a private nameplate or a utility inventory into an issue. |
| Denial of service | CSV size and row count are capped. Integers and dates have grammars. The wasm calls are pure functions over the compiled-in tables. |
| Elevation of privilege | There is no write API and no privileged operation. The wasm exports take integers and return integers. |

Browser text is assigned with `textContent`. CSV cells are quoted, and a cell that could start a spreadsheet formula is prefixed with an apostrophe.
