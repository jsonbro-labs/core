/** Deterministic analyst-candidate mapping; expectations always come from oracle.mjs. */
import { readFileSync, mkdirSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, resolve, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { reference } from './oracle.mjs';
const here=dirname(fileURLToPath(import.meta.url)), root=resolve(here,'../..');

export function mapCandidate(analyst, candidate) {
  const c=candidate, source=`tests/fixtures/analysis-${analyst}.json`;
  const id=analyst==='c'?`c-${c.id}`:c.id;
  const feature=c.feature??(analyst==='c'?(c.operation.includes('apply')||c.operation==='select'?'F-PATCH-001':'F-DIFF-001'):
    c.operation==='search'?'F-SEARCH-001':c.id.includes('jsonl')||c.id.includes('ndjson')?'F-INPUT-001':
    c.operation==='format'?'F-FORMAT-001':'F-PARSE-001');
  const fixture={id,feature,candidate:{source,id:c.id,status:'executable'}};
  if(analyst==='a') {
    fixture.request=c.operation==='search'?{op:'search',input:c.input,term:c.config.term,options:c.config.options}:
      {op:c.operation,input:c.input,options:c.config};
    if(c.id==='a-search-invalid') {
      fixture.request.captureError=true;
      fixture.expectError={type:'InvalidPatternError'};
      fixture.candidate.status='expected-error';
    }
  } else if(analyst==='b') {
    fixture.request={op:c.operation,input:c.input,options:c.config,queries:c.queries};
    if(c.actions) fixture.request.actions=c.actions;
    if(c.queries.allDisplayPaths||c.queries.copyPaths) {
      fixture.candidate.status='partial';
      fixture.candidate.gaps=[];
      if(c.queries.allDisplayPaths) fixture.candidate.gaps.push('formatPath is embedded in visual-view frontend module; display strings are not projected. Segment resolution and subtree queries execute directly.');
      if(c.queries.copyPaths) fixture.candidate.gaps.push('copyValue strips property prefix using private visual-view helper; core node preview, path and property-preserving subtree are observed, clipboard/value-stripping action is not executed.');
    }
  } else {
    if(c.operation==='select'||c.operation==='compare_text_with_limits') {
      fixture.candidate.status='excluded-frontend';
      fixture.candidate.reason=c.operation==='select'?
        'Selection state transitions and null-original guard live in DOM DiffView, outside exported pure JSONDiff; ordered raw patch selections are covered separately.':
        'Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff.';
      return fixture;
    }
    const op={compare:'diff',compare_text:'diff',compare_apply:'patch',apply:'apply',align:'align'}[c.operation];
    if(!op) throw new Error('Unclassified candidate operation: '+c.operation);
    fixture.request={op};
    if(c.operation==='apply') Object.assign(fixture.request,{original:c.original,diffs:c.diffs});
    else if(c.operation==='compare_text') Object.assign(fixture.request,{oldInput:c.old_text,newInput:c.new_text});
    else Object.assign(fixture.request,{oldValue:c.old,newValue:c.new});
    if(op!=='align'&&op!=='apply') fixture.request.strictMode=c.strict??false;
    if(c.path) fixture.request.path=c.path;
    if(c.options) fixture.request.options=c.options;
    if(c.selection) fixture.request.select=c.selection;
  }
  return fixture;
}

export function candidateFixtures() {
  return ['a','b','c'].flatMap(analyst=>{
    const source=JSON.parse(readFileSync(resolve(root,`tests/fixtures/analysis-${analyst}.json`),'utf8'));
    if((source.upstream_sha??source.upstreamSha)!==reference.commit) throw new Error('Candidate SHA mismatch');
    return source.cases.map(c=>({analyst,fixture:mapCandidate(analyst,c)}));
  });
}

if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  const check=process.argv.includes('--check'), fixtures=candidateFixtures();
  for(const {analyst,fixture} of fixtures) {
    const file=resolve(root,'tests/fixtures/candidates',analyst,fixture.id+'.json');
    const contents=JSON.stringify(fixture,null,2)+'\n';
    if(check) {
      if(!existsSync(file)||readFileSync(file,'utf8')!==contents) throw new Error('Candidate mapping differs: '+relative(root,file));
    } else { mkdirSync(dirname(file),{recursive:true}); writeFileSync(file,contents); }
  }
  const counts=Object.groupBy(fixtures,({fixture})=>fixture.candidate.status);
  console.log(`${check?'Verified':'Mapped'} ${fixtures.length} analyst candidates: `+
    Object.entries(counts).map(([status,items])=>`${status}=${items.length}`).join(', '));
}
