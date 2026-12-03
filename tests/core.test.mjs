import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { readReferences, buildPacket, toVolts, evidenceState, exportCsv } from '../dist/core.mjs';
const data=readFileSync(new URL('../dist/reference.csv',import.meta.url),'utf8');
const [first,second,third]=readReferences(data);
const opts={asOf:'2026-12-03'};
test('pinned DOE reference records reproduce the published ratings and normalize V and kV',()=>{
  assert.equal(createHash('sha256').update(data).digest('hex'),'3d8ffab13a4c88a262d15cd6a1e507faa4fc1ed1d4066642b0f5656ece565fb7');
  assert.equal(first.primary,toVolts('14.400','kV'));
  assert.equal(first.primary,toVolts('14400','V'));
  assert.equal(first.secondary,second.secondary);
  assert.equal(first.kva,50);
  assert.equal(second.kva,25);
  assert.equal(third.kva,500);
  assert.equal(buildPacket(first,first,opts).status,'Hold: asset evidence needed');
});
test('the published examples surface independent contrasts',()=>{
  const p=buildPacket(first,third,opts);
  assert.equal(p.status,'Hold: declared mismatch');
  assert.deepEqual(p.checks.map(c=>c.result),['declared mismatch','markings match','markings match','declared mismatch']);
  assert.ok(p.docs.every(e=>e.status==='missing'));
});
test('asset and profile source conflicts are each unresolved',()=>{
  assert.equal(buildPacket(first,first,{...opts,additional:[second]}).status,'Hold: conflicting records');
  assert.equal(buildPacket(first,first,{...opts,targets:[second]}).status,'Hold: conflicting records');
});
test('age boundary, missing, bad date, future, and unverifiable evidence',()=>{
  const doc={date:'2025-12-03',kind:'asset_document',attested:true,reference:'DOE: table citation'};
  assert.equal(evidenceState(doc,'2026-12-03'),'document declared');
  assert.equal(evidenceState(doc,'2026-12-04'),'stale');
  assert.equal(evidenceState(doc,'2025-12-02'),'future dated');
  assert.equal(evidenceState({date:'2025-02-29'},opts.asOf),'invalid date');
  assert.equal(evidenceState({...doc,kind:'public_reference'},opts.asOf),'unverified');
  assert.equal(evidenceState(undefined,opts.asOf),'missing');
  assert.equal(buildPacket(first,first,{...opts,evidence:[doc,doc,doc]}).status,'Hold: asset evidence needed');
});
test('malformed and unknown units and oversize tables are rejected',()=>{
  for(const [value,unit] of [['14.4','MW'],['1.0e3','V'],['14.4','V'],['0','V']]) assert.throws(()=>toVolts(value,unit));
  assert.throws(()=>readReferences(data+data));
  assert.throws(()=>readReferences('x'.repeat(64_001)));
  assert.throws(()=>buildPacket(first,{...first,family:'other'},opts));
  assert.throws(()=>buildPacket(first,{...first,secondary:'240/240'},opts));
});
test('export escapes formula-triggering cells and quotes',()=>{
  const packet=buildPacket({...first,id:'=FORMULA("x")'},first,opts);
  const csv=exportCsv(packet);
  assert.ok(csv.includes(`"'=FORMULA(""x"")"`));
  assert.ok(!csv.includes(`,"=FORMULA`));
});
