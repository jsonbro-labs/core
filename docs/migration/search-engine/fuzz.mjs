import {spawnSync} from 'node:child_process';
const [,,N,seedArg,which='fix',show='6']=process.argv; let seed=+seedArg>>>0;
const r=n=>{seed=(Math.imul(seed^seed>>>15,2246822519)+0x9e3779b9)>>>0; let x=seed^seed>>>13; x=Math.imul(x,3266489917)>>>0; return ((x^x>>>16)>>>0)%n}; const pick=a=>a[r(a.length)];
const CH=['a','b','c','A','B','k','K','s','S','i','I','0','1','7','_','-',' ','"',':',',','é','É','ß','ſ','ı','İ','\u212a','σ','ς','Σ','µ','\u2028','\n','\u00a0','\ud83d','\ude00','😀','ǅ','ᾳ','x','u'];
const ATOM=['.','\\d','\\D','\\w','\\W','\\s','\\S','\\b','\\B','^','$','[^]','[]','\\0','\\n','\\t','\\cA','\\c','\\x41','\\x4','\\u0061','\\u006','\\u{61}','\\k','\\-','\\/','\\_','\\8','\\08','\\101','\\377','\\400','\\p{L}','\\P','\\q',']','{','}','{1','{,2}','a{,2}','\\ud83d\\ude00','\\"','\\$','\\.'];
const CLS=['\\d','\\w','\\W','\\s','\\S','\\D','\\b','\\B','\\-','a-c','A-Z','a-z','0-9','\\0','\\1','\\12','\\cA','\\c','\\c1','\\c_','\\x61','\\u0061','\\u','\\]','\\\\','^','-','.','$','\\w-a','a-\\d','\\d-','--0','à-ÿ','Α-Ω','\\ud83d','\\k','[','&&'];
const Q=['*','+','?','*?','+?','??','{2}','{0}','{1,}','{1,2}','{0,1}?','{2,3}?','{0,0}'];
function cls(){let s=r(3)?'[':'[^'; for(let i=r(4)+1;i--;) s+=r(2)?pick(CLS):pick(CH).replace(/[\]\\]/g,'\\$&'); return s+']';}
let names=0; const NAMES=['n','m','é','$'];
function atom(d){const k=r(d>0?20:9); if(k<4) return pick(CH).replace(/[$^*+?.(){}|[\]\\]/g,'\\$&'); if(k<6) return pick(ATOM); if(k<8) return cls(); if(k<9) return pick(['\\1','\\2','\\3','\\k<n>','\\k<m>']);
 const b=alt(d-1); return pick(['(','(','(','(?:','(?:','(?=','(?!','(?<=','(?<!','(?<n>','(?<m>','(?i:','(?-i:'])+b+')';}
function seq(d){let s=''; for(let i=r(4);i>=0;i--){s+=atom(d); if(r(3)===0) s+=pick(Q);} return s;}
function alt(d){let s=r(12)?seq(d):''; for(let i=r(5)?0:r(2)+1;i--;) s+='|'+(r(8)?seq(d):''); return s;}
const subject=p=>{let s=''; for(let i=r(14);i--;) s+=r(4)&&p.length?p[r(p.length)]:pick(CH); return s;};
const units=s=>Array.from({length:s.length},(_,i)=>s.charCodeAt(i));
const cases=[]; for(let i=0;i<+N;i++){let p=alt(3); if(r(12)===0){const at=r(p.length+1); p=p.slice(0,at)+pick(['(',')','[',']','{','}','*','?','\\','|','<','>'])+p.slice(at);} cases.push({p,i:r(3)>0,s:[subject(p),subject(p),subject(p),subject(p)]});}
const find=(re,l)=>{const o=[];re.lastIndex=0;let m;while((m=re.exec(l))!==null){if(m[0].length===0){re.lastIndex++;continue;}o.push([m.index,m.index+m[0].length]);}return o;};
const want=cases.map(c=>{let re;try{re=new RegExp(c.p,c.i?'gi':'g')}catch(e){return{error:e.message.split(': ').pop()}}return c.s.map(l=>find(re,l));});
const got=spawnSync('./target/release/run',[which],{input:cases.map(c=>JSON.stringify({p:units(c.p),i:c.i,s:c.s.map(units)})).join('\n'),maxBuffer:1<<30,timeout:40000});
if(got.error){const n=got.stdout.toString().split('\n').length-1; console.log(which,'stuck on',JSON.stringify(cases[n]));process.exit(1)} const lines=got.stdout.toString().trim().split('\n').map(JSON.parse);
const kinds={}; let ok=0,valid=0,matches=0; cases.forEach((c,k)=>{const w=want[k],g=lines[k]; if(!w.error){valid++; matches+=w.flat().length;} let t; if(g==='panic')t='panic'; else if(g==='limit')t='over 2 million steps'; else if(!!w.error!==!!g.error)t=w.error?'accepts what JS rejects: '+w.error:'rejects what JS accepts: '+g.error; else if(!w.error&&JSON.stringify(w)!==JSON.stringify(g))t='different ranges'; if(!t){ok++;return;} (kinds[t]??=[]).push([c,w,g]);});
console.log(`${which} seed ${seedArg}: ${ok}/${cases.length} agree, ${valid} valid in JS, ${matches} matches`);
for(const [t,l] of Object.entries(kinds)){console.log(` ${l.length} ${t}`); l.sort((a,b)=>a[0].p.length-b[0].p.length); for(const [c,w,g] of l.slice(0,+show)){const j=w.error?-1:w.findIndex((x,i)=>JSON.stringify(x)!==JSON.stringify(g[i])); console.log('   ',c.i?'gi':'g ',JSON.stringify(c.p),j>=0&&!g.error?`${JSON.stringify(c.s[j])} js ${JSON.stringify(w[j])} rust ${JSON.stringify(g[j])}`:'');}}

if(process.env.SHRINK){const {execFileSync}=await import('node:child_process');
const test=(c)=>{let re;try{re=new RegExp(c.p,c.i?'gi':'g')}catch{return null} const t0=performance.now(); const w=find(re,c.s[0]); if(performance.now()-t0>200) return null; const g=JSON.parse(execFileSync('./target/release/run',[which],{input:JSON.stringify({p:units(c.p),i:c.i,s:[units(c.s[0])]})})); if(g.error) return null; if(g==='limit') return ['limit',w]; return JSON.stringify(g[0])!==JSON.stringify(w)?['ranges',w,g[0]]:null;};
for(const t of ['over 2 million steps','different ranges']) for(const [c0,w,g] of kinds[t]??[]){let best=null; for(const s of c0.s){const c={...c0,s:[s]}; const v=test(c); if(v){best=[c,v];break;}} if(!best) continue; const kind=best[1][0];
 for(let changed=true;changed;){changed=false; for(const n of [12,6,3,2,1]) for(const key of ['p','s']) for(let i=0;;i++){const c=best[0]; const v=key==='p'?c.p:c.s[0]; if(i+n>v.length)break; const nv=v.slice(0,i)+v.slice(i+n); const d=key==='p'?{...c,p:nv}:{...c,s:[nv]}; const r=test(d); if(r&&r[0]===kind){best=[d,r];changed=true;i--;}}}
 console.log('  MIN',best[0].i?'gi':'g ',JSON.stringify(best[0].p),'on',JSON.stringify(best[0].s[0]),JSON.stringify(best[1]));}}
