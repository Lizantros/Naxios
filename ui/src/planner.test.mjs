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
  assert.deepEqual(dependencies([fixture(0,'src/a.rs','fn x(){}')],{},[]).unknown,['src/a.rs'])
})
test('implementation, tests and supporting docs follow their matching area',()=>{
 const files=['ui/login.ts','tests/login.spec.ts','docs/login.md','server/billing.ts','tests/billing.test.ts','docs/billing.md','other.yaml']
 const blocks=files.map((f,i)=>fixture(i,f,'update'))
 assert.deepEqual(Object.values(assignments(blocks,[],true,new Map()).groups),['Frontend','Frontend','Frontend','Backend','Backend','Backend',''])
})
