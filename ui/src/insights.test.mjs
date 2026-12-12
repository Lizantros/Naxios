import {test} from 'node:test'
import assert from 'node:assert/strict'
import {nextWeek,parseRequest,report,rank} from './insights.mjs'
const issues=['Login','Auth','Payment','Logout','Done'].map((title,id)=>({id,title,labels:['bug'],status:id===4?'Done':'Todo'}))
test('local calendar across year boundary and DST',()=>{
  assert.equal(nextWeek(new Date(2026,11,27,23)),'2026-12-28 – 2027-01-03')
  assert.equal(nextWeek(new Date(2026,2,23)),'2026-03-30 – 2026-04-05')
  assert.deepEqual(parseRequest("next week's authentication sprint",issues).items.map(i=>i.id),[0,1])
})
test('ambiguous assignment preserves all candidates and requires a decision',()=>{
  const p=parseRequest('Assign three bugs to Codex',issues)
  assert.equal(p.items.length,4)
  assert.equal(p.count,3)
  assert.equal(parseRequest('Assign three bugs to Codex in another project',issues),null)
})
test('history ranking preserves evidence',()=>{
  const p=parseRequest('What broke login since v1.2.3?',issues)
  assert.equal(p.tag,'v1.2.3')
  assert.deepEqual(rank([{subject:'docs'},{subject:'Login fixes'}],p.topic).map(c=>c.hits),[['login'],[]])
})
test('skips excluded, missing and empty reports distinct',()=>{
  const result={pass:97,fail:3,skip:2,rate:97}
  assert.deepEqual(report('test result: FAILED. 97 passed; 3 failed; 2 ignored;'),result)
  assert.deepEqual(report('# pass 97\n# fail 3\n# skipped 2'),result)
  assert.equal(report('no summary'),null)
  assert.equal(report('ℹ pass 0\nℹ fail 0\nℹ skipped 1').rate,null)
})
import {inactiveIssues} from './insights.mjs'
test('inactivity uses the selected calendar across DST, excluding unknown and closed issues',()=>{
 const times={0:Date.parse('2026-03-28T23:30:00Z')/1000,4:10}
 const now=Date.parse('2026-03-29T22:15:00Z')
 const local=inactiveIssues(issues,times,1,'Europe/Zurich',now)
 assert.equal(local.rows.length,1)
 assert.equal(local.rows[0].days,1)
 assert.equal(local.missing.length,3)
 assert.equal(inactiveIssues(issues,times,1,'America/New_York',Date.parse('2026-03-29T00:30:00Z')).rows.length,0)
 assert.equal(inactiveIssues(issues,times,2,'Europe/Zurich',now).rows.length,0)
})
