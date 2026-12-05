/** Display helpers. Decisions stay in the Rust engine; this only formats and filters. */

export function compactDate(iso) {
  return Number(String(iso).replaceAll("-", ""));
}

export function seriesFor(standards, { className, phase, submersible, bil, ymd }) {
  return standards
    .filter((row) => {
      if (row.class !== className || row.phase !== phase) return false;
      if ((row.bil || null) !== (bil || null)) return false;
      if (ymd < compactDate(row.effective_start)) return false;
      if (row.effective_end && ymd >= compactDate(row.effective_end)) return false;
      if (row.scope === "non-submersible" && submersible) return false;
      if (row.scope === "submersible-only" && !submersible) return false;
      if (row.scope === "not-applicable" && submersible) return false;
      return true;
    })
    .sort((a, b) => Number(a.kva) - Number(b.kva));
}

export function formatFloor(num, den) {
  num = BigInt(num);
  den = BigInt(den);
  if (den === 1n) {
    const hundredths = Number(num);
    return `${Math.trunc(hundredths / 100)}.${String(Math.abs(hundredths % 100)).padStart(2, "0")}`;
  }
  const scaled = divRoundHalfUp(num * 100n, den);
  const text = scaled.toString().padStart(6, "0");
  return `${text.slice(0, -4)}.${text.slice(-4)}`;
}

export function wattsFromMilli(milli) {
  const value = BigInt(milli);
  const negative = value < 0n;
  const abs = negative ? -value : value;
  const whole = abs / 1000n;
  const frac = (abs % 1000n).toString().padStart(3, "0");
  return `${negative ? "-" : ""}${whole}.${frac}`;
}

export function escapeCell(value) {
  let text = String(value ?? "");
  if (/^\s*[=+@-]|^[\t\r\n]/.test(text)) text = `'${text}`;
  return `"${text.replaceAll('"', '""')}"`;
}

export function packetCsv(rows) {
  return rows.map((row) => row.map(escapeCell).join(",")).join("\r\n") + "\r\n";
}

function divRoundHalfUp(num, den) {
  const quotient = num / den;
  const remainder = num % den;
  return remainder * 2n >= den ? quotient + 1n : quotient;
}

export const CLASS_NAMES = {
  liquid: "liquid-immersed",
  "lv-dry": "low-voltage-dry-type",
  "mv-dry": "medium-voltage-dry-type",
};

export const CLASS_CODES = { liquid: 2, "lv-dry": 1, "mv-dry": 3 };
