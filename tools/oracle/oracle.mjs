/** Direct execution of pinned upstream pure functions; no source files copied/edited. */
import { build } from 'esbuild';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
export const reference = JSON.parse(readFileSync(resolve(here, 'upstream.json'), 'utf8'));
export const units = s => Array.from({length: s.length}, (_, i) => s.charCodeAt(i));

export function verifyReference(root) {
  const sha = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], {encoding:'utf8'}).trim();
  if (sha !== reference.commit) throw new Error('Upstream commit mismatch; refusing generation');
  const dirty = execFileSync('git', ['-C', root, 'status', '--porcelain', '--untracked-files=no'], {encoding:'utf8'});
  if (dirty.trim()) throw new Error('Upstream tracked files changed; refusing generation');
}

export async function loadReference(root = process.env.JSONBRO_UPSTREAM || resolve(here, '../../../JSONBro')) {
  verifyReference(root);
  const modules = {
    parser: 'engine/recovering-parser', sink: 'engine/parse-sink', tokenizer: 'engine/tokenizer',
    pretty: 'engine/pretty-sink', lines: 'engine/line-index',
    nodes: 'engine/node-view', paths: 'engine/path-index',
    search: 'engine/document-search', graph: 'engine/graph-layout',
    diff: 'diff', align: 'array-align', formatter: 'formatter',
    visual: 'views/visual-view'
  };
  const contents = Object.entries(modules).map(([name, path]) =>
    `import * as ${name} from ${JSON.stringify(resolve(root, 'src/webview', path+'.ts'))};\nexport {${name}};`).join('\n');
  const result = await build({stdin:{contents, resolveDir:root, loader:'ts'}, bundle:true,
    format:'esm', platform:'node', write:false, logLevel:'silent'});
  return import('data:text/javascript;base64,'+Buffer.from(result.outputFiles[0].text).toString('base64'));
}

// A flat, typed value wire format distinguishes Infinity, -0, undefined, object
// order and lone UTF-16 surrogates without depending on JSON's lossy number encoding.
export function valueWire(value) {
  const nodes = [], pending = [{value, id:0}];
  nodes.push(null);
  while (pending.length) {
    const {value:v, id} = pending.pop();
    const kind = v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v;
    if (kind === 'array' || kind === 'object') {
      const entries = [];
      const keys = kind === 'array' ? Array.from({length:v.length},(_,i)=>String(i)) : Object.keys(v);
      for (const key of keys) {
        const child = nodes.length; nodes.push(null);
        entries.push(kind === 'array' ? child : [units(key),child]);
        pending.push({value:v[key],id:child});
      }
      nodes[id] = {kind, entries};
      const prototype = Object.getPrototypeOf(v);
      if (prototype === null) nodes[id].prototype = null;
      else if (prototype !== Object.prototype && prototype !== Array.prototype) {
        const child = nodes.length; nodes.push(null);
        nodes[id].prototype = child;
        pending.push({value:prototype,id:child});
      }
    } else if (kind === 'string') nodes[id] = {kind, utf16:units(v)};
    else if (kind === 'number') nodes[id] = {kind, spelling:Object.is(v,-0)?'-0':String(v)};
    else if (kind === 'boolean') nodes[id] = {kind,value:v};
    else nodes[id] = {kind}; // null/undefined/function; function contents are out of scope.
  }
  return nodes;
}
const diagnosticsWire = ds => ds.map(({message,...d})=>({...d,message_utf16:units(message)}));
function diffWire(ds) {
  return ds.map(d => {
    const item = {type:d.type,path_utf16:d.path.map(units)};
    if (d.kinds) item.kinds=d.kinds;
    if (Object.hasOwn(d,'arrayAnchor')) item.arrayAnchor=d.arrayAnchor;
    for (const key of ['oldValue','newValue']) if (Object.hasOwn(d,key)) item[key]=valueWire(d[key]);
    return item;
  });
}

// Explicit error projection excludes host paths/stacks while retaining source error type.
export const errorWire = error => ({type:error?.constructor?.name??typeof error,
  message_utf16:units(error instanceof Error?error.message:String(error))});
const observe = fn => { try { return fn(); } catch(error) { return {error:errorWire(error)}; } };

function modelWire(api, request, parsed, parse) {
  const doc=parsed.value, q=request.queries??{}, options=request.options??request.config??{};
  const text=doc.text.slice(0,doc.text.length), total=doc.lines.lineCount;
  const all=Array.from({length:total},(_,line)=>line);
  const nodeLines=all.filter(line=>!api.lines.isCloserLine(doc.lines,line));
  const node=line=>{ const {key,...n}=api.nodes.nodeAt(doc,line); return {...n,key_utf16:units(key)}; };
  const path=line=>api.paths.pathForLine(doc,line).map(units);
  const folds=new api.lines.FoldState(doc.lines,options.hideClosers===false?{}:{alwaysHidden:api.lines.isCloserLine});
  const action=a=>{
    const line=()=>api.paths.lineForPath(doc,a.path);
    switch(a.op) {
      case 'observe': return null;
      case 'togglePath': return folds.toggle(line())??null;
      case 'exposePath': return folds.expose(line());
      case 'collapseBelowDepth': return folds.collapseBelowDepth(a.depth)??null;
      case 'collapseAll': return folds.collapseAll()??null;
      case 'expandAll': return folds.expandAll()??null;
      default: throw new Error('Unsupported fold action: '+a.op);
    }
  };
  if(request.op==='fold-model') {
    const states=(request.actions??[]).map(a=>{
      const returned=action(a);
      const state={action:a,returned,visibleCount:folds.visibleCount,hiddenRangeCount:folds.hiddenRangeCount,
        visibleLines:Array.from({length:folds.visibleCount},(_,row)=>folds.lineAt(row)),
        rows:all.map(line=>folds.rowAt(line)),collapsed:all.map(line=>folds.isCollapsed(line)),
        foldHiding:all.map(line=>folds.foldHiding(line))};
      if(q.window) state.window=Array.from({length:Math.max(0,Math.min(q.window.to,folds.visibleCount)-q.window.from)},
        (_,i)=>folds.lineAt(q.window.from+i));
      return state;
    });
    return {text,states};
  }
  if(request.op==='graph-model') {
    for(const a of request.actions??[]) action(a);
    return {budgets:(options.budgets??[]).map(budget=>{
      const layout=api.graph.layoutGraph(doc,folds,{budget});
      const result={budget,nodes:layout.nodes.map(({x,y,...node})=>node),edges:layout.edges,truncated:layout.truncated};
      if(q.depthThatFits) result.depthThatFits=api.graph.depthThatFits(doc.lines,budget);
      return result;
    })};
  }
  const result={text};
  if(q.allNodeViews) result.nodes=nodeLines.map(line=>node(line));
  if(q.nodeLines) result.nodeQueries=q.nodeLines.map(line=>({line,result:observe(()=>node(line))}));
  if(q.allLineMetadata) result.lines=Object.fromEntries(Object.entries(doc.lines.serialize()).map(
    ([key,value])=>[key,typeof value==='number'?value:Array.from(value)]));
  if(q.paths) result.pathQueries=q.paths.map(segments=>({path_utf16:segments.map(units),line:api.paths.lineForPath(doc,segments)}));
  if(q.pathForLines) result.linePaths=q.pathForLines.map(line=>({line,path_utf16:observe(()=>path(line))}));
  if(q.subtreeLines||q.allSubtrees) result.subtrees=(q.subtreeLines??nodeLines).map(line=>({line,result:observe(()=>api.nodes.subtreeText(doc,line))}));
  if(q.copyPaths) result.copyQueries=q.copyPaths.map(segments=>{
    const line=api.paths.lineForPath(doc,segments);
    return {path_utf16:segments.map(units),line,node:observe(()=>node(line)),subtree:observe(()=>api.nodes.subtreeText(doc,line))};
  });
  if(q.semanticValue) result.semanticValue=valueWire(parse(request.input).value);
  if(q.diagnostics) result.diagnostics=diagnosticsWire(parsed.diagnostics);
  return result;
}

export function execute(api, request) {
  const op = request.op || request.operation;
  const input = request.input ?? '';
  const options = request.options || request.config || {};
  const parse = text => api.parser.parseJson(text);
  const pretty = () => api.parser.parseInto(input, new api.pretty.PrettySink(options));
  if (op === 'parse') {
    const r=parse(input);
    return {value:valueWire(r.value), diagnostics:diagnosticsWire(r.diagnostics),
      structurallyRepaired:r.structurallyRepaired, lineStarts:r.lines.toArray()};
  }
  if (op === 'tokenize') {
    const scanner=new api.tokenizer.Tokenizer(input), tokens=[];
    for (;;) {
      const t=scanner.next();
      const item={kind:t.kind,start:t.start,end:t.end};
      if (Object.hasOwn(t,'value')) item.value=valueWire(t.value);
      if (Object.hasOwn(t,'text')) item.text_utf16=units(t.text);
      if (Object.hasOwn(t,'bare')) item.bare=t.bare;
      tokens.push(item);
      if(t.kind==='eof') break;
    }
    return {tokens,diagnostics:diagnosticsWire(scanner.getDiagnostics())};
  }
  if (['document-model','fold-model','graph-model'].includes(op)) {
    return modelWire(api, request, pretty(), parse);
  }
  if (op === 'format' || op === 'tree' || op === 'search' || op === 'graph') {
    const r=pretty(), doc=r.value;
    const text=doc.text.slice(0,doc.text.length);
    if (op==='format') return {text,diagnostics:diagnosticsWire(r.diagnostics),structurallyRepaired:r.structurallyRepaired};
    if (op==='search') return api.search.searchDocument(doc,request.term ?? '', options);
    const folds=new api.lines.FoldState(doc.lines,{alwaysHidden:api.lines.isCloserLine});
    if (request.collapseDepth !== undefined) folds.collapseBelowDepth(request.collapseDepth);
    for(const line of request.toggle || []) folds.toggle(line);
    if(op==='graph') {
      const layout=api.graph.layoutGraph(doc,folds,options);
      // Topology only; pixel geometry intentionally omitted from the core contract.
      return {nodes:layout.nodes.map(({x,y,...node})=>node),edges:layout.edges,
        truncated:layout.truncated};
    }
    const nodes=[];
    for(let line=0;line<doc.lines.lineCount;line++) if(!api.lines.isCloserLine(doc.lines,line)) {
      const {key,...node}=api.nodes.nodeAt(doc,line);
      nodes.push({...node,key_utf16:units(key),path_utf16:api.paths.pathForLine(doc,line).map(units),
        subtree:api.nodes.subtreeText(doc,line)});
    }
    return {text,nodes,queries:(request.paths||[]).map(path=>api.paths.lineForPath(doc,path)),
      visibleCount:folds.visibleCount,
      visibleLines:Array.from({length:folds.visibleCount},(_,i)=>folds.lineAt(i))};
  }
  if(op==='diff'||op==='patch'||op==='align'||op==='apply') {
    // Strict JSON for provided values; text inputs optionally use upstream repair.
    const oldValue=Object.hasOwn(request,'oldInput')?parse(request.oldInput).value:request.oldValue;
    const newValue=Object.hasOwn(request,'newInput')?parse(request.newInput).value:request.newValue;
    if(op==='align') return {steps:api.align.alignArrays(oldValue,newValue,options)};
    // Legacy requests used options.strictMode; explicit positional strictMode wins,
    // including false when options.strictMode is deliberately ignored upstream.
    const strict=Object.hasOwn(request,'strictMode')?request.strictMode:options.strictMode??false;
    const diffs=op==='apply'?request.diffs:
      api.diff.JSONDiff.compareJson(oldValue,newValue,request.path??[],strict,options);
    if(op==='diff') return {diffs:diffWire(diffs)};
    const selected=request.select?request.select.map(i=>diffs[i]):diffs;
    const before=Object.keys(Object.prototype);
    const result=api.diff.JSONDiff.applyDiffs(op==='apply'?request.original:oldValue,selected);
    const prototypeAdded=Object.keys(Object.prototype).filter(key=>!before.includes(key));
    return {diffs:diffWire(diffs),value:valueWire(result),prototypeAdded_utf16:prototypeAdded.map(units)};
  }
  return {unsupported:true,operation:op??null};
}

if (process.argv[1] && resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  try {
    const request=JSON.parse(readFileSync(0,'utf8'));
    const api=await loadReference();
    let result;
    if(request.captureError) {
      try { result=execute(api,request); }
      catch(error) { result={error:errorWire(error)}; }
    } else result=execute(api,request);
    console.log(JSON.stringify({upstream:reference.commit,result}));
    if(result.unsupported) process.exitCode=2;
  } catch(error) {
    console.error(JSON.stringify({error:error instanceof Error?error.message:String(error),upstream:reference.commit}));
    process.exitCode=1;
  }
}
