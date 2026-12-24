/**
 * Differential checks: Rust against the pinned TypeScript, on generated input.
 * Only the TypeScript ever produces expectations.
 *
 *   cargo build --release --example oracle_wire
 *   node tools/verify/differential.mjs [cases-per-generator] [seed]
 */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadReference, execute, units, valueWire } from '../oracle/oracle.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const binary = resolve(root, 'target/release/examples/oracle_wire' + (process.platform === 'win32' ? '.exe' : ''));
const count = Number(process.argv[2] ?? 5000);
const seed = Number(process.argv[3] ?? 0x5eed1234);

let state = seed | 0 || 1;
function below(n) {
  state ^= state << 13; state ^= state >>> 17; state ^= state << 5;
  return (state >>> 0) % n;
}
const pick = list => list[below(list.length)];
const repeat = (max, make) => Array.from({length: 1 + below(max)}, make);

const UNITS = [0,7,9,10,13,32,34,39,43,44,45,46,47,48,49,53,57,58,65,69,70,78,84,90,91,92,93,95,97,98,101,102,108,
  110,114,116,117,123,125,0x130,0xd800,0xdc00,0xd83d,0xde00,0xfeff];
const NAMES = ['a','b','key','0','1','10','01','4294967294','4294967295','-1','__proto__','constructor','toString',
  '','é','😀','\ud800','a"b','a\\b','line\nbreak'];
const PIECES = ['{','}','[',']',':',',','{','}','[',']',':',',','"a"','"a"',"'b'",'"','\\','\\"','\\n','a','b_1','$x',
  'true','false','null','True','False','None','undefined','NaN','Infinity','-Infinity','0','-0','1','01','+1','.5','5.',
  '1e400','1e21','1e-7','0.1','9007199254740993','1-2','-','.','// c\n','/* c\n */','/*','/','\n','\r\n',' ','\t',
  '__proto__','"0"','"\\u00e9"','"\\u12','"\\ud800"','\ufeff','\u00a0','#','é','😀','\ud800'];

const lexical = () => String.fromCharCode(...repeat(48, () => pick(UNITS)));
const soup = () => repeat(24, () => pick(PIECES)).join('');
function valid(depth = 0) {
  const space = pick(['', '', ' ', '\n', '\r\n  ']);
  switch (below(depth > 4 ? 4 : 7)) {
    case 0: return pick(['true','false','null']);
    case 1: return pick(['0','-0','1.0','-12.5e3','1e21','1e-7','123456789012345678901','5e-324','1e400']);
    case 2: case 3: return JSON.stringify(pick(NAMES));
    case 4: case 5: return '{' + space + Array.from({length: below(12)}, () =>
      JSON.stringify(pick(NAMES)) + ':' + space + valid(depth + 1)).join(',' + space) + space + '}';
    default: return '[' + space + Array.from({length: below(6)}, () => valid(depth + 1)).join(',' + space) + space + ']';
  }
}
function damage(text) {
  for (let edits = below(4); edits > 0; edits--) {
    const at = below(text.length + 1);
    text = text.slice(0, at) + (below(2) ? pick(PIECES) : '') + text.slice(at + below(3));
  }
  return text;
}
const generators = {
  lexical, soup,
  damaged: () => damage(valid()),
  // Root-level commas are the only way to several roots, some sharing a line.
  roots: () => repeat(4, () => valid(3)).join(','),
  escaped: () => damage(JSON.stringify(valid()).slice(1, -1)),
};

const SEGMENTS = [...NAMES, '2', '00', '01', '+1', '1e0', '1.0', '0x1', '0X01', '0b1', '0o1', '0x', '-0x1', '-0', '-1', '1.5',
  ' 1 ', '\u00a01\ufeff', '\u180e1', '\u00851', 'Infinity', 'NaN', 'inf', '1_0', '.', '1.', '.0', '1e400', '0x100000000000000000'];
const path = () => Array.from({length: below(5)}, () => pick(SEGMENTS));
const position = () => Array.from({length: 1 + below(4)}, () => pick(['0', '1', '2', 'a', 'b', 'key', '__proto__']));
function treeRequests(input) {
  const options = {indent: below(5), hideClosers: below(3) > 0};
  const action = () => {
    switch (below(8)) {
      case 0: return {op: 'collapseAll'};
      case 1: return {op: 'expandAll'};
      case 2: return {op: 'collapseBelowDepth', depth: below(4)};
      case 3: case 4: return {op: 'exposePath', path: position()};
      default: return {op: 'togglePath', path: position()};
    }
  };
  return [
    {op: 'tree', input, options, collapseDepth: below(4), toggle: repeat(5, () => below(20)), paths: repeat(4, path)},
    {op: 'document-model', input, options, queries: {allLineMetadata: true, paths: repeat(6, position)}},
    {op: 'fold-model', input, options, actions: [{op: 'observe'}, ...repeat(8, action)], queries: {window: {from: below(4), to: 4 + below(9)}}},
    {op: 'copies', input, options},
    {op: 'graph', input, options: {indent: 1, budget: pick([undefined, below(12), below(60)])}, collapseDepth: pick([undefined, below(4)]), toggle: repeat(5, () => below(20))},
    {op: 'graph-model', input, options: {...options, budgets: [...repeat(4, () => below(10)), below(100), 2000]}, actions: repeat(4, action), queries: {depthThatFits: true}},
  ];
}

const requests = [];
for (const [name, make] of Object.entries(generators)) {
  for (let i = 0; i < count; i++) {
    const input = make();
    for (const op of ['tokenize', 'parse', 'format']) {
      const request = {op, input};
      if (op === 'format') request.options = {indent: below(5)};
      requests.push({name: `${name}-${i} ${op}`, request});
    }
    if (name === 'damaged' || name === 'roots' || i % 5 === 0) {
      for (const request of treeRequests(input)) requests.push({name: `${name}-${i} ${request.op}`, request});
    }
  }
}
// Long mantissas that cancel exponents too large for a naive decimal parser.
for (const n of [65536, 655359, 655360, 700000]) {
  for (const input of [`-0.${'0'.repeat(n)}15e+${n + 1}`, `25${'0'.repeat(n)}.0e-${n + 1}`, `1e${n}`, `0.0e-${n}`]) {
    requests.push({name: `exponent ${n}`, request: {op: 'parse', input}});
  }
}
// Every UTF-16 unit, spelled as JSON and as raw text inside a string.
const everyUnit = String.fromCharCode(...Array.from({length: 65536}, (_, i) => i));
for (const input of [JSON.stringify(everyUnit), `"${everyUnit.replace(/[\n"\\]/g, '')}"`]) {
  requests.push({name: 'every unit', request: {op: 'format', input}});
}

const api = await loadReference();
let hasProto = false;
const key = api.sink.ValueSink.prototype.key;
api.sink.ValueSink.prototype.key = function (name) {
  hasProto ||= name === '__proto__';
  key.call(this, name);
};
/**
 * Approved deviation E-001: __proto__ is own data in Rust. The reference treats
 * every other name that way, so parse with a stand-in and restore it afterwards.
 */
function ownPropertyValue(input) {
  const sink = new api.sink.ValueSink();
  sink.key = name => key.call(sink, name === '__proto__' ? '__PROTO__' : name);
  const nodes = JSON.parse(JSON.stringify(valueWire(api.parser.parseInto(input, sink).value)));
  const standIn = String(units('__PROTO__'));
  for (const node of nodes) if (node.kind === 'object') for (const entry of node.entries) {
    if (String(entry[0]) === standIn) entry[0] = units('__proto__');
  }
  return nodes;
}
// In batches: all results together would exceed the longest string Node allows.
const BATCH = 5000;
let results = [];
function resultOf(i) {
  if (i % BATCH === 0) {
    const batch = requests.slice(i, i + BATCH);
    const run = spawnSync(binary, [], {
      input: batch.map(({request}) => JSON.stringify(request) + '\n').join(''),
      encoding: 'utf8', maxBuffer: 1024 ** 3,
    });
    assert.equal(run.status, 0, `${run.error ?? ''} ${run.stderr}`);
    results = run.stdout.trimEnd().split('\n');
    assert.equal(results.length, batch.length);
  }
  return JSON.parse(results[i % BATCH]);
}

/** What the tree view puts on the clipboard for each node: its value and its path. */
function copies({input, options}) {
  const doc = api.parser.parseInto(input, new api.pretty.PrettySink(options)).value;
  const out = [];
  for (let line = 0; line < doc.lines.lineCount; line++) {
    if (api.lines.isCloserLine(doc.lines, line)) continue;
    const node = api.nodes.nodeAt(doc, line);
    const subtree = api.nodes.subtreeText(doc, line);
    // valueOfSubtree in visual-view.ts, which it does not export.
    const value = node.type === 'object' || node.type === 'array'
      ? subtree.replace(/^"(?:[^"\\]|\\.)*":\s/, '') : node.preview;
    out.push([value, api.visual.formatPath(api.paths.pathForLine(doc, line))].map(units));
  }
  return out;
}

let prototypes = 0, repaired = 0, decoded = 0;
requests.forEach(({name, request}, i) => {
  hasProto = false;
  const expected = JSON.parse(JSON.stringify(request.op === 'copies' ? copies(request) : execute(api, request)));
  const actual = resultOf(i);
  if (request.op === 'parse' && hasProto) {
    prototypes++;
    expected.value = ownPropertyValue(request.input);
  }
  repaired += expected.diagnostics?.length > 0;
  decoded += expected.diagnostics?.[0]?.kind === 'escaped-quotes';
  assert.deepEqual(actual, expected, `${name}: ${JSON.stringify(request)}`);
});
// A run that never reached the interesting paths would prove nothing.
assert.ok(repaired > 0 && decoded > 0 && prototypes > 0);
console.log(`Differential: ${requests.length} comparisons passed (seed ${seed}; ${repaired} with repairs, ` +
  `${decoded} decoded escaped documents, ${prototypes} __proto__ values under E-001)`);
