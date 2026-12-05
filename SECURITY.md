# Security

RePower has no accounts, no secrets, and no server-side component. The page reads two same-origin files, `catalog.json` and `repower.wasm`.

## Reporting

Open a private GitHub security advisory on this repository. Please do not file a public issue for a vulnerability, and do not include private utility records or credentials in the report.

## What a bug here can and cannot do

A bug can show the wrong floor for a kVA the reader typed. That is serious, and the tests lock the published cells for that reason. It still cannot operate equipment. The project does not accept uploads and does not store what you type beyond your own downloaded CSV or JSON.

## Supported versions

Security fixes go into `main`. The 0.1 line, which screened three design-line nameplates in JavaScript, is not maintained.
