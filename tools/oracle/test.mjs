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
