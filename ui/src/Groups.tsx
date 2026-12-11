import { useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot, Issue } from './types'

type Block = { id:number, file:string, patch:string }
type Plan = {version:string,blocks:Block[]}
const words=(s:string)=>new Set(s.replace(/([a-z])([A-Z])/g,'$1 $2').toLowerCase().split(/[^\p{L}\d]+/u)
  .filter(w=>w.length>=3&&!['add','fix','the','and','for','new','when','with','from','this','return','const','let','var','function','class','src','use','git','file','test','user','into','true','false'].includes(w)))
function match(block:Block,issues:Issue[]){
  const changed=block.patch.split('\n').filter(line=>/^[+-][^+-]/.test(line)).join('\n')
  const text=block.file+' '+changed
  const tokens=words(text)
  const ranked=issues.map(issue=>{
    const direct=text.toUpperCase().split(/[^A-Z0-9-]/).includes(issue.id.toUpperCase())
    const hits=[...words(issue.title+' '+issue.labels.join(' '))].filter(w=>tokens.has(w))
    return {id:issue.id,score:direct?100:hits.length,reason:direct?'Issue ID in change':hits.join(', ')}
  }).sort((a,b)=>b.score-a.score)
  const first=ranked[0]
  if(!first||first.score<2||first.score===ranked[1]?.score)return {id:'',reason:'No clear match'}
  return first
}
function area(file:string){
  if(/^(ui|frontend|client|web)\/|\.(tsx|css|vue|jsx)$/.test(file))return 'Frontend'
  if(/^(crates|backend|server|api)\/|\.rs$/.test(file))return 'Backend'
  if(/^(docs)\/|\.md$/.test(file))return 'Documentation'
  return ''
}
export function Groups({snap,onStage}:{snap:AppSnapshot,onStage:(title:string,id:string)=>void}){
  const [plan,setPlan]=useState<Plan>()
  const [groups,setGroups]=useState<Record<number,string>>({})
  const [reasons,setReasons]=useState<Record<number,string>>({})
  const [busy,setBusy]=useState(false)
  const [error,report]=useState('')
  const issues=snap.issues.filter(i=>i.status!=='Done')
  const run=<T,>(action:string,a='',b='')=>invoke<T>('git_workspace',{projectId:snap.active_project_id,repoPath:snap.repo_path,action,a,b})
  async function scan(byArea:boolean){
    setBusy(true);report('');setPlan(undefined)
    try{
      const result=await run<Plan>('groups')
      const next:Record<number,string>={},why:Record<number,string>={}
      for(const block of result.blocks){
        const result=byArea?{id:area(block.file),reason:'Path and extension'}:match(block,issues)
        next[block.id]=result.id
        why[block.id]=result.reason
      }
      setGroups(next);setReasons(why);setPlan(result)
    }catch(e){report(String(e))}finally{setBusy(false)}
  }
  async function stage(group:string,blocks:Block[]){
    if(!plan)return
    setBusy(true);report('')
    try{
      await run('stage_group',plan.version,JSON.stringify(blocks.map(b=>b.id)))
      const issue=issues.find(i=>i.id===group)
      onStage(issue?issue.id+' '+issue.title:'Update '+group.toLowerCase(),issue?.id||'')
      setPlan(undefined)
    }catch(e){report(String(e))}finally{setBusy(false)}
  }
  const staged=snap.repo_status.files.some(f=>f.staged)
  return <details className="nx-workspace">
    <summary className="cursor-pointer font-semibold">Organize changes into commits</summary>
    <p className="my-3">Review unstaged changes to tracked files. Suggestions use local keywords or paths. New files stay in Changes. Rescanning replaces manual assignments.</p>
    <div className="nx-tools"><button disabled={busy} onClick={()=>scan(false)}>Match to issues</button><button disabled={busy} onClick={()=>scan(true)}>Split by area</button></div>
    {busy&&<p role="status">Working…</p>}
    {error&&<p role="alert">{error}</p>}
    {plan&&!plan.blocks.length&&<p>No unstaged tracked changes.</p>}
    {plan&&staged&&<p>Commit or unstage the current selection before staging a new group.</p>}
    {plan&&[...new Set(Object.values(groups))].map(group=>{
      const blocks=plan.blocks.filter(b=>groups[b.id]===group)
      const issue=issues.find(i=>i.id===group)
      const files=new Set(blocks.map(b=>b.file)).size
      return <section key={group} className="my-4">
        <div className="nx-tools"><strong>{group||'Unassigned'} {issue?.title}</strong>
          <span>{files} {files===1?'file':'files'} · {blocks.length} {blocks.length===1?'block':'blocks'}</span>
          {group&&<button disabled={busy||staged} onClick={()=>stage(group,blocks)}>Stage this group</button>}</div>
        {blocks.map(b=><details key={b.id} className="my-2">
          <summary className="cursor-pointer"><code>{b.file}</code> · {b.patch.split('\n')[0].slice(0,80)}</summary>
          <div className="nx-tools my-2"><span>{reasons[b.id]}</span>
            <select aria-label={'Assign block '+(b.id+1)} value={group} disabled={busy} onChange={e=>{setGroups({...groups,[b.id]:e.target.value});setReasons({...reasons,[b.id]:'Manual assignment'})}}>
              <option value="">Unassigned</option>
              {['Frontend','Backend','Documentation'].map(a=><option key={a}>{a}</option>)}
              {issues.map(i=><option key={i.id} value={i.id}>{i.id} · {i.title}</option>)}
            </select></div>
          <pre className="nx-patch">{b.patch}</pre>
        </details>)}
      </section>
    })}
  </details>
}
