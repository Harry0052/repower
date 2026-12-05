# Foundation

The engine has no crates.io dependencies. The tables are small, the grammar is fixed, and a parser we can read matters more than a general CSV crate. Clap, serde, and the Rust CSV crate remain reasonable if the command grows; they are not linked today.

The page runs the Rust library compiled to `wasm32-unknown-unknown`, not a second implementation of the floor. A few display helpers live in `dist/format.mjs` and are checked against the module. Node's built-in test runner is enough for that check.

Python is used only to unpack the XML, the xlsx workbook, and the PDF. Poppler's `pdftotext` is a build tool for that unpack. It is not shipped. Re-running the unpack is optional for a reader who trusts the committed CSVs; CI runs it anyway.

OpenDSS, pandapower, and feeder models stay out. This project does not estimate loading, siting, or replacement. The 2012 life-cycle costs in the PDF are not copied into the catalog, because those tables are wide and a shifted column would invent a dollar figure. The efficiency row above them is regular and is kept, labeled as a modeled level.
