# Validation

These checks are what the tests actually run against the pinned files. They are not a laboratory measurement of a transformer, and they are not a claim that a utility's stock matches the 2009 shipment table.

## Counts

| Table | Rows |
| --- | ---: |
| 10 CFR 431.196 efficiency cells | 380 |
| of which liquid-immersed | 110 |
| of which low-voltage dry-type | 60 |
| of which medium-voltage dry-type | 210 |
| DOE representative units | 5 |
| DOE modeled efficiency levels | 38 |
| DOE 2009 shipment rows | 27 |
| of which have a unit count | 24 |
| of which are an unreported dash | 3 |
| EIA Table 1.3 years | 11 |

`cargo test` locks 380, 5, 38, 27, 24, and 11. `python3 scripts/extract_sources.py --check` rebuilds the CSVs from the pinned XML, PDF, and workbook and diffs them.

## Spot cells, read from the eCFR XML

Liquid-immersed, three-phase, 50 percent load:

| Manufacture window | 300 kVA | 500 kVA |
| --- | ---: | ---: |
| 1 Jan 2016 through 22 Apr 2029, table 5 | 99.27% | 99.35% |
| on or after 23 Apr 2029, not submersible, table 6 | 99.42% | 99.38% |

The engine's finding is the largest efficiency drop between adjacent published kVA values inside any table whose effective date is 23 April 2029. The winner is the 0.04 percentage-point drop from 300 kVA to 500 kVA above. The next drops in those tables are 0.03 points or smaller. The test locks the winner, both efficiencies, and the shipment counts joined from DOE table 1-A.7.1 (7,340 and 6,650).

Table 7, the submersible floor from 23 April 2029, is cell-for-cell the same as table 5, the 2016 liquid-immersed floor. The test asserts that equality. Submersible units are not given the tighter 2029 numbers.

## Allowed loss is an identity, not a model

At the statutory per-unit load P, with efficiency E expressed as a fraction:

`output watts = P × kVA × 1000`
`loss watts = output watts × (1 − E) / E`

The engine does this in integers and rounds half up to the nearest milliwatt. The largest rounding error is 0.0005 W. For the 500 kVA, 99.38 percent, 50 percent-load cell the result is 1559.670 W. For 300 kVA at 99.42 percent it is 875.075 W. The test locks both. Every one of the 380 cells produces a positive loss.

A declared efficiency meets the floor when it is greater than or equal to the exact interpolated ratio, not the rounded display. Between the 10 kVA floor (98.77%) and the 15 kVA floor (98.88%) in the 2029 single-phase liquid table, 12 kVA interpolates to 49407/5 hundredths of a percent, shown as 98.8140%. 98.8140% meets. 98.8139% does not. The page's WebAssembly module and the Rust tests use that same ratio.

kVA values below the first published row or above the last are rejected. The regulation describes interpolation between the rows immediately above and below, not extrapolation.

## EIA

All 11 years have total supply equal to total disposition. The loss rate, in thousandths of a percent and rounded half up, is 4.675 in 2023 (the minimum in this file) and 5.127 in 2025. The denominator is disposition minus direct use.

## DOE design lines

The five representative units come out in the order 50, 25, 500, 150, and 1500 kVA, with the primary and secondary markings printed on page 8. Design line 1's primary marking is 14400 and its secondary is 240/120. The life-cycle efficiency rows contain 7, 8, 8, 8, and 7 levels. The only place a later level is less efficient than the one before it is design line 3, 99.50% then 99.48%. That step is labeled on the page as a 2012 modeled level, not as a CFR floor.

Counted single-phase shipments in the 2009 table sum to 683,726. The 25 kVA row is 243,583 of them, 35.626 percent, and it is the largest row.

## Page parity

`node --test` loads `dist/repower.wasm` and checks:

- the module reports 380 standard rows
- every published kVA in the 2029 three-phase liquid series matches the module's floor and allowed loss
- the 4 December 2026 floor at 500 kVA three-phase is 99.35%
- 99.40% meets the 2029 500 kVA floor and 99.3799% does not
- the 12 kVA interpolation and the two out-of-range rejections
- CSV formula cells are quoted and prefixed

## What this does not validate

- No transformer was metered.
- The 2009 shipment table is not a current census.
- The national loss rate is not an estimate of energy lost inside distribution transformers.
- kVA ranges in the 2012 equipment-class table were not extracted, because the column layout is ambiguous. See [data-sources.md](data-sources.md).
- Later DOE engineering workbooks on regulations.gov were not retrieved (HTTP 403) and are not validated here.
