/**
 * Differential checks: Rust against the pinned TypeScript, on generated input.
 * Only the TypeScript ever produces expectations.
 *
 *   cargo build --release --example oracle_wire
 *   node tools/verify/differential.mjs [cases-per-generator] [seed]
 *
 * To check the WebAssembly build instead of the native one:
 *
 *   cargo build --release --example wasm_wire --target wasm32-unknown-unknown
 *   node tools/verify/differential.mjs --wasm [cases-per-generator] [seed]
 */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadReference, execute, units, valueWire } from '../oracle/oracle.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const binary = resolve(root, 'target/release/examples/oracle_wire' + (process.platform === 'win32' ? '.exe' : ''));
const wasm = process.argv.includes('--wasm') &&
  new WebAssembly.Module(readFileSync(resolve(root, 'target/wasm32-unknown-unknown/release/examples/wasm_wire.wasm')));
const numbers = process.argv.slice(2).filter(argument => argument !== '--wasm').map(Number);
const count = numbers[0] ?? 5000;
const seed = numbers[1] ?? 0x5eed1234;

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
  '1e400','1e21','1e-7','0.1','9007199254740993','12345678901234567890','+.12345678901234567891','-0012345678901234567890','1E-400','1-2','-','.','// c\n','/* c\n */','/*','/','\n','\r\n',' ','\t',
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
    {op: 'line-tokens', input, options},
    {op: 'graph', input, options: {indent: 1, budget: pick([undefined, below(12), below(60)])}, collapseDepth: pick([undefined, below(4)]), toggle: repeat(5, () => below(20))},
    {op: 'graph-model', input, options: {...options, budgets: [...repeat(4, () => below(10)), below(100), 2000]}, actions: repeat(4, action), queries: {depthThatFits: true}},
  ];
}

/** Text whose case is unusual, or depends on the letters around it. */
const CASED = ['Σ', 'ΑΣ', 'ΑΣ.Α', 'σς', 'İ', 'iı', 'ẞß', 'K\u212a', 'ſS', 'ᾳᾼ', 'ǅǆ', 'Éé', '😀', '\ud800', '\udc00', '𐐀𐐨',
  '\ufffd', 'a.b', 'Key', '\u0301', "'", '\u00ad', '\u2028', '"', '\\', ' '];
const cased = () => '{' + repeat(5, () => JSON.stringify(repeat(4, () => pick(CASED)).join('')) + ':' +
  JSON.stringify(repeat(6, () => pick(CASED)).join(''))).join() + '}';
const ATOMS = ['.', '\\d', '\\D', '\\w', '\\W', '\\s', '\\S', '\\b', '\\B', '^', '$', '[^]', '[]', '\\0', '\\n', '\\cA', '\\c', '\\x41',
  '\\x4', '\\u0061', '\\u006', '\\u{61}', '\\k', '\\-', '\\_', '\\8', '\\08', '\\101', '\\400', '\\p{L}', ']', '{', '}', '{,2}',
  '\\ud83d\\ude00', '\\"', '\\$', '": ', ',$', '^ *', '\\1', '\\2', '\\3', '\\k<n>', '\\k<m>'];
const CLASS = ['\\d', '\\w', '\\W', '\\s', '\\S', '\\b', '\\-', 'a-c', 'A-Z', '0-9', '\\0', '\\12', '\\cA', '\\c', '\\c1', '\\x61', '\\u0061',
  '\\u', '\\]', '\\\\', '^', '-', '.', '\\w-a', 'a-\\d', '\\d-', '--0', 'à-ÿ', 'Α-Ω', '\\ud83d', '[', '"'];
const TIMES = ['*', '+', '?', '*?', '+?', '??', '{2}', '{0}', '{1,}', '{1,2}', '{0,1}?', '{2,3}?'];
const WRONG = ['{2,1}', '**', '+*'], ASSERTION = /^([$^]|,\$|\\[bB]|\(\?<[=!])/;
// Left out: groups with flags, which V8 loses track of in some alternatives, and names
// that two groups must not share, which it does not always notice.
const GROUPS = ['(', '(', '(?:', '(?=', '(?!', '(?<=', '(?<!', '(?<n>', '(?<m>'];
const escaped = text => text.replace(/[$^*+?.(){}|[\]\\]/g, '\\$&');
function regex(depth, letters, outer = new Set()) {
  let names;
  const one = () => {
    const kind = below(depth > 0 ? 14 : 9);
    if (kind < 5) return escaped(pick(letters));
    if (kind < 7) return pick(ATOMS);
    if (kind < 9) return (below(3) ? '[' : '[^') + repeat(4, () => below(2) ? pick(CLASS) : pick(letters).replace(/[\]\\]/g, '\\$&')).join('') + ']';
    const group = pick(GROUPS.filter(group => !names.has(group)));
    if (group.endsWith('>')) names.add(group);
    return group + regex(depth - 1, letters, names) + ')';
  };
  const times = text => below(3) ? '' : pick(below(60) ? ASSERTION.test(text) ? [''] : TIMES : WRONG);
  const list = () => repeat(4, () => {
    const text = one();
    return text + times(text);
  }).join('');
  const all = new Set();
  const alternatives = Array.from({length: below(3) ? 1 : 2 + below(2)}, () => {
    names = new Set(outer);
    const text = below(9) ? list() : '';
    names.forEach(name => all.add(name));
    return text;
  });
  all.forEach(name => outer.add(name));
  return alternatives.join('|');
}
function searchRequests(input) {
  const letters = [...pick([input, input, CASED.join('')])].concat('a');
  const slice = () => {
    const at = below(input.length + 1), text = input.slice(at, at + 1 + below(4));
    return pick([text, text.toUpperCase(), text.toLowerCase()]);
  };
  const term = () => {
    if (below(3) === 0) return {term: pick([slice, () => pick(CASED), () => pick(PIECES)])()};
    const pattern = regex(below(4), letters), at = below(pattern.length + 1);
    if (below(12)) return {term: pattern, regex: true};
    return {term: pattern.slice(0, at) + pick([...'()[]{}*?\\|<>']) + pattern.slice(at), regex: true, damaged: true};
  };
  return Array.from({length: 4}, () => {
    const {term: text, regex = false, damaged} = term();
    const options = {indent: below(3), regex, matchCase: below(3) === 0, scope: pick(['all', 'all', 'keys', 'values']), maxWork: 1e7};
    return {op: 'search', input, term: text, options, damaged, captureError: true};
  });
}

/**
 * Documents to compare are built as trees and then edited, so that most of one is
 * still in the other. A node is a list of elements, a list of properties, or text.
 */
// No key is a lone backslash: Node 24.2 then misreads a later "\\ud800" key in JSON.parse.
const KEYS = ['a', 'b', 'id', '_id', 'uuid', 'key', 'name', '0', '1', '10', '01', '__proto__', 'constructor', 'toString', '', 'é', '\ud800'];
const leaf = () => pick(['null', 'true', 'false', '0', '-0', '1', '1.0', '2', '3', '1e21', '1e400', '-1e400', '12345678901234567890', '12345678901234567891', '0.1000000000000000055', '"1"', '"a"', '"b"', '"\\ud800"', '""', 'null']);
function tree(depth) {
  switch (below(depth > 3 ? 2 : 8)) {
    case 0: case 1: return leaf();
    case 2: case 3: return {object: Array.from({length: below(6)}, () => [pick(KEYS), tree(depth + 1)])};
    case 4: return {array: Array.from({length: below(9)}, leaf)};
    case 5: return records(depth);
    default: return {array: Array.from({length: below(5)}, () => tree(depth + 1))};
  }
}
function records(depth) {
  const names = [pick(['id', '_id', 'uuid', 'key', 'name']), pick(['id', 'name', 'v'])];
  return {array: Array.from({length: below(6)}, (_, i) => ({object: [
    [names[0], below(8) ? String(i) : leaf()], [names[1], pick([`"${i}"`, leaf()])], ['v', tree(depth + 2)],
  ]}))};
}
function edited(node) {
  if (below(12) === 0) return tree(2);
  if (typeof node === 'string') return below(8) ? node : leaf();
  const list = [...(node.array ?? node.object)];
  for (let edits = below(3); edits > 0; edits--) {
    const at = below(list.length + 1), item = node.array ? pick([leaf(), tree(2), list[below(list.length)] ?? leaf()]) : [pick(KEYS), tree(2)];
    switch (below(4)) {
      case 0: list.splice(at, 1); break;
      case 1: list.splice(at, 0, item); break;
      case 2: list.splice(at, 1, item); break;
      default: list.push(...list.splice(0, at));
    }
  }
  return node.array ? {array: list.map(edited)} : {object: list.map(([name, child]) => [name, edited(child)])};
}
function spell(node) {
  if (typeof node === 'string') return node;
  return node.array ? `[${node.array.map(spell).join(',')}]`
    : `{${node.object.map(([name, child]) => JSON.stringify(name) + ':' + spell(child)).join(',')}}`;
}
function diffRequests() {
  const old = tree(0), pair = {oldInput: spell(old), newInput: spell(below(6) ? edited(old) : tree(0))};
  const request = {...pair, strictMode: below(4) === 0, options: {alignBudget: pick([1000000, 1000000, below(30)])}};
  // Which changes exist is not known yet, so the selection is filled in below.
  const select = pick(['all', 'some', 'some', 'shuffled']);
  return [{op: 'patch', ...request, select}, {op: 'patched-text', ...request, select}];
}
function handMade() {
  const name = () => pick(['a', 'b', '0', '1', '2', 'x', 'toString', '__proto__']);
  const change = () => {
    const kinds = Array.from({length: 1 + below(4)}, () => pick(['key', 'index']));
    const path = kinds.map(kind => kind === 'key' ? name() : String(below(4)));
    if (below(40) === 0) { path.length = 0; kinds.length = 0; }
    const type = pick(['added', 'removed', 'modified']);
    const item = {type, path, kinds};
    if (type !== 'removed') item.newValue = JSON.parse(spell(tree(2)));
    if (type === 'added' && below(2)) item.arrayAnchor = below(6);
    return item;
  };
  const root = below(2) ? {object: [['a', tree(1)], ['0', tree(1)], ['b', tree(1)]]} : {array: [tree(1), tree(1), tree(1)]};
  return {op: 'apply', original: JSON.parse(spell(root)), diffs: repeat(5, change)};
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
    for (const request of searchRequests(below(4) ? input : cased())) requests.push({name: `${name}-${i} search`, request});
  }
}
for (let i = 0; i < 4 * count; i++) {
  for (const request of diffRequests()) requests.push({name: `pair-${i} ${request.op}`, request});
  requests.push({name: `hand-${i} apply`, request: handMade()});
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
/**
 * Approved deviation E-004: a number whose value binary64 would change keeps its digits. The
 * reference gets a stand-in for each, and its answer gets the digits back. Where the answer
 * is values, it is another number, which JavaScript compares and copies as usual. Where it is
 * text, whose length matters, it is an object that prints as the digits.
 */
const LONG = {
  byText: true, asValues: false, seen: new Map(), mixed: false,
  /** Forget the last request's. Numbers to be compared are the same if their values are. */
  start({op}) {
    this.byText = op !== 'patch' && op !== 'patched-text';
    this.asValues = ['tokenize', 'parse', 'patch', 'patched-text', 'apply'].includes(op);
    this.seen.clear();
    this.mixed = false;
  },
  /** Digits and exponent, or undefined for zero. */
  decimal(text) {
    const [, sign, whole, fraction = '', power = '0'] = /^([+-]?)(\d*)(?:\.(\d*))?(?:[eE](.*))?$/.exec(text);
    const digits = (whole + fraction).replace(/^0+/, ''), short = digits.replace(/0+$/, '');
    if (!short) return undefined;
    return `${sign === '-' ? '-' : ''}${short}e${BigInt(power) - BigInt(fraction.length) + BigInt(digits.length - short.length)}`;
  },
  spelling(text) {
    const [, sign, whole, fraction, power = ''] = /^([+-]?)(\d*)(?:\.(\d*))?([eE].*)?$/.exec(text);
    return (sign === '-' ? '-' : '') + (whole.replace(/^0+/, '') || '0') + (fraction ? '.' + fraction : '') + power;
  },
  /** What stands for this text, or undefined if it is no number or an ordinary one. */
  of(text) {
    const value = Number(text);
    if (Number.isNaN(value)) return undefined;
    const exact = this.decimal(text);
    if (Number.isFinite(value) && this.decimal(String(value)) === exact) return undefined;
    const spelling = this.spelling(text), key = this.byText ? spelling : exact;
    let known = this.seen.get(key);
    if (!known) this.seen.set(key, known = {spelling, id: this.seen.size});
    this.mixed ||= known.spelling !== spelling;
    return {spelling, value: this.asValues ? Number(this.name(known.id)) : {toString: () => spelling}};
  },
  name: id => `9.876543${String(id).padStart(6, '0')}7e+250`,
  restore(result) {
    let text = JSON.stringify(result);
    if (this.asValues) for (const {spelling, id} of this.seen.values()) {
      text = text.replaceAll(`"${this.name(id)}"`, `"${spelling}"`)
        .replace(new RegExp(`(?<!\\d)${units(this.name(id))}(?!\\d)`, 'g'), String(units(spelling)));
    }
    return JSON.parse(text);
  },
};
const {readNumber} = api.tokenizer.Tokenizer.prototype;
api.tokenizer.Tokenizer.prototype.readNumber = function () {
  const start = this.pos, {report} = this, reports = [];
  this.report = (...all) => reports.push(all);
  const token = readNumber.call(this);
  delete this.report;
  assert.equal(this.report, report);
  const text = this.source.slice(start, this.pos), long = LONG.of(text);
  if (!long) {
    for (const all of reports) this.report(...all);
    return token;
  }
  if (/^\+|^-?\.|\.$/.test(text)) {
    this.report('number-format', 'info', `Number "${text}" rewritten as ${long.spelling}.`, start, this.pos - start);
  }
  return {...token, value: long.value};
};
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
/**
 * E-001 again, for comparing and patching: every name an object could inherit is
 * given an ending on the way into the reference, and loses it on the way out.
 */
const OWN = '\ue000own', ending = String(units(OWN));
const own = name => name in Object.prototype ? name + OWN : name;
function ownValue(input) {
  const sink = new api.sink.ValueSink();
  sink.key = name => key.call(sink, own(name));
  return api.parser.parseInto(input, sink).value;
}
function restored(name) {
  return String(name.slice(-OWN.length)) === ending ? name.slice(0, -OWN.length) : name;
}
function ownWire(value) {
  const nodes = valueWire(value);
  for (const node of nodes) if (node.kind === 'object') for (const entry of node.entries) entry[0] = restored(entry[0]);
  return nodes;
}
const jsonDiff = () => api.diff.JSONDiff;
const compared = ({oldInput, newInput, strictMode, options}) => {
  const old = ownValue(oldInput);
  return {old, diffs: jsonDiff().compareJson(old, ownValue(newInput), [], strictMode, options)};
};
/** Turn the kind of selection into indices, now that the changes are known. */
function choose(request) {
  const all = compared(request).diffs.map((_, i) => i);
  const some = request.select === 'all' ? all : all.filter(() => below(2));
  if (request.select === 'shuffled') for (let i = some.length - 1; i > 0; i--) {
    const j = below(i + 1);
    [some[i], some[j]] = [some[j], some[i]];
  }
  request.select = some;
}
function patch({select, ...request}) {
  const {old, diffs} = compared(request);
  const changes = diffs.map(({path, kinds, type, arrayAnchor, ...values}) => ({
    type, kinds, path_utf16: path.map(name => restored(units(name))), ...(arrayAnchor === undefined ? {} : {arrayAnchor}),
    ...Object.fromEntries(Object.entries(values).map(([side, value]) => [side, ownWire(value)])),
  }));
  return {changes, result: jsonDiff().applyDiffs(old, select.map(i => diffs[i]))};
}
/** Whether a value has something JSON cannot: a gap in an array, or a name in one. */
function isJson(value) {
  const pending = [value];
  while (pending.length) {
    const next = pending.pop();
    if (next === undefined) return false;
    if (next === null || typeof next !== 'object') continue;
    if (Array.isArray(next) && Object.keys(next).length !== next.length) return false;
    pending.push(...Object.values(next));
  }
  return true;
}
/** Rust refuses what makes the reference fail, or pass through a state that is not JSON. */
function applied({original, diffs}) {
  const fresh = () => diffs.map(diff => ({...diff, path: diff.path.map((name, i) => diff.kinds[i] === 'key' ? own(name) : name),
    ...('newValue' in diff ? {newValue: ownValue(JSON.stringify(diff.newValue))} : {})}));
  const document = () => ownValue(JSON.stringify(original));
  const refused = {refused: true};
  try {
    // Replacing the whole document comes first, wherever it is in the list.
    if (diffs.every(({path}) => path.length > 0)) {
      // The steps of applyDiffs before it restructures arrays, which adds no gaps.
      const state = document();
      for (const diff of fresh()) {
        if (!jsonDiff().isArrayStructural(state, diff)) jsonDiff().applyValueChange(state, diff);
        if (!isJson(state)) return refused;
      }
    }
    const result = jsonDiff().applyDiffs(document(), fresh());
    return isJson(result) ? {value: ownWire(result), prototypeAdded_utf16: []} : refused;
  } catch (error) {
    if (error instanceof TypeError) return refused;
    throw error;
  }
}
const reference = {
  copies,
  'line-tokens': ({input, options}) => {
    const {text, lines} = api.parser.parseInto(input, new api.pretty.PrettySink(options)).value;
    return Array.from({length: lines.lineCount}, (_, line) =>
      api.formatter.lineSpans(text.slice(lines.start(line), lines.end(line, text.length)))
        .map(({className, start, end}) => [className, start, end]));
  },
  patch: request => {
    const {changes, result} = patch(request);
    return {diffs: changes, value: ownWire(result), prototypeAdded_utf16: []};
  },
  'patched-text': request => units(JSON.stringify(patch(request).result, null, 2).replaceAll(OWN, '')),
  apply: applied,
  search: request => {
    try {
      return execute(api, request);
    } catch (error) {
      return {error: {type: error.constructor.name, message_utf16: units(error.message)}};
    }
  },
};
for (const {request} of requests) if (typeof request.select === 'string') {
  LONG.start(request);
  choose(request);
}

// In batches: all results together would exceed the longest string Node allows.
const BATCH = 5000;
let results = [];
function run(batch) {
  const input = batch.map(request => JSON.stringify(request) + '\n').join('');
  const lines = (wasm ? runWasm(input) : runNative(input)).trimEnd().split('\n');
  assert.equal(lines.length, batch.length);
  return lines;
}
function runNative(input) {
  const child = spawnSync(binary, [], {input, encoding: 'utf8', maxBuffer: 1024 ** 3});
  assert.equal(child.status, 0, `${child.error ?? ''} ${child.stderr}`);
  return child.stdout;
}
function runWasm(input) {
  const {exports} = new WebAssembly.Instance(wasm);
  const bytes = new TextEncoder().encode(input);
  const at = exports.input(bytes.length) >>> 0;
  new Uint8Array(exports.memory.buffer).set(bytes, at);
  const length = exports.run() >>> 0;
  return new TextDecoder().decode(new Uint8Array(exports.memory.buffer, exports.output() >>> 0, length));
}
function resultOf(i) {
  if (i % BATCH === 0) results = run(requests.slice(i, i + BATCH).map(({request}) => request));
  return JSON.parse(results[i % BATCH]);
}
/**
 * What the reference answers and how long it took, or undefined after a second. V8 stores
 * lines of Latin letters in one byte each, and sees at once that a pattern which needs
 * another letter cannot match them. Lines cut from a text with such a letter take two bytes
 * each, which leaves them the same but makes it try, as we do.
 */
function inTime({input, term, options}) {
  LONG.start({op: 'search'});
  const {text, lines} = api.parser.parseInto(input, new api.pretty.PrettySink(options)).value;
  const wide = {length: text.length, slice: (from, to) => ('\u0101' + text.slice(from, to)).slice(1)};
  const answer = () => JSON.stringify(api.search.searchDocument({text: wide, lines}, term, options));
  const start = performance.now();
  try {
    const result = JSON.parse(runInNewContext('answer()', {answer}, {timeout: 1000}));
    return {result, elapsed: performance.now() - start};
  } catch (error) {
    if (error.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT') return undefined;
    throw error;
  }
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

let prototypes = 0, long = 0, repaired = 0, decoded = 0, changed = 0, refused = 0, found = 0, invalid = 0, repeated = 0;
const exhausted = [];
requests.forEach(({name, request}, i) => {
  hasProto = false;
  const actual = resultOf(i);
  // Settled below, so that a pattern neither can finish does not stop this check.
  if (request.op === 'search' && actual.error?.Limit?.resource === 'work') {
    exhausted.push({name, request});
    return;
  }
  LONG.start(request);
  const expected = LONG.restore((reference[request.op] ?? (request => execute(api, request)))(request));
  long += LONG.seen.size > 0;
  // One value spelled in two ways, which the stand-ins cannot tell apart.
  assert.ok(!LONG.mixed);
  if (request.op === 'parse' && hasProto) {
    prototypes++;
    expected.value = LONG.restore(ownPropertyValue(request.input));
  }
  repaired += expected.diagnostics?.length > 0;
  decoded += expected.diagnostics?.[0]?.kind === 'escaped-quotes';
  changed += expected.diffs?.length > 1;
  refused += expected.refused === true;
  found += expected.matches?.length > 0;
  invalid += expected.error?.type === 'InvalidPatternError';
  // Only a pattern with a character inserted can have two groups of one name.
  const reason = result => String.fromCharCode(...result.error?.message_utf16 ?? []);
  if (request.damaged && [actual, expected].some(it => reason(it).endsWith('Duplicate capture group name'))) {
    repeated++;
    return;
  }
  assert.deepEqual(actual, expected, `${name}: ${JSON.stringify(request)}`);
});
// Where the reference answers in time, so must we at the usual limit, unless it was slow
// too. If it quickly finds nothing, V8 may have seen that without trying, which it does in
// more ways than the one above. That proves nothing, so few such cases are allowed. Work
// that is counted several times over is not noticed here; unit tests check that.
const quick = exhausted.map(({name, request}) => ({name, request, expected: inTime(request)})).filter(({expected}) => expected);
let settled = 0, unproven = 0;
if (quick.length) run(quick.map(({request}) => ({...request, options: {...request.options, maxWork: 1e9}}))).forEach((line, i) => {
  const {name, request, expected: {result, elapsed}} = quick[i];
  const actual = JSON.parse(line);
  if (actual.error?.Limit?.resource === 'work') {
    if (elapsed > 200) return;
    if (result.matches.length === 0) return void unproven++;
  }
  assert.deepEqual(actual, result, `${name}: ${JSON.stringify(request)}`);
  settled++;
});
assert.ok(unproven * 1000 < found, `${unproven} searches reach the work limit where the reference finds nothing at once`);
// A run that never reached the interesting paths would prove nothing.
assert.ok([repaired, decoded, prototypes, long, changed, refused, found, invalid].every(seen => seen > 0));
console.log(`Differential: ${requests.length} comparisons passed ${wasm ? 'in WebAssembly ' : ''}(seed ${seed}; ${repaired} with repairs, ` +
  `${decoded} decoded escaped documents, ${prototypes} __proto__ values under E-001, ${long} with long numbers under E-004, ` +
  `${changed} pairs with several changes, ${refused} refused patches, ${found} searches with matches, ` +
  `${invalid} invalid patterns, ${repeated} skipped for a repeated group name, ${exhausted.length} at the first work limit, of which ${settled} settled, ` +
  `${unproven} unproven and ${exhausted.length - settled - unproven} slow in both)`);
