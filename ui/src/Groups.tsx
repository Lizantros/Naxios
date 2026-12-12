import { useEffect, useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot } from './types'
import { assignments, dependencies, identity } from './planner.mjs'

type Block={id:number,file:string,patch:string,kind:string,binary:boolean,identity:string}
type Plan={version:string,branch:string,blocks:Block[],incomplete:string[],staged:string|null,imports:Record<string,string[]>}
type Review={branch:string,head:string,steps:{message:string,tree:string,patch:string}[]}
type Isolated={review:Review,branch:string,destination:string}
const areas=['Frontend','Backend','Documentation']

export function Groups({snap,onStage,onRefresh,split}:{split:number,snap:AppSnapshot,onStage:(title:string,id:string)=>void,onRefresh:()=>void}){
  const [plan,setPlan]=useState<Plan>()
  const [retry,resume]=useState(false)
  const [review,preview]=useState<Review>()
  const [isolated,inspect]=useState<Isolated>()
  const [groups,setGroups]=useState<Record<number,string>>({})
  const [reasons,explain]=useState<Record<number,string>>({})
  const [manual,remember]=useState(new Map<string,string>())
  const [order,reorder]=useState<string[]>([])
  const [messages,edit]=useState<Record<string,string>>({})
  const [include,toggle]=useState(false)
  const [override,justify]=useState('')
  const [busy,wait]=useState(false)
  const [error,report]=useState('')
  const [notice,tell]=useState('')
  const issues=snap.issues.filter(i=>i.status!=='Done'&&i.project_id===snap.active_project_id)
  const run=<T,>(action:string,a='',b='')=>invoke<T>('git_workspace',{projectId:snap.active_project_id,repoPath:snap.repo_path,action,a,b})
  const items=(g:string)=>plan?.blocks.filter(b=>groups[b.id]===g)||[]
  const title=(g:string)=>issues.find(i=>i.id===g)?.title
  const message=(g:string)=>messages[g]??(title(g)?g+' '+title(g):areas.includes(g)?'Update '+g.toLowerCase():'')
  function invalidate(){resume(false);preview(undefined);inspect(undefined);justify('');report('');tell('')}
  async function scan(byArea:boolean){
    invalidate();wait(true);setPlan(undefined)
    try{
      const result=await run<Plan>('groups',include?'include':'')
      const next=assignments(result.blocks,issues,byArea,manual)
      setGroups(next.groups);explain(next.reasons);remember(next.kept);setPlan(result)
      const active=[...new Set<string>(Object.values(next.groups))].filter(Boolean)
      reorder([...order.filter(g=>active.includes(g)),...active.filter(g=>!order.includes(g))])
      if(next.stale)tell(next.stale+' previous assignments changed or disappeared. Review new suggestions.')
    }catch(e){report(String(e))}finally{wait(false)}
  }
  const panel=useRef<HTMLDetailsElement>(null)
  const requested=useRef(0)
  useEffect(()=>{
    if(!split||split===requested.current||busy)return
    requested.current=split
    panel.current.open=true
    panel.current.scrollIntoView({block:'nearest'})
    void scan(true)
  },[split,busy])
  function assign(block:Block,group:string){
    invalidate()
    setGroups({...groups,[block.id]:group})
    explain({...reasons,[block.id]:'Manual assignment'})
    remember(new Map(manual).set(identity(block),group))
    const next=order.filter(g=>g!==groups[block.id]||items(g).length>1)
    reorder(group&&!next.includes(group)?[...next,group]:next)
  }
  function resolveWarning(w){
    const block=plan.blocks.find(b=>b.id===w.provider)
    if(w.caller<0)return stage([block],'')
    if(w.group)return assign(block,w.group)
    const caller=plan.blocks.find(b=>b.id===w.caller)
    let n=1;while(options.includes('Draft '+n))n++
    const group=groups[block.id]||'Draft '+n
    invalidate()
    setGroups({...groups,[block.id]:group,[caller.id]:group})
    remember(new Map(manual).set(identity(block),group).set(identity(caller),group))
    explain({...reasons,[block.id]:'Dependency pair',[caller.id]:'Dependency pair'})
    if(!order.includes(group))reorder([...order,group])
  }
  function move(index:number,delta:number){
    invalidate()
    const next=order.slice()
    next.splice(index+delta,0,...next.splice(index,1))
    reorder(next)
  }
  const staged=!!plan?.staged||plan?.staged===null||snap.repo_status.files.some(f=>f.staged)
  const checks=useMemo(()=>dependencies(plan?.blocks||[],groups,order,plan?.staged,plan?.imports),[plan,groups,order])
  const blocked=checks.warnings.length>0&&!override.trim()
  const invalid=order.some(g=>!items(g).length||!message(g).trim())
  async function stage(blocks:Block[],group:string){
    if(!plan)return
    wait(true);report('')
    try{
      await run('stage_group',plan.version,JSON.stringify(blocks.map(b=>b.id)))
      if(group)onStage(message(group),title(group)?group:'')
      else onRefresh()
      setPlan(undefined);invalidate();tell('Staged '+blocks.length+' blocks. Rescan to review the remaining work.')
    }catch(e){report(String(e))}finally{wait(false)}
  }
  async function isolate(group:string){
    if(!plan)return
    wait(true);report('')
    try{
      const draft={label:group.replace(/[^a-z0-9-]/gi,'-'),message:message(group),ids:items(group).map(b=>b.id)}
      const result=await run<Isolated>('draft_preview',plan.version,JSON.stringify(draft))
      inspect(result);preview(result.review)
    }catch(e){report(String(e))}finally{wait(false)}
  }
  async function prepare(){
    if(!plan)return
    wait(true);report('')
    try{
      const drafts=order.map(g=>({message:message(g),ids:items(g).map(b=>b.id)}))
      inspect(undefined);preview(await run<Review>('sequence_preview',plan.version,JSON.stringify(drafts)))
    }catch(e){report(String(e))}finally{wait(false)}
  }
  async function commit(){
    if(!review)return
    let keep=false
    wait(true);report('')
    try{
      if(isolated){
        const result=await run<Isolated>('prepare_draft',JSON.stringify(isolated))
        tell('Staged in '+result.destination+'. The original changes remain here.')
        inspect(undefined);return
      }
      const result=await run<{commits:string[],backup:string}>(retry?'resume_sequence':'commit_sequence',JSON.stringify(review))
      tell('Committed locally · '+result.commits.map(id=>id.slice(0,8)).join(', ')+' · Backup '+result.backup.slice(0,8))
      remember(new Map());edit({});reorder([])
    }catch(e){keep=retry||String(e).includes('Retry available');resume(keep);report(String(e))}finally{if(!keep){resume(false);preview(undefined);setPlan(undefined)}wait(false);onRefresh()}
  }
  const options=Array.from(new Set([...order,...areas,...issues.map(i=>i.id)]))
  return <details ref={panel} className="nx-workspace">
    <summary className="cursor-pointer font-semibold">Organize changes into commits</summary>
    <p>Review local suggestions. Each block belongs to one draft. Unassigned changes stay local.</p>
    <div className="nx-tools">
      <button disabled={busy} onClick={()=>scan(false)}>Match to issues</button>
      <button disabled={busy} onClick={()=>scan(true)}>Split by area</button>
      <label><input type="checkbox" disabled={busy} checked={include} onChange={e=>{toggle(e.target.checked);setPlan(undefined);invalidate()}}/> Include new files</label>
    </div>
    {include&&<p>Check new files for secrets first. Scanning stores non-ignored content in the local Git object database.</p>}
    <div role="status">{busy?'Working…':notice}</div>
    {error&&<p role="alert">{error}</p>}
    {plan&&!plan.blocks.length&&<p>No matching unstaged changes.</p>}
    {plan&&!!plan.blocks.length&&<>
      <div className="nx-tools"><strong>{plan.branch}</strong><span>{plan.blocks.length} blocks · {items('').length} unassigned</span>
        <button disabled={busy||!!review} onClick={()=>{
          invalidate();let n=1;while(options.includes('Draft '+n))n++
          reorder([...order,'Draft '+n])
        }}>New draft</button>
      </div>
      {staged&&<p>Commit or unstage the current selection before starting a sequence.</p>}
      <details open={!!checks.warnings.length}>
        <summary>Dependency review · {checks.warnings.length} warnings</summary>
        <p>Checks direct JS/TS, Python and Rust imports against changed definitions. Dynamic imports and indirect references need manual review.</p>
        {!!plan.incomplete?.length&&<p>Import context unavailable for {plan.incomplete.join(', ')}. Check these files manually.</p>}
        {checks.unknown.length>0&&<p>Unknown syntax or file type · {checks.unknown.join(', ')}</p>}
        {plan.staged===null&&<p>Staged diff too large to check.</p>}
        {checks.warnings.map((w,i)=>{
          const draft=groups[w.provider]
          return <div key={i} className="nx-tools"><code>{w.message}</code>
            <button disabled={busy||!!review} onClick={()=>resolveWarning(w)}>{w.caller<0?'Stage missing block':w.group?'Include in caller draft':'Group caller and definition'}</button>
            {w.caller>=0&&draft&&w.group&&<button disabled={busy||!!review} onClick={()=>move(order.indexOf(draft),order.indexOf(w.group)-order.indexOf(draft))}>Move {draft} before {w.group}</button>}</div>
        })}
        {checks.warnings.length>0&&<label>Override reason <input disabled={busy||!!review} value={override} onChange={e=>justify(e.target.value)} placeholder="Why is this order safe?"/></label>}
      </details>
      {!review?[...order,...(items('').length?['']:[])].map((group,index)=>{
        const blocks=items(group)
        const files=new Set(blocks.map(b=>b.file)).size
        return <section key={group} className="nx-review">
          <div className="nx-tools"><strong>{group?(index+1)+'. '+group:'Unassigned'}</strong>
            <span>{files} files · {blocks.length} blocks</span>
            {group&&<>
              <button disabled={busy||!index} onClick={()=>move(index,-1)}>Earlier</button>
              <button disabled={busy||index===order.length-1} onClick={()=>move(index,1)}>Later</button>
              {!!blocks.length&&checks.dependent.has(group)&&<span>Depends on another draft. Include it or use the ordered sequence.</span>}
              {!!blocks.length&&<button disabled={busy||staged||blocked||checks.dependent.has(group)||!message(group).trim()} onClick={()=>isolate(group)}>Preview separate branch</button>}
              {!blocks.length?<button disabled={busy} onClick={()=>{invalidate();reorder(order.filter(g=>g!==group))}}>Remove empty draft</button>:
                <button disabled={busy||staged||blocked||checks.dependent.has(group)||!message(group).trim()} onClick={()=>stage(blocks,group)}>Stage this group</button>}
            </>}
          </div>
          {group&&<div className="nx-tools"><input aria-label={'Message for '+group} disabled={busy} value={message(group)} placeholder="Commit message" onChange={e=>{invalidate();edit({...messages,[group]:e.target.value})}}/></div>}
          {blocks.map(b=><details key={b.id}>
            <summary><code>{b.file}</code> · {b.kind} · {b.patch.split('\n')[0].slice(0,75)}</summary>
            <div className="nx-tools"><span>{reasons[b.id]}</span>
              <select aria-label={'Assign block '+(b.id+1)} value={group} disabled={busy} onChange={e=>assign(b,e.target.value)}>
                <option value="">Unassigned</option>
                {options.map(o=><option key={o} value={o}>{o} {title(o)}</option>)}
              </select></div>
            <pre className="nx-patch">{b.patch}</pre>
          </details>)}
        </section>
      }):<div className="nx-review">
        <h3>{isolated?'New branch '+isolated.branch:'Commit on '+review.branch} · {review.head.slice(0,8)}</h3>
        {isolated&&<p>Stage only this draft at {isolated.destination}. No commit will be created. Changes in the original checkout stay in place.</p>}
        {review.steps.map((step,i)=><details key={i}><summary>{i+1}. {step.message}</summary><pre className="nx-patch">{step.patch}</pre></details>)}
        {override&&<p>Dependency override · {override}</p>}
        <div className="nx-tools"><button disabled={busy} onClick={()=>{if(retry)setPlan(undefined);invalidate()}}>{retry?'Discard retry and keep staging':'Back to drafts'}</button>
          <button className="nx-primary" disabled={busy||blocked||staged&&!retry} onClick={commit}>{retry?'Retry remaining reviewed commits':isolated?'Create worktree and stage draft':'Confirm '+order.length+' local commits'}</button></div>
      </div>}
      {invalid&&<p>Remove empty drafts and enter a message for every commit.</p>}
      {!review&&<button className="nx-primary" disabled={busy||staged||blocked||invalid||!order.length} onClick={prepare}>Review ordered patches</button>}
    </>}
  </details>
}
