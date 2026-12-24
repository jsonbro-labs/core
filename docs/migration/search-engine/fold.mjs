let all=''; for(let i=0;i<65536;i++) all+=String.fromCharCode(i);
const hits=p=>[...all.matchAll(new RegExp(p,'gi'))].map(m=>m.index); const out=[];
for(const c of [false,true]) for(let i=0;i<65536;i++){const h4=i.toString(16).padStart(4,'0'); const h=hits(c?`[\\u${h4}]`:`\\u${h4}`); if(h.length!==1||h[0]!==i) out.push(`${c} ${i} [${h.join(', ')}]`);}
for(const p of ["\\w","\\W","\\d","\\D","\\s","\\S",".","[a-z]","[^a-z]","[A-Z]","[\\w]","[^\\w]","[\\W]","[^\\W]","[\\u0000-\\u007f]","[^\\u0000-\\u007f]","[à-ÿ]","[^à-ÿ]","[α-ω]","[а-я]","(?=\\w)[^]","\\b[^]"]) out.push(`set ${p} [${hits(p).join(', ')}]`);
process.stdout.write(out.join('\n')+'\n');
