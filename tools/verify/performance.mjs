/**
 * Speed of the Rust library and of the pinned TypeScript on the same documents, as a
 * Markdown table. Run it on an otherwise idle machine.
 *
 *   cargo build --release --example bench
 *   node --expose-gc tools/verify/performance.mjs [megabytes] [rounds]
 */
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import os from 'node:os';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadReference } from '../oracle/oracle.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const binary = resolve(root, 'target/release/examples/bench' + (process.platform === 'win32' ? '.exe' : ''));
const [megabytes = 12, rounds = 10] = process.argv.slice(2).map(Number);
assert.ok(globalThis.gc, 'run node with --expose-gc, or old garbage counts as work');
const output = (command, ...args) => execFileSync(command, args, {cwd: root, encoding: 'utf8'}).trim();
const run = (...args) => execFileSync(binary, args.map(String), {encoding: 'utf8', maxBuffer: 1024 ** 3, stdio: ['ignore', 'pipe', 'inherit']});

const rust = new Map(run(megabytes, rounds).trimEnd().split('\n').map(line => {
  const [name, first, median, asked, kept] = line.split('\t');
  return [name, {first, median, asked, kept}];
}));

const api = await loadReference();
const [text, damaged, changed] = ['', 'damaged', 'changed'].map(kind => run('document', megabytes, kind));
const reference = new Map();
function measure(name, work) {
  const times = [];
  let result;
  for (let round = 0; round < rounds; round++) {
    result = undefined;
    globalThis.gc();
    const start = performance.now();
    result = work();
    times.push(performance.now() - start);
  }
  const first = times[0];
  times.sort((a, b) => a - b);
  reference.set(name, {first, median: times[times.length >> 1]});
  return result;
}
const pretty = source => api.parser.parseInto(source, new api.pretty.PrettySink({indent: 2})).value;
const document = measure('parse and format', () => pretty(text));
const old = measure('parse to a value', () => api.parser.parseInto(text, new api.sink.ValueSink()).value);
measure('repair and format', () => pretty(damaged));
let folds = measure('open a view', () => new api.lines.FoldState(document.lines, {alwaysHidden: api.lines.isCloserLine}));
measure('collapse all', () => folds.collapseBelowDepth(1));
measure('search text', () => api.search.searchDocument(document, 'user 99', {}));
measure('search regex', () => api.search.searchDocument(document, 'user \\d*77\\b', {regex: true}));
const fresh = api.parser.parseInto(changed, new api.sink.ValueSink()).value;
const changes = measure('compare', () => api.diff.JSONDiff.compareJson(old, fresh, [], false));
measure('apply', () => api.diff.JSONDiff.applyDiffs(old, changes));
assert.ok(changes.length > 0);

const [cpu] = os.cpus();
const uncommitted = output('git', 'status', '--porcelain', '--', 'crates') ? ' with uncommitted changes' : '';
console.log(`${megabytes} MB, ${rounds} rounds, ${cpu.model}, ${os.totalmem() / 2 ** 30} GB, ${os.platform()} ${os.release()},`);
console.log(`load ${os.loadavg()[0].toFixed(1)}, Node ${process.version}, ${output('rustc', '--version')}, release profile,`);
console.log(`commit ${output('git', 'rev-parse', '--short', 'HEAD')}${uncommitted}\n`);
const cell = (value, digits = 1) => value === undefined ? '' : (+value).toFixed(value < 0.1 ? 3 : digits);
console.log('| Part | Rust median, ms (first) | MB/s | Asked for, MB | Kept, MB | TypeScript median, ms (first) |\n|---|---|---|---|---|---|');
for (const name of new Set([...rust.keys(), ...reference.keys()])) {
  const ours = rust.get(name), theirs = reference.get(name);
  const times = side => side ? `${cell(side.median)} (${cell(side.first)})` : '';
  // Only these go through the whole document.
  const whole = /parse|repair|format|minify|value|search|compare|apply/.test(name);
  console.log(`| ${name} | ${times(ours)} | ${ours && whole ? cell(megabytes * 1000 / ours.median, 0) : ''} | ${ours?.asked ?? ''} | ${ours?.kept ?? ''} | ${times(theirs)} |`);
}
