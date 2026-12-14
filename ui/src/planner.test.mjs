import test from 'node:test'
import assert from 'node:assert/strict'
import {area,assignments,dependencies,identity,match} from './planner.mjs'
const fixture=(id,file,code)=>({id,file,patch:'@@ -1 +12 @@\n+'+code+'\n'})
const issues=['Login session','Invoice export','Catalog search'].map((title,i)=>({id:'NX-'+(101+i),title,description:['refresh credentials','print receipt','product filter'][i],status:'Todo'}))
test('12 file fixture matches three issues with evidence',()=>{
  const blocks=issues.flatMap((issue,i)=>['src','tests','docs','api'].map((dir,j)=>fixture(i*4+j,dir+'/'+issue.title.split(' ')[0]+'.js',j===0?issue.id:issue.title.replace(' ','')+' '+issue.description)))
  const result=assignments(blocks,issues,false,new Map())
  const correct=blocks.filter(b=>result.groups[b.id]===issues[Math.floor(b.id/4)].id&&result.reasons[b.id])
  console.log('Synthetic top match accuracy',correct.length+'/'+blocks.length)
  assert.equal(correct.length,12)
  const manual=new Map([[identity(blocks[0]),'NX-102'],[identity(blocks[1]),'NX-103']])
  blocks[1].patch+='changed'
  const next=assignments(blocks,issues,false,manual)
  assert.equal(next.stale,1)
  assert.equal(next.groups[0],'NX-102')
  assert.equal(Object.keys(next.groups).length,12)
})
test('ambiguous and unrelated changes stay unassigned',()=>{
  assert.equal(match(fixture(0,'test.js','unrelated'),issues).id,'')
  assert.equal(match(fixture(0,'test.js','login session invoice export'),issues).id,'')
  assert.equal(area('ui/tests/login.spec.ts'),'Frontend')
  assert.equal(area('server/tests/login.spec.ts'),'Backend')
  assert.equal(area('config.yaml'),'')
})
test('imported symbol warnings follow order, exact path, alias and staged content',()=>{
  const consumer=fixture(0,'src/client/index.ts',"import { login as signIn } from '../auth'")
  const provider=fixture(1,'src/auth.ts','export function login() {}')
  const other=fixture(2,'other/auth.ts','export function login() {}')
  const groups={0:'ui',1:'api',2:'unrelated'}
  const blocks=[consumer,provider,other]
  const options=dependencies(blocks,groups,['ui','api'])
  assert.equal(options.warnings.length,1)
  assert.equal(options.warnings[0].provider,1)
  assert.match(options.warnings[0].message,/src\/auth.ts:12/)
  assert.deepEqual(dependencies(blocks,groups,['api','ui']).warnings,[])
  assert.deepEqual(dependencies(blocks,{...groups,1:'ui'},['ui']).warnings,[])
  const staged='diff --git a/src/client/index.ts b/src/client/index.ts\n+++ b/src/client/index.ts\n'+consumer.patch
  assert.equal(dependencies([provider,other],groups,['api'],staged).warnings.length,1)
  assert.equal(dependencies([other],groups,[],staged).warnings.length,0)
  assert.deepEqual(dependencies([fixture(0,'src/a.rs','use other::*;')],{},[]).unknown,['src/a.rs'])
})
test('implementation, tests and supporting docs follow their matching area',()=>{
 const files=['ui/login.ts','tests/login.spec.ts','docs/login.md','server/billing.ts','tests/billing.test.ts','docs/billing.md','other.yaml']
 const blocks=files.map((f,i)=>fixture(i,f,'update'))
 assert.deepEqual(Object.values(assignments(blocks,[],true,new Map()).groups),['Frontend','Frontend','Frontend','Backend','Backend','Backend',''])
})
test('changed callers follow existing aliases and exact modules across languages',()=>{
 for(const [caller,provider,imp,definition] of [
   ['lib/app.ts','lib/auth.ts',"import { authenticate as login } from './auth.js'",'export function authenticate() {}'],
   ['app/ui.py','app/auth.py','from .auth import authenticate as login','def authenticate():'],
   ['lib/src/ui.rs','lib/src/auth.rs','use crate::auth::authenticate as login;','pub fn authenticate() {}']
 ]){
   const blocks=[fixture(0,caller,'login()'),fixture(1,provider,definition),fixture(2,'other/'+provider,definition)]
   const context={[caller]:[imp]}
   const check=dependencies(blocks,{0:'a',1:'b'},['a','b'],'',context)
   assert.equal(check.warnings.length,1,caller)
   assert.equal(check.warnings[0].provider,1)
   assert.equal(dependencies(blocks,{0:'a',1:'b'},['b','a'],'',context).warnings.length,0)
 }
})
test('a staged call uses index imports even when the working copy points elsewhere',()=>{
  const staged='diff --git a/ui.py b/ui.py\n--- a/ui.py\n+++ b/ui.py\n@@ -1 +5 @@\n+login()\n'
  const context={'ui.py':['from other import login'],':ui.py':['from auth import login']}
  const result=dependencies([fixture(0,'auth.py','def login():')],{0:'b'},['b'],staged,context)
  assert.equal(result.warnings.length,1)
  assert.match(result.warnings[0].message,/ui.py:5 imports login before auth.py:12/)
})
test('renamed export links its new consumer and revalidates after reorder or edits',()=>{
  const changed={id:1,file:'src/auth.ts',patch:'@@ -1 +1 @@\n-export function oldName() {}\n+export function login() {}'}
  const caller=fixture(0,'src/ui.ts',"import {login} from './auth'")
  const groups={0:'UI',1:'API'}
  const review=order=>dependencies([caller,changed],groups,order)
  assert.equal(review(['UI','API']).warnings.length,1)
  assert.equal(review(['API','UI']).warnings.length,0)
  const original=identity(changed)
  changed.patch+='\n+// revised'
  assert.notEqual(identity(changed),original)
  assert.equal(review(['UI','API']).warnings.length,1)
  assert.deepEqual(dependencies([fixture(0,'src/app.js',"const x = import('./auth')")],{},[]).unknown,['src/app.js'])
})
test('06.2 sixty-sample labeled fixture meets >=90% precision and 0% orphan auto-assignment',()=>{
  const labeledIssues=[
    {id:'NX-201',title:'OAuth token refresh',description:'oauth credentials session expiry',status:'Todo'},
    {id:'NX-202',title:'Billing invoice PDF',description:'invoice receipt taxation totals',status:'Todo'},
    {id:'NX-203',title:'Catalog search filter',description:'catalog product facet ranking',status:'Todo'},
    {id:'NX-204',title:'Webhook retry queue',description:'webhook backoff delivery deadletter',status:'Todo'},
  ]
  const samples=[]
  // 40 labeled positive samples (10 per issue)
  for(let i=0;i<40;i++){
    const target=labeledIssues[i%4]
    const kw=target.title.split(' ')[0].toLowerCase()
    samples.push({block:fixture(i,`src/${kw}/mod_${i}.ts`,`${target.title} ${target.description}`),expected:target.id})
  }
  // 20 ambiguous or orphan samples (10 unrelated orphans + 10 tied multi-issue ambiguous)
  for(let i=40;i<50;i++){
    samples.push({block:fixture(i,`misc/chore_${i}.txt`,'whitespace formatting copyright header'),expected:''})
  }
  for(let i=50;i<60;i++){
    samples.push({block:fixture(i,`shared/tie_${i}.ts`,'OAuth token refresh Billing invoice PDF'),expected:''})
  }
  let assignedCorrect=0, assignedTotal=0, orphanAutoAssigned=0
  for(const s of samples){
    const pred=match(s.block,labeledIssues).id
    if(s.expected===''){
      if(pred!=='') orphanAutoAssigned++
    }else if(pred!==''){
      assignedTotal++
      if(pred===s.expected) assignedCorrect++
    }
  }
  const precision=assignedTotal>0?assignedCorrect/assignedTotal:0
  console.log(`06.2 benchmark: precision=${(precision*100).toFixed(1)}% (${assignedCorrect}/${assignedTotal}), orphan_auto=${orphanAutoAssigned}/20`)
  assert(precision>=0.9,`Expected >=90% precision, got ${precision}`)
  assert.equal(orphanAutoAssigned,0,'Orphans and ambiguous blocks must never auto-assign')
})
