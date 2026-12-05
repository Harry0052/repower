import { CLASS_CODES, CLASS_NAMES, compactDate, formatFloor, packetCsv, seriesFor, wattsFromMilli } from "./format.mjs";

const $ = (id) => document.getElementById(id);
const text = (parent, tag, value, cls) => {
  const node = document.createElement(tag);
  node.textContent = value == null ? "" : String(value);
  if (cls) node.className = cls;
  parent.append(node);
  return node;
};

const catalog = await fetch(new URL("./catalog.json", import.meta.url)).then((response) => {
  if (!response.ok) throw new Error("Catalog unavailable.");
  return response.json();
});

let engine = null;
try {
  const bytes = await fetch(new URL("./repower.wasm", import.meta.url)).then((response) => {
    if (!response.ok) throw new Error("Engine module unavailable.");
    return response.arrayBuffer();
  });
  const { instance } = await WebAssembly.instantiate(bytes);
  engine = instance.exports;
  if (Number(engine.standard_rows()) !== catalog.counts.standard_rows) {
    throw new Error("The engine row count does not match the catalog.");
  }
} catch (error) {
  $("message").textContent = `${error.message} The tables below are still the catalog the engine wrote.`;
}

renderHero();
renderShipments();
renderEia();
renderLines();
renderSources();
wireForm();
renderScreen();

function renderHero() {
  const finding = catalog.finding;
  $("pair").replaceChildren();
  for (const side of [
    ["smaller", finding.smaller_kva, finding.smaller_efficiency, finding.in_force_smaller_efficiency],
    ["larger", finding.larger_kva, finding.larger_efficiency, finding.in_force_larger_efficiency],
  ]) {
    const card = text($("pair"), "article", "");
    text(card, "p", `${side[1]} kVA`, "kva");
    text(card, "p", `${side[2]}%`, "eff");
    text(card, "p", `On or after 23 Apr 2029. In force 4 Dec 2026: ${side[3]}%`, "when");
  }
  $("title").textContent = `${finding.larger_kva} kVA is allowed to be less efficient than ${finding.smaller_kva} kVA.`;
  $("finding").textContent = finding.headline;
  $("slope").replaceChildren(slopeChart(finding));
  const stats = $("stats");
  stats.replaceChildren();
  for (const item of [
    `${catalog.counts.standard_rows} codified efficiency cells`,
    `${finding.plurality_units.toLocaleString("en-US")} shipments at ${finding.plurality_kva} kVA in 2009`,
    `EIA loss rate ${finding.eia_latest_rate_percent}% in ${finding.eia_latest_year}`,
  ]) text(stats, "li", item);
}

function slopeChart(finding) {
  const points = [
    [finding.in_force_smaller_efficiency, finding.smaller_efficiency, finding.smaller_kva, "#0f5c56"],
    [finding.in_force_larger_efficiency, finding.larger_efficiency, finding.larger_kva, "#8d3d16"],
  ].map(([left, right, kva, color]) => ({ left: Number(left), right: Number(right), kva, color }));
  const values = points.flatMap((point) => [point.left, point.right]);
  const min = Math.min(...values) - 0.04;
  const max = Math.max(...values) + 0.04;
  const y = (value) => 36 + (1 - (value - min) / (max - min)) * 150;
  const xLeft = 188;
  const xRight = 470;
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 700 230");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-labelledby", "slope-title slope-desc");
  const title = document.createElementNS(svg.namespaceURI, "title");
  title.id = "slope-title";
  title.textContent = "The 300 kVA and 500 kVA floors cross between 2026 and 2029";
  const desc = document.createElementNS(svg.namespaceURI, "desc");
  desc.id = "slope-desc";
  desc.textContent = $("finding").textContent;
  svg.append(title, desc);
  const axis = (x, label) => {
    const line = document.createElementNS(svg.namespaceURI, "line");
    line.setAttribute("x1", x); line.setAttribute("x2", x); line.setAttribute("y1", "28"); line.setAttribute("y2", "190");
    line.setAttribute("stroke", "#e3d9cc");
    const caption = document.createElementNS(svg.namespaceURI, "text");
    caption.setAttribute("x", x); caption.setAttribute("y", "214"); caption.setAttribute("text-anchor", "middle");
    caption.setAttribute("fill", "#3e4c59"); caption.setAttribute("font-size", "14");
    caption.textContent = label;
    svg.append(line, caption);
  };
  axis(xLeft, "4 Dec 2026");
  axis(xRight, "23 Apr 2029");
  for (const point of points) {
    const path = document.createElementNS(svg.namespaceURI, "line");
    path.setAttribute("x1", String(xLeft)); path.setAttribute("y1", y(point.left).toFixed(1));
    path.setAttribute("x2", String(xRight)); path.setAttribute("y2", y(point.right).toFixed(1));
    path.setAttribute("stroke", point.color); path.setAttribute("stroke-width", "3");
    svg.append(path);
    for (const [x, value] of [[xLeft, point.left], [xRight, point.right]]) {
      const dot = document.createElementNS(svg.namespaceURI, "circle");
      dot.setAttribute("cx", x); dot.setAttribute("cy", y(value).toFixed(1)); dot.setAttribute("r", "5");
      dot.setAttribute("fill", point.color);
      const label = document.createElementNS(svg.namespaceURI, "text");
      const onLeft = x === xLeft;
      label.setAttribute("x", String(x + (onLeft ? -14 : 14)));
      label.setAttribute("y", (y(value) - 10).toFixed(1));
      label.setAttribute("text-anchor", onLeft ? "end" : "start");
      label.setAttribute("fill", point.color); label.setAttribute("font-size", "14"); label.setAttribute("font-weight", "700");
      label.textContent = `${point.kva} kVA · ${value.toFixed(2)}%`;
      svg.append(dot, label);
    }
  }
  return svg;
}

function query() {
  const classKey = $("class").value;
  const ymd = compactDate($("asof").value);
  const bil = classKey === "mv-dry" ? $("bil").value : null;
  return {
    classKey,
    className: CLASS_NAMES[classKey],
    classCode: CLASS_CODES[classKey],
    phase: $("phase").value === "1" ? "single" : "three",
    phaseCode: Number($("phase").value),
    submersible: $("submersible").checked && classKey === "liquid",
    bil,
    bilCode: bil ? Number(bil) : 0,
    ymd,
    kva: $("kva").value.trim(),
    efficiency: $("efficiency").value.trim(),
  };
}

function wireForm() {
  $("class").addEventListener("change", () => {
    $("bil-wrap").hidden = $("class").value !== "mv-dry";
    $("submersible").disabled = $("class").value !== "liquid";
    if ($("class").value !== "liquid") $("submersible").checked = false;
    renderScreen();
  });
  for (const id of ["phase", "bil", "submersible", "asof", "kva", "efficiency"]) {
    $(id).addEventListener("input", renderScreen);
    $(id).addEventListener("change", renderScreen);
  }
  $("form").addEventListener("submit", (event) => { event.preventDefault(); renderScreen(); });
  $("preset-future").addEventListener("click", () => { $("asof").value = "2029-04-23"; renderScreen(); });
  $("preset-today").addEventListener("click", () => { $("asof").value = "2026-12-04"; renderScreen(); });
  $("csv").addEventListener("click", () => download("repower-screen.csv", $("csv").dataset.payload, "text/csv"));
  $("json").addEventListener("click", () => download("repower-screen.json", $("json").dataset.payload, "application/json"));
}

function renderScreen() {
  const ask = query();
  const series = Number.isFinite(ask.ymd)
    ? seriesFor(catalog.standards, { className: ask.className, phase: ask.phase, submersible: ask.submersible, bil: ask.bil === "1" ? "20-45" : ask.bil === "2" ? "46-95" : ask.bil === "3" ? "ge-96" : null, ymd: ask.ymd })
    : [];
  drawSeries(series);
  if (!engine) {
    $("status").textContent = "Engine module did not load.";
    $("status").className = "status";
    return;
  }
  let kvaMilli;
  try {
    kvaMilli = kvaToMilli(ask.kva);
  } catch (error) {
    fail(error.message);
    return;
  }
  const num = engine.floor_num(ask.classCode, ask.submersible ? 1 : 0, ask.phaseCode, ask.bilCode, ask.ymd, kvaMilli);
  const den = engine.floor_den(ask.classCode, ask.submersible ? 1 : 0, ask.phaseCode, ask.bilCode, ask.ymd, kvaMilli);
  if (den <= 0n) {
    fail(reason(Number(den)));
    return;
  }
  const declared = ask.efficiency ? efficiencyToCode(ask.efficiency) : 0;
  if (ask.efficiency && declared == null) {
    fail("Enter efficiency as a percent with at most 4 decimal places.");
    return;
  }
  const decision = engine.compare_declared(ask.classCode, ask.submersible ? 1 : 0, ask.phaseCode, ask.bilCode, ask.ymd, kvaMilli, declared);
  const loss = engine.loss_milliwatts_export(ask.classCode, ask.submersible ? 1 : 0, ask.phaseCode, ask.bilCode, ask.ymd, kvaMilli);
  const floor = formatFloor(num, den);
  const interpolated = !series.some((row) => kvaToMilli(row.kva) === kvaMilli);
  const label = decision === 1 ? "Meets the published floor" : decision === 0 ? "Below the published floor" : "Published floor";
  $("status").textContent = label;
  $("status").className = decision === 1 ? "status meets" : "status";
  $("message").textContent = "";
  const metrics = $("metrics");
  metrics.replaceChildren();
  const rows = [
    ["Floor", `${floor}%${interpolated ? " (interpolated)" : ""}`],
    ["Test load", series[0] ? `${series[0].load_percent}% of nameplate` : "see the regulation"],
    ["Allowed loss", `${wattsFromMilli(loss)} W at that load`],
    ["Manufacture date", $("asof").value],
  ];
  if (ask.efficiency) rows.splice(1, 0, ["Declared", `${ask.efficiency}%`]);
  for (const [name, value] of rows) {
    text(metrics, "dt", name);
    text(metrics, "dd", value);
  }
  const packet = {
    schema: "repower-screen.v2",
    decision: decision === 1 ? "meets_published_floor" : decision === 0 ? "below_published_floor" : "floor_only",
    class: ask.className,
    phase: ask.phase,
    submersible: ask.submersible,
    bil: ask.bil,
    manufacture_date: $("asof").value,
    kva: ask.kva,
    declared_efficiency_percent: ask.efficiency || null,
    floor_percent: floor,
    interpolated,
    allowed_loss_watts: wattsFromMilli(loss),
    note: "Compares a declared efficiency with a published floor. Not a certification, test report, or installation decision.",
    source: catalog.sources.find((source) => source.id === "ecfr").url,
  };
  const csv = packetCsv([
    ["field", "value"],
    ...Object.entries(packet).map(([key, value]) => [key, value ?? ""]),
  ]);
  $("csv").disabled = false;
  $("json").disabled = false;
  $("csv").dataset.payload = csv;
  $("json").dataset.payload = `${JSON.stringify(packet, null, 2)}\n`;
}

function drawSeries(series) {
  const body = $("series");
  body.replaceChildren();
  $("series-caption").textContent = series.length
    ? `${series.length} published rows in this series. Load is ${series[0].load_percent} percent of nameplate.`
    : "No published rows for that selection.";
  for (let index = 0; index < series.length; index += 1) {
    const row = series[index];
    const previous = series[index - 1];
    const dropped = previous && Number(row.efficiency_hundredths) < Number(previous.efficiency_hundredths);
    const tr = text(body, "tr", "");
    if (dropped) tr.className = "drop";
    text(tr, "th", row.kva).scope = "row";
    text(tr, "td", `${row.efficiency}%`);
    text(tr, "td", `${row.allowed_loss_watts} W`);
    text(tr, "td", dropped ? "steps down" : index === 0 ? "" : "steps up");
  }
}

function renderShipments() {
  const finding = catalog.finding;
  $("ship-lede").textContent = `${finding.plurality_kva} kVA accounts for ${finding.plurality_share_percent}% of the ${finding.plurality_base_units.toLocaleString("en-US")} counted single-phase shipments in the 2009 table. Dashes in the source are left blank here; they are not zeroes. The three-phase counts behind the finding are ${finding.smaller_shipments_2009.toLocaleString("en-US")} units at ${finding.smaller_kva} kVA and ${finding.larger_shipments_2009.toLocaleString("en-US")} at ${finding.larger_kva} kVA.`;
  const rows = catalog.shipments.filter((row) => row.phase === "single" && row.units != null);
  const max = Math.max(...rows.map((row) => row.units));
  const host = $("bars");
  host.replaceChildren();
  for (const row of rows) {
    const line = text(host, "div", "", "bar-row");
    text(line, "span", `${row.kva} kVA`);
    const track = text(line, "div", "", "track");
    const fill = document.createElement("i");
    fill.style.width = `${(row.units / max) * 100}%`;
    if (row.kva === finding.plurality_kva) fill.className = "hot";
    track.append(fill);
    text(line, "span", row.units.toLocaleString("en-US"));
  }
}

function renderEia() {
  const finding = catalog.finding;
  $("eia-lede").textContent = `EIA's losses-and-unaccounted-for line, divided by disposition minus direct use, was ${finding.eia_low_rate_percent}% in ${finding.eia_low_year} and ${finding.eia_latest_rate_percent}% in ${finding.eia_latest_year} (${finding.eia_latest_losses_thousand_mwh.toLocaleString("en-US")} thousand MWh). The agency's own note says that line mixes transmission and distribution losses with unaccounted volumes and balancing discrepancies. It is not a count of transformer losses.`;
  const rates = catalog.eia.map((row) => Number(row.loss_rate_percent));
  const max = Math.max(...rates);
  const host = $("eia");
  host.replaceChildren();
  for (const row of catalog.eia) {
    const line = text(host, "div", "", "bar-row");
    text(line, "span", String(row.year));
    const track = text(line, "div", "", "track");
    const fill = document.createElement("i");
    fill.style.width = `${(Number(row.loss_rate_percent) / max) * 100}%`;
    if (row.year === finding.eia_low_year || row.year === finding.eia_latest_year) fill.className = "hot";
    track.append(fill);
    text(line, "span", `${row.loss_rate_percent}%`);
  }
}

function renderLines() {
  const dip = catalog.finding.design_line_dip;
  $("line-lede").textContent = `The 29 May 2012 supplemental lists five representative units, not three. In that same document's life-cycle table, ${dip.id} steps from ${dip.from}% to ${dip.to}% before rising. Those are modeled efficiency levels in the 2012 analysis, not the floors in 10 CFR 431.196.`;
  const body = $("lines");
  body.replaceChildren();
  for (const line of catalog.design_lines) {
    const tr = text(body, "tr", "");
    text(tr, "th", line.id).scope = "row";
    text(tr, "td", line.kva);
    text(tr, "td", line.phase);
    text(tr, "td", line.primary_marking);
    text(tr, "td", line.secondary_marking);
    text(tr, "td", `${line.bil_kv} kV`);
    text(tr, "td", line.efficiency_levels.join(", "));
  }
}

function renderSources() {
  const list = $("sources");
  list.replaceChildren();
  for (const source of catalog.sources) {
    const item = text(list, "li", "");
    const link = text(item, "a", source.title);
    link.href = source.url;
    item.append(` · ${source.licence} · SHA-256 ${source.sha256.slice(0, 12)}… · ${source.bytes.toLocaleString("en-US")} bytes`);
  }
}

function fail(message) {
  $("status").textContent = "Unresolved input";
  $("status").className = "status";
  $("message").textContent = message;
  $("metrics").replaceChildren();
  $("csv").disabled = true;
  $("json").disabled = true;
}

function reason(code) {
  return {
    "-1": "That combination is not in the published tables.",
    "-2": "No floor is in force on that manufacture date.",
    "-3": "kVA is below the published table. The regulation does not say to extrapolate.",
    "-4": "kVA is above the published table. The regulation does not say to extrapolate.",
    "-5": "Medium-voltage dry-type floors also depend on basic impulse level.",
  }[String(code)] || "The engine rejected that input.";
}

function kvaToMilli(value) {
  if (!/^\d{1,5}(?:\.\d{1,3})?$/.test(value)) throw new Error("Enter kVA as a positive number with at most 3 decimal places.");
  const [whole, frac = ""] = value.split(".");
  const milli = Number(whole) * 1000 + Number(frac.padEnd(3, "0"));
  if (!Number.isSafeInteger(milli) || milli <= 0) throw new Error("kVA is outside the supported bound.");
  return milli;
}

function efficiencyToCode(value) {
  if (!/^\d{1,3}(?:\.\d{1,4})?$/.test(value)) return null;
  const [whole, frac = ""] = value.split(".");
  const code = Number(whole) * 10000 + Number(frac.padEnd(4, "0"));
  if (!Number.isInteger(code) || code <= 0 || code > 1_000_000) return null;
  return code;
}

function download(name, payload, mime) {
  const url = URL.createObjectURL(new Blob([payload], { type: mime }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
