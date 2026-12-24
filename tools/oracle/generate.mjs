import { readdirSync, readFileSync, mkdirSync, writeFileSync, existsSync } from 'node:fs';
import { resolve, dirname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
const here=dirname(fileURLToPath(import.meta.url)), root=resolve(here,'../..');
const check=process.argv.includes('--check');
let count=0, classified=0, expectedErrors=0;
function walk(directory) {
  for(const entry of readdirSync(directory,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name,'en'))) {
    const path=resolve(directory,entry.name);
    if(entry.isDirectory()) walk(path);
    else if(entry.name.endsWith('.json')) {
      const fixture=JSON.parse(readFileSync(path,'utf8'));
      if(!fixture.request) {
        if(path.includes('/candidates/')) {
          if(fixture.candidate?.status!=='excluded-frontend'||!fixture.candidate.reason)
            throw new Error('Unclassified candidate: '+relative(root,path));
          classified++;
        }
        continue; // Root analyst lists remain immutable source evidence.
      }
      const run=spawnSync(process.execPath,[resolve(here,'oracle.mjs')],{input:JSON.stringify(fixture.request),
        encoding:'utf8',timeout:15000,maxBuffer:32*1024*1024});
      if(run.status!==0) throw new Error(`Oracle failed ${relative(root,path)}: ${run.stderr}`);
      const output=JSON.parse(run.stdout);
      if(fixture.expectError) {
        if(output.result.error?.type!==fixture.expectError.type)
          throw new Error('Expected upstream error missing or changed: '+fixture.id);
        expectedErrors++;
      } else if(output.result.error) throw new Error('Unexpected captured error: '+fixture.id);
      const expected=JSON.stringify({id:fixture.id,feature:fixture.feature,...output},null,2)+'\n';
      const destination=resolve(root,'tests/golden',relative(resolve(root,'tests/fixtures'),path));
      if(check) {
        if(!existsSync(destination)||readFileSync(destination,'utf8')!==expected)
          throw new Error(`Golden differs: ${relative(root,destination)}`);
      } else {
        mkdirSync(dirname(destination),{recursive:true}); writeFileSync(destination,expected);
      }
      count++;
    }
  }
}
walk(resolve(root,'tests/fixtures'));
if(!count) throw new Error('No supported fixtures executed');
console.log(`${check?'Verified':'Generated'} ${count} direct-upstream goldens (${expectedErrors} expected errors); ${classified} explicit frontend exclusions`);
