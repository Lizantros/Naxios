import assert from 'node:assert/strict'
import test from 'node:test'
import {layout} from './graph.mjs'
const rows=[['merge','a b c'],['a','root'],['b','root'],['c','root'],['root','']]
test('an octopus merge connects every parent once',()=>{
  const graph=layout(rows)
  assert.deepEqual(graph[0].edges,[[0,0],[0,1],[0,2]])
  assert.deepEqual(graph.slice(1).map(g=>g.col),[0,1,1,0])
  assert.deepEqual(graph.at(-1).edges,[])
})
test('paging preserves lanes and merge edges',()=>{
  for(let i=1;i<rows.length;i++) assert.deepEqual(layout(rows.slice(0,i)),layout(rows).slice(0,i))
})
