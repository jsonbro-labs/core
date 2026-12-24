import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { valueWire, verifyReference, reference, units } from './oracle.mjs';
const here=dirname(fileURLToPath(import.meta.url));
function call(request) {
  const r=spawnSync(process.execPath,[resolve(here,'oracle.mjs')],{
    input:JSON.stringify(request),encoding:'utf8',timeout:15000,maxBuffer:8*1024*1024});
  assert.equal(r.status,0,r.stderr);
  const output=JSON.parse(r.stdout);
  assert.equal(output.upstream,reference.commit);
  return output.result;
}
test('oracle preserves value types and isolated UTF16 surrogates',()=>{
  assert.deepEqual(valueWire(-0),[{kind:'number',spelling:'-0'}]);
  assert.deepEqual(valueWire(Infinity),[{kind:'number',spelling:'Infinity'}]);
  assert.deepEqual(valueWire('\ud800'),[{kind:'string',utf16:[55296]}]);
});
test('pin mismatch refuses execution',()=>assert.throws(()=>verifyReference(here),/mismatch/));
test('duplicate parse collapses but pretty event stream preserves occurrences',()=>{
  const value=call({op:'parse',input:'{"a":1,"a":2}'});
  assert.equal(value.value[0].entries.length,1);
  assert.equal(value.value[1].spelling,'2');
  assert.equal(value.diagnostics[0].kind,'duplicate-key');
  assert.equal(call({op:'format',input:'{"a":1,"a":2}'}).text,'{\n  "a": 1,\n  "a": 2\n}');
});
test('value sink local prototype is observable in typed wire',()=>{
  const r=call({op:'parse',input:'{"__proto__":{"marker":42}}'});
  assert.deepEqual(r.value[0].entries,[]);
  assert.equal(typeof r.value[0].prototype,'number');
  assert.deepEqual(r.value[r.value[0].prototype].entries[0][0],units('marker'));
});
test('overflow is repaired to null; JS integer precision is retained',()=>{
  assert.equal(call({op:'parse',input:'1e400'}).value[0].kind,'null');
  assert.equal(call({op:'parse',input:'9007199254740993'}).value[0].spelling,'9007199254740992');
});
test('token positions count UTF16 code units',()=>{
  const r=call({op:'tokenize',input:'["😀",True]'});
  const token=r.tokens.find(t=>t.kind==='literal');
  assert.equal(token.start,6);
  assert.equal(token.end,10);
});
test('basic patch reconstructs target',()=>{
  const oldValue={a:[1,3]},newValue={a:[1,2,3],b:true};
  assert.deepEqual(call({op:'patch',oldValue,newValue}).value,valueWire(newValue));
});
test('identity insertion compatibility quirk is captured',()=>{
  const r=call({op:'patch',oldValue:[{id:1},{id:2}],newValue:[{id:3},{id:1},{id:2}]});
  assert.deepEqual(r.value,valueWire([{id:1},{id:2},{id:3}]));
});
test('prototype mutation reproduction is confined to child process',()=>{
  const newValue=JSON.parse('{"__proto__":{"oraclePrototypeMarker":42}}');
  const r=call({op:'patch',oldValue:{},newValue});
  assert.deepEqual(r.prototypeAdded_utf16,[units('oraclePrototypeMarker')]);
  assert.equal(Object.prototype.oraclePrototypeMarker,undefined);
  assert.deepEqual(call({op:'patch',oldValue:{},newValue:{a:1}}).prototypeAdded_utf16,[]);
});
test('tree uses first duplicate path and excludes closer nodes',()=>{
  const r=call({op:'tree',input:'{"a":1,"a":2}',paths:[['a']]});
  assert.deepEqual(r.queries,[1]);
  assert.equal(r.nodes.length,3);
  assert.deepEqual(r.visibleLines,[0,1,2]);
});
test('graph projection contains topology without geometry',()=>{
  const r=call({op:'graph',input:'{"a":[1]}'});
  assert.equal(r.nodes.length,3);
  assert.equal(r.edges.length,2);
  assert.ok(r.nodes.every(n=>!Object.hasOwn(n,'x')&&!Object.hasOwn(n,'y')));
});
test('unsupported operations fail explicitly',()=>{
  const r=spawnSync(process.execPath,[resolve(here,'oracle.mjs')],{input:'{"op":"minify"}',encoding:'utf8'});
  assert.equal(r.status,2);
  assert.equal(JSON.parse(r.stdout).result.unsupported,true);
});

test('all 113 analyst candidates have unique executable or explicit classifications',async()=>{
  const {candidateFixtures}=await import('./candidates.mjs');
  const entries=candidateFixtures();
  assert.equal(entries.length,113);
  assert.equal(new Set(entries.map(({fixture})=>fixture.id)).size,113);
  const counts={};
  for(const {fixture:f} of entries) {
    counts[f.candidate.status]=(counts[f.candidate.status]??0)+1;
    if(f.candidate.status==='excluded-frontend') {
      assert.equal(f.request,undefined);
      assert.ok(f.candidate.reason.length>30);
    } else assert.ok(f.request);
    if(f.candidate.status==='partial') assert.ok(f.candidate.gaps.length);
  }
  assert.deepEqual(counts,{executable:102,'expected-error':1,partial:2,'excluded-frontend':8});
  const mapped=spawnSync(process.execPath,[resolve(here,'candidates.mjs'),'--check'],{encoding:'utf8'});
  assert.equal(mapped.status,0,mapped.stderr);
});
test('positional strict false does not treat ignored options.strictMode as true',()=>{
  const request={op:'diff',oldValue:{},newValue:{a:1},strictMode:false,options:{strictMode:true}};
  assert.equal(call(request).diffs.length,1);
  assert.equal(call({...request,strictMode:true}).diffs.length,0);
  // Existing40 requests keep their original shorthand behavior.
  const {strictMode,...legacy}=request;
  assert.equal(call(legacy).diffs.length,0);
});
test('initial path prefix and raw patch kinds retain actual source semantics',()=>{
  const result=call({op:'diff',oldValue:{x:1},newValue:{x:2},path:['0'],strictMode:false});
  assert.deepEqual(result.diffs[0].path_utf16,[units('0'),units('x')]);
  assert.deepEqual(result.diffs[0].kinds,['key','key']);
  const request={op:'apply',original:{},diffs:[{type:'added',path:['a','0','v'],newValue:1}]};
  assert.deepEqual(call(request).value,valueWire({a:[{v:1}]}));
  request.diffs[0].kinds=['key','key','key'];
  assert.deepEqual(call(request).value,valueWire({a:{'0':{v:1}}}));
});
test('expected invalid regex is typed and deterministic without hiding ordinary failures',()=>{
  const request={op:'search',input:'{}',term:'[',options:{regex:true},captureError:true};
  const first=call(request);
  assert.equal(first.error.type,'InvalidPatternError');
  assert.match(String.fromCharCode(...first.error.message_utf16),/Invalid regular expression/);
  assert.deepEqual(first,call(request));
  delete request.captureError;
  const run=spawnSync(process.execPath,[resolve(here,'oracle.mjs')],{input:JSON.stringify(request),encoding:'utf8'});
  assert.equal(run.status,1);
});
test('fold model exposes paths through nested collapsed parents and includes row maps',()=>{
  const r=call({op:'fold-model',input:'{"a":{"x":[1,2]},"b":3}',options:{hideClosers:true},
    actions:[{op:'collapseAll'},{op:'exposePath',path:['a','x','1']}],queries:{window:{from:0,to:3}}});
  assert.deepEqual(r.states[0].visibleLines,[0]);
  assert.equal(r.states[1].returned,true);
  assert.deepEqual(r.states[1].visibleLines,[0,1,2,3,4,7]);
  for(const state of r.states) state.visibleLines.forEach((line,row)=>assert.equal(state.rows[line],row));
  assert.deepEqual(r.states[1].window,[0,1,2]);
});
test('document model directly characterizes invalid and closer queries',()=>{
  const r=call({op:'document-model',input:'{"a":1}',queries:{allLineMetadata:true,nodeLines:[-1,2,99],pathForLines:[-1,2,99]}});
  assert.equal(r.lines.count,3);
  assert.equal(r.nodeQueries[2].result.preview,r.text);
  assert.deepEqual(r.linePaths[0].path_utf16,[]);
  assert.equal(r.nodeQueries[1].result.indexed,true);
});
