# Architecture and contracts

`scripts/fetch_data.py` converts the bounded, hash-pinned document into a strict CSV
shape. Browser and Rust reference readers validate row, identifier, unit and
cardinality limits. The browser exposes a versioned `repower-checklist.v1` JSON
export, not an HTTP write API; its internal evidence functions can be tested
without a DOM. The Rust CLI emits a narrower `repower-reference.v1` response.

The checked reference catalog is flat by design. If an offline asset store is
later built, normalize repeated data. No asset database is present in this release.

```mermaid
erDiagram
  REFERENCE ||--o{ MARKING : declares
  DOCUMENT ||--o{ MARKING : supports
  PROFILE ||--o{ REQUIREMENT : defines
  PACKET }o--|| PROFILE : compares_to
  PACKET }o--|| REFERENCE : reads
```

Use `(reference_id, document_id, field_key)` and
`(profile_id, version, field_key)` composite uniqueness to distinguish real
document conflicts from duplicate rows. Add a foreign key from every observed
marking to its document of origin. An additive migration can create those tables
without altering the published CSV contract. Required fields never default to zero.

Freshness in the experimental evidence function is a versioned 365-day demo
rule, not a regulation or certification. Missing, future-dated or unverified
documents never count as present, and public-design rows stay on hold even
if evidence metadata is passed by a caller.
