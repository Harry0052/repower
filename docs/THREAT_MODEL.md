# Threat model

| STRIDE | Scope and control |
| --- | --- |
| Spoofing | Public design reference is never treated as asset evidence. |
| Tampering | Source PDF is SHA-256 pinned before parsing; CSV fixture hash is tested. |
| Repudiation | The exported result records date, schema version, reference and source. |
| Information disclosure | No uploads, remote logging, account, private asset input, or serial numbers. |
| Denial of service | Table and row size caps, strict value grammars and bounded parsing. |
| Elevation of privilege | No write API, runtime privileges, HTML injection sink, or unsafe Rust. |

Browser strings are inserted with textContent, not parsed as markup.
CSV cells are quoted; leading formula triggers are apostrophe-escaped.
The project does not store private documents or make an engineering decision.
