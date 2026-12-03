export const evidenceTypes = ['Asset nameplate record', 'Condition report', 'Custody record'];
export const source = 'https://www1.eere.energy.gov/buildings/appliance_standards/pdfs/dt_nopm_tsd.pdf#page=8';
export const family = 'liquid-immersed-single-phase';
export const rules = Object.freeze({ version: 'repower-checklist.v1', acceptableEvidenceAgeDays: 365, maximumRows: 100 });
const header = 'id,family,rating_kva,frequency_hz,primary_v,secondary_v';
function integer(s) {
  if (!/^[1-9]\d{0,7}$/.test(String(s))) throw Error('Expected a positive whole number within the bound.');
  return Number(s);
}
export function toVolts(value, unit) {
  const s = String(value);
  if (!/^\d{1,6}(?:\.\d{1,3})?$/.test(s) || !['V', 'kV'].includes(unit)) throw Error('Enter a decimal in V or kV.');
  const [whole, fraction=''] = s.split('.');
  const milli = Number(whole) * 1000 + Number(fraction.padEnd(3,'0'));
  const result = unit === 'kV' ? milli : milli / 1000;
  if (result < 1 || !Number.isInteger(result) || result > 1_000_000) throw Error('Voltage must resolve to positive whole volts within the bound.');
  return result;
}
function secondary(s) {
  if (!/^\d{1,5}(?:\/\d{1,5})?$/.test(s)) throw Error('Secondary must contain up to two positive whole-volt markings.');
  const values = s.split('/').map(integer).sort((a,b) => a-b);
  if (new Set(values).size !== values.length) throw Error('Secondary contains a repeated marking.');
  return values.join('/');
}
export function readReferences(csv) {
  if (csv.length > 64_000) throw Error('Reference table is too large.');
  const rows = csv.trim().split(/\r?\n/);
  if (rows.shift() !== header || !rows.length || rows.length > rules.maximumRows) throw Error('Unexpected reference schema or row count.');
  const checked = new Set();
  return rows.map(line => {
    const fields = line.split(',');
    if (fields.length !== 6) throw Error('Wrong reference row width.');
    const [id, type, kva, hz, primary, second] = fields;
    if (!/^DOE-DL[1-9]\d?$/.test(id) || checked.has(id) || type !== family) throw Error('Unsupported or duplicate reference record.');
    checked.add(id);
    return { id, family:type, kva:integer(kva), hz:integer(hz), primary:toVolts(primary,'V'), secondary:secondary(second), source, role:'public_reference' };
  });
}
function utcDay(date) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) throw Error('Invalid calendar day.');
  const n = Date.parse(date + 'T00:00:00Z');
  if (!Number.isFinite(n) || new Date(n).toISOString().slice(0,10) !== date) throw Error('Invalid calendar day.');
  return n / 86_400_000;
}
export function evidenceState(item, asOf) {
  const when = utcDay(asOf);
  if (!item?.date) return 'missing';
  let observed;
  try { observed = utcDay(item.date); } catch { return 'invalid date'; }
  if (observed > when) return 'future dated';
  if (item.kind !== 'asset_document' || !item.attested || !item.reference) return 'unverified';
  return when - observed > rules.acceptableEvidenceAgeDays ? 'stale' : 'document declared';
}
export function buildPacket(asset, target, {asOf, evidence=[], additional=[], targets=[]}) {
  utcDay(asOf);
  if (!asset || !target || asset.family !== family || target.family !== family) throw Error('Only the published single-phase liquid-immersed family is supported.');
  if ([evidence, additional, targets].some(a => !Array.isArray(a) || a.length > rules.maximumRows)) throw Error('Invalid evidence collection.');
  const checks = [['Rating (kVA)','kva'],['Frequency (Hz)','hz'],['Primary marking (V)','primary'],['Secondary marking (V)','secondary']].map(([label,key]) => {
    const verified = [asset, target, ...additional, ...targets].map(r => key === 'secondary' ? secondary(r[key]) : integer(r[key]));
    const [a,b] = verified;
    if (key === 'primary' && verified.some(v => v > 1_000_000)) throw Error('Primary marking outside supported bound.');
    const unresolved = verified.slice(2,2+additional.length).some(v => v !== a) || verified.slice(2+additional.length).some(v => v !== b);
    return {label, recorded:a, requested:b, result:unresolved ? 'conflicting records' : a === b ? 'markings match' : 'declared mismatch'};
  });
  const docs = evidenceTypes.map((kind, i) => ({kind, status:evidenceState(evidence[i],asOf)}));
  let status = 'Ready for engineering review';
  if (checks.some(c=>c.result==='conflicting records')) status = 'Hold: conflicting records';
  else if (checks.some(c=>c.result==='declared mismatch')) status = 'Hold: declared mismatch';
  else if (asset.role === 'public_reference' || docs.some(d=>d.status!=='document declared')) status = 'Hold: asset evidence needed';
  return {schema:rules.version, asOf, source, scope:family, record:asset.id, profile:target.id, status,
    note:'Document checks only. Not an installation, energization, or safety approval.',
    referenceNotice:'Public design examples are not inventory or evidence of any actual asset.',
    checks, docs};
}
export function exportCsv(packet) {
  const esc = (value) => {
    let s = String(value ?? '');
    if (/^\s*[=+@-]|^[\t\r\n]/.test(s)) s = "'" + s;
    return '"' + s.replaceAll('"','""') + '"';
  };
  return [
    ['category','record','field','recorded','requested','result','source','as_of'],
    ['packet',packet.record,packet.profile,'','',packet.status,packet.source,packet.asOf],
    ...packet.checks.map(c=>['marking',packet.record,c.label,c.recorded,c.requested,c.result,packet.source,packet.asOf]),
    ...packet.docs.map(d=>['evidence',packet.record,d.kind,'','',d.status,'',packet.asOf])
  ].map(r=>r.map(esc).join(',')).join('\r\n') + '\r\n';
}
