import { readReferences, buildPacket, exportCsv, source, toVolts } from './core.mjs';
const $ = id => document.getElementById(id);
const get = url => fetch(url).then(r=>{ if(!r.ok) throw Error('Source unavailable.'); return r.text(); });
const append = (p, tag, text, cls) => {
  const e=document.createElement(tag); e.textContent=String(text); if(cls)e.className=cls; p.append(e); return e;
};
function download(name,text,mime) {
  const url=URL.createObjectURL(new Blob([text],{type:mime}));
  const a=document.createElement('a'); a.href=url;a.download=name; a.click();
  setTimeout(()=>URL.revokeObjectURL(url),1000);
}
try {
  const records=readReferences(await get('./reference.csv'));
  for(const id of ['record','profile']) for(const record of records) {
    const option=append($(id),'option',`${record.id} · ${record.kva} kVA`); option.value=record.id;
  }
  $('source').href=source;
  $('asof').value = '2026-12-03';
  let packet;
  function render() {
    try {
      const asset=records.find(r=>r.id===$('record').value);
      const template=records.find(r=>r.id===$('profile').value);
      const primaryText=$('primary').value.trim();
      const primary=primaryText ? toVolts(primaryText,$('voltageunit').value) : template.primary;
      packet=buildPacket(asset,{...template,primary},{asOf:$('asof').value});
      $('message').textContent='';
      $('status').textContent=packet.status;
      $('checks').replaceChildren();
      for(const check of packet.checks) {
        const tr=append($('checks'),'tr',''); const name=append(tr,'th',check.label);name.scope='row';
        append(tr,'td',check.recorded);append(tr,'td',check.requested);
        append(tr,'td',check.result,check.result==='markings match'?'match':'hold');
      }
      $('docs').replaceChildren();
      for(const doc of packet.docs) {
        const li=append($('docs'),'li','');append(li,'span',doc.kind);append(li,'strong',doc.status,'hold');
      }
      $('csv').disabled=false;$('json').disabled=false;
    } catch (error) {
      packet=null;$('message').textContent=error.message;$('status').textContent='Unresolved input';
      $('checks').replaceChildren();$('docs').replaceChildren();$('csv').disabled=true;$('json').disabled=true;
    }
  }
  $('form').addEventListener('submit',e=>{e.preventDefault();render();});
  for(const id of ['record','profile','voltageunit','asof']) $(id).addEventListener('change',render);
  $('csv').addEventListener('click',()=>{if(packet)download('repower-packet.csv',exportCsv(packet),'text/csv');});
  $('json').addEventListener('click',()=>{if(packet)download('repower-packet.json',JSON.stringify(packet,null,2)+'\n','application/json');});
  render();
} catch(e) { $('message').textContent=e.message; }
