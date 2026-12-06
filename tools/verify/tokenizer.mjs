/** Direct lexical differential checks; only pinned TypeScript produces expectations. */
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadReference, execute, units } from '../oracle/oracle.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../..');
const binary=resolve(root,'target/debug/jsonbro-cli'+(process.platform==='win32'?'.exe':''));
const cases=new Map();
function visit(path) {
  for(const entry of readdirSync(path,{withFileTypes:true})) {
    const child=resolve(path,entry.name);
    if(entry.isDirectory()) visit(child);
    else if(entry.name.endsWith('.json')) {
      const fixture=JSON.parse(readFileSync(child,'utf8'));
      if(fixture.request?.input!==undefined) cases.set(fixture.request.input,fixture.id);
    }
  }
}
visit(resolve(root,'tests/fixtures'));
let state=0x5eed1234;
const alphabet=[0,7,9,10,13,32,34,39,43,44,45,46,47,48,49,53,57,58,65,69,70,78,84,90,91,92,93,95,97,98,101,102,108,110,114,116,117,123,125,0x130,0xd800,0xdc00,0xd83d,0xde00,0xfeff];
for(let sample=0;sample<160;sample++) {
  const data=[];
  for(let i=0;i<48;i++) {
    state^=state<<13;state^=state>>>17;state^=state<<5;
    data.push(alphabet[(state>>>0)%alphabet.length]);
  }
  cases.set(String.fromCharCode(...data),'generated-'+sample);
}
const api=await loadReference();
let count=0;
for(const [input,id] of cases) {
  const expected=execute(api,{op:'tokenize',input});
  const actual=spawnSync(binary,['tokenize-utf16'],{input:JSON.stringify(units(input)),encoding:'utf8',timeout:5000,maxBuffer:8*1024*1024});
  assert.equal(actual.status,0,`${id}: ${actual.stderr}`);
  assert.deepEqual(JSON.parse(actual.stdout),expected,`${id}: lexical output mismatch`);
  count++;
}
// All BMP units and arbitrary surrogate pairs exercise independent JSON spelling.
const raw=Array.from({length:65536},(_,i)=>i);
const quote=spawnSync(binary,['quote-utf16'],{input:JSON.stringify(raw),encoding:'utf8',timeout:5000,maxBuffer:2*1024*1024});
assert.equal(quote.status,0,quote.stderr);
assert.equal(quote.stdout.trimEnd(),JSON.stringify(String.fromCharCode(...raw)));
console.log(`Tokenizer differential: ${count} cases passed; BMP JSON spelling passed (65536 code units)`);
