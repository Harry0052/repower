import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { formatFloor, packetCsv, seriesFor, wattsFromMilli } from "../dist/format.mjs";

const catalog = JSON.parse(readFileSync(new URL("../dist/catalog.json", import.meta.url), "utf8"));
const wasmBytes = readFileSync(new URL("../dist/repower.wasm", import.meta.url));
const { instance } = await WebAssembly.instantiate(wasmBytes);
const engine = instance.exports;

function milli(kva) {
  const [whole, frac = ""] = String(kva).split(".");
  return Number(whole) * 1000 + Number(frac.padEnd(3, "0"));
}

test("catalog carries the pinned public counts and the 2029 reversal", () => {
  assert.equal(catalog.schema, "repower-catalog.v2");
  assert.equal(catalog.counts.standard_rows, 380);
  assert.equal(catalog.counts.eia_rows, 11);
  assert.equal(catalog.counts.design_lines, 5);
  assert.equal(catalog.counts.design_line_levels, 38);
  assert.equal(catalog.counts.shipment_rows, 27);
  assert.equal(catalog.counts.shipment_numeric_rows, 24);
  assert.equal(catalog.finding.larger_kva, "500");
  assert.equal(catalog.finding.smaller_kva, "300");
  assert.equal(catalog.finding.larger_efficiency, "99.38");
  assert.equal(catalog.finding.smaller_efficiency, "99.42");
  assert.equal(catalog.finding.in_force_larger_efficiency, "99.35");
  assert.equal(catalog.finding.in_force_smaller_efficiency, "99.27");
  assert.equal(catalog.finding.larger_shipments_2009, 6650);
  assert.equal(catalog.finding.smaller_shipments_2009, 7340);
  assert.equal(catalog.finding.plurality_kva, "25");
  assert.equal(catalog.finding.plurality_units, 243583);
  assert.equal(catalog.finding.eia_latest_rate_percent, "5.127");
  assert.equal(catalog.finding.eia_low_year, 2023);
  assert.equal(catalog.finding.design_line_dip.id, "DOE-DL3");
  assert.match(catalog.finding.headline, /99\.38%/);
  assert.match(catalog.finding.headline, /6,650/);
  const balanced = catalog.eia.every((row) => row.total_disposition_thousand_mwh > row.direct_use_thousand_mwh);
  assert.equal(balanced, true);
});

test("the page filter agrees with the wasm engine on published rows", () => {
  assert.equal(Number(engine.standard_rows()), 380);
  const series = seriesFor(catalog.standards, {
    className: "liquid-immersed",
    phase: "three",
    submersible: false,
    bil: null,
    ymd: 20290423,
  });
  assert.equal(new Set(series.map((row) => row.kva)).size, series.length);
  assert.ok(series.length >= 14);
  for (const row of series) {
    const kva = milli(row.kva);
    const num = engine.floor_num(2, 0, 3, 0, 20290423, kva);
    const den = engine.floor_den(2, 0, 3, 0, 20290423, kva);
    assert.equal(den, 1n);
    assert.equal(formatFloor(num, den), row.efficiency);
    assert.equal(wattsFromMilli(engine.loss_milliwatts_export(2, 0, 3, 0, 20290423, kva)), row.allowed_loss_watts);
  }
  assert.equal(formatFloor(engine.floor_num(2, 0, 3, 0, 20261204, milli("500")), 1n), "99.35");
  assert.equal(engine.compare_declared(2, 0, 3, 0, 20290423, milli("500"), 994000), 1);
  assert.equal(engine.compare_declared(2, 0, 3, 0, 20290423, milli("500"), 993799), 0);
});

test("interpolation uses the exact ratio and does not extrapolate", () => {
  const num = engine.floor_num(2, 0, 1, 0, 20290423, 12000);
  const den = engine.floor_den(2, 0, 1, 0, 20290423, 12000);
  assert.equal(num, 49407n);
  assert.equal(den, 5n);
  assert.equal(formatFloor(num, den), "98.8140");
  assert.equal(engine.compare_declared(2, 0, 1, 0, 20290423, 12000, 988140), 1);
  assert.equal(engine.compare_declared(2, 0, 1, 0, 20290423, 12000, 988139), 0);
  assert.ok(engine.floor_den(2, 0, 3, 0, 20290423, 9000) < 0n);
  assert.ok(engine.floor_den(2, 0, 3, 0, 20290423, 5001000) < 0n);
});

test("csv export neutralises formula cells", () => {
  const csv = packetCsv([["field", "value"], ["note", '=HYPERLINK("x")']]);
  assert.match(csv, /"'=HYPERLINK\(""x""\)"/);
  assert.equal(csv.includes(',"=HYPERLINK'), false);
});

test("the readme quotes the catalog finding", () => {
  const readme = readFileSync(new URL("../README.md", import.meta.url), "utf8");
  assert.match(readme, /99\.38%/);
  assert.match(readme, /99\.42%/);
  assert.match(readme, /6,650/);
  assert.match(readme, /380/);
  assert.match(readme, /https:\/\/harry0052\.github\.io\/repower\//);
  assert.match(readme, /Rust/);
});
