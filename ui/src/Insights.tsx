import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot,Issue } from './types'
import { api } from './api'
import { parseRequest,report,rank } from './insights.mjs'

type Props={snap:AppSnapshot,refresh:(s:AppSnapshot)=>void}
function git(s:AppSnapshot,action:string,a='',b=''){
  return invoke<any>('git_workspace',{projectId:s.active_project_id,repoPath:s.repo_path,action,a,b})
}
function task(s:AppSnapshot,action:string,payload:unknown){
  return invoke<any>('task_action',{projectId:s.active_project_id,action,payload})
}
function Output({value}:{value:string}){
  return value?<pre className="nx-patch max-h-60 overflow-auto whitespace-pre-wrap">{value}</pre>:null
}
export function Health({snap}:{snap:AppSnapshot}){
  const [scan,setScan]=useState<any>()
  const [days,setDays]=useState(90)
  const [busy,setBusy]=useState(false)
  const [msg,setMsg]=useState('')
  const [preview,setPreview]=useState('')
  async function reload(){
    setBusy(true);setScan(null);setMsg('');setPreview('')
    try{setScan({...await git(snap,'health'),time:Date.now()})}
    catch(e){setMsg('Scan unavailable. '+e)}
    finally{setBusy(false)}
  }
  const stale=scan?.branches.filter(b=>scan.time-b.time*1000>=days*86400000)
  const reports=snap.pre_push_checks.map(c=>({...c,stats:report(c.last_output||'')}))
  async function show(m){
    setBusy(true)
    try{
      const source=await git(snap,'source_lines',scan.head,m.file)
      setPreview(m.file+' · '+m.line+'\n'+source.split('\n').map((line,i)=>((i+1===+m.line)?'› ':'  ')+(i+1)+'  '+line).slice(Math.max(0,m.line-4),+m.line+3).join('\n'))
    }catch(e){setPreview(String(e))}finally{setBusy(false)}
  }
  return <section className="nx-workspace">
    <header><h2>Project health</h2><button disabled={busy} onClick={reload}>{busy?'Reading Git…':'Scan HEAD'}</button></header>
    {msg&&<p role="alert">{msg}</p>}
    {scan&&<>
      <small>Local branches and tracked source · {scan.head.slice(0,10)} · {new Date(scan.time).toLocaleString()}</small>
      <details><summary>TODO and FIXME · {scan.markers?scan.markers.length>500?'500+':scan.markers.length:'Unavailable'}</summary>
        <div className="nx-scroll">{scan.markers?.slice(0,500).map((m,i)=><button key={i} className="nx-row" disabled={busy} onClick={()=>show(m)}>{m.kind} · {m.file}:{m.line}</button>)}</div>
        <Output value={preview}/>
      </details>
      <details><summary>Branches with no commits in {days} days · {stale.length}</summary>
        <label>Minimum age<select value={days} onChange={e=>setDays(+e.target.value)}>{[7,30,60,90,180].map(n=><option key={n}>{n}</option>)}</select></label>
        <div className="nx-scroll">{stale.map(b=><details key={b.name}><summary>{b.name} · {new Date(b.time*1000).toLocaleDateString()}</summary><code>{b.sha}</code></details>)}</div>
      </details>
    </>}
    <details><summary>Saved test reports · {reports.filter(r=>r.stats).length} of {reports.length} readable</summary>
      <small>Cargo and Node summaries from saved check output. Revision unknown.</small>
      {!reports.length&&<p>Unavailable. Add and run a check below.</p>}
      {reports.map(({stats:s,...c})=><details key={c.id}><summary>{c.name} · {s?(s.rate===null?'No tests executed':s.rate+'% passed')+' · '+s.pass+' passed, '+s.fail+' failed, '+s.skip+' skipped':'Summary unavailable'}</summary><Output value={c.last_output}/></details>)}
    </details>
  </section>
}

export function CommandPlan({snap,query,refresh}:Props&{query:string}){
  const plan=parseRequest(query,snap.issues)
  const [chosen,choose]=useState<string[]>([])
  const [result,setResult]=useState<any>()
  const [output,setOutput]=useState('')
  const [busy,setBusy]=useState(false)
  const [done,setDone]=useState(false)
  const current=snap.projects.find(p=>p.id===snap.active_project_id)
  async function run(fn:()=>Promise<void>){
    setBusy(true);setOutput('')
    try{await fn()}catch(e){setOutput(String(e))}finally{setBusy(false)}
  }
  const items:Issue[]=plan?.items?.filter(i=>chosen.includes(i.id))||[]
  const ambiguous=/\bproject\b/i.test(query)||snap.projects.some(p=>p.id!==current?.id&&p.name.length>2&&query.toLowerCase().includes(p.name.toLowerCase()))
  return <>
    <small>{current?.name} · {snap.repo_status.branch}</small>
    {ambiguous?<p>Select the intended project first and omit its name here.</p>:!plan?(!query&&<small>Try “next week’s authentication sprint”, “assign three bugs to Codex” or “changes since v1.0”.</small>):<section className="nx-workspace">
      {plan.tag?<><button disabled={busy} onClick={()=>run(async()=>setResult(await git(snap,'since_tag',plan.tag)))}>Read changes since {plan.tag}</button>
        {result&&<>
          <small>{result.start.slice(0,8)} → {result.end.slice(0,8)} · {result.more?'Latest 200':result.changes.length+' changes'}</small>
          {plan.topic&&<p>{rank(result.changes,plan.topic)[0]?.hits.length?'Ranked by matching words in commit subjects. Causation is unverified.':'Insufficient evidence to identify a regression.'}</p>}
          <div className="max-h-36 overflow-auto">{rank(result.changes,plan.topic).map(c=><button key={c.sha} className="w-full text-left" disabled={busy} onClick={()=>run(async()=>setOutput(await git(snap,'commit_diff',c.sha,c.parent||'')))}>{c.sha.slice(0,7)} · {c.subject} {c.hits.length>0&&' · '+c.hits.join(', ')}</button>)}</div>
        </>}
      </>:<>
        <strong>{plan.agent?'Assign '+plan.count+' to '+plan.agent:plan.name+' · '+plan.range}</strong>
        <small>{plan.items.length} matches · Select {plan.count||'one or more'}. {plan.agent?'Assignment alone starts no process.':'Creates an inactive sprint and moves selected issues.'}</small>
        {plan.items.map((i:Issue)=><label key={i.id}><input type="checkbox" disabled={busy||done} checked={chosen.includes(i.id)} onChange={e=>choose(e.target.checked?[...chosen,i.id]:chosen.filter(id=>id!==i.id))}/> {i.id} · {i.title} · {plan.agent?i.assignee||'Unassigned':snap.sprints.find(s=>s.id===i.sprint_id)?.name||'No sprint'}</label>)}
        <button className="nx-primary" data-write disabled={busy||done||!items.length||!!plan.count&&items.length!==plan.count} onClick={()=>run(async()=>{
          await task(snap,'plan',{items,agent:plan.agent,name:plan.name,range:plan.range})
          setDone(true);refresh(await api.getState())
        })}>{done?'Applied':'Confirm '+items.map(i=>i.id).join(', ')}</button>
      </>}
      <Output value={output}/>
    </section>}
  </>
}

export function FocusTools({snap,issue,refresh}:Props&{issue:Issue}){
  const key='naxios.focus.'+JSON.stringify([snap.active_project_id,issue.id])
  const [elapsed,setElapsed]=useState(()=>Number(localStorage.getItem(key))||0)
  const [active,setActive]=useState(false)
  const [folder,setFolder]=useState(()=>localStorage.getItem(key+'.folder')||'')
  const [files,setFiles]=useState(()=>localStorage.getItem(key+'.files')||'')
  const [rows,setRows]=useState<any[]>([])
  const [review,setReview]=useState<any>()
  const [agent,setAgent]=useState(issue.agent||'Me')
  const [seconds,limit]=useState(120)
  const [cents,budget]=useState(50)
  const [job,setJob]=useState<any>({status:'Idle'})
  const [msg,setMsg]=useState('')
  const [busy,setBusy]=useState(false)
  const row=rows.find(r=>r.path.replaceAll('\\','/')===folder.replaceAll('\\','/'))
  const running=job.status==='Running'
  useEffect(()=>{
    if(!active)return
    let last=performance.now()
    const tick=()=>{
      const now=performance.now()
      const delta=now-last
      last=now
      if(delta<5000){
        const value=Number(localStorage.getItem(key)||0)+delta
        localStorage.setItem(key,String(value))
        setElapsed(value)
      }
    }
    const id=setInterval(tick,1000)
    const hide=()=>{if(document.hidden)setActive(false)}
    document.addEventListener('visibilitychange',hide)
    return ()=>{clearInterval(id);tick();document.removeEventListener('visibilitychange',hide)}
  },[active,key])
  async function execute(fn:()=>Promise<void>){
    setBusy(true);setMsg('')
    try{await fn()}catch(e){setMsg(String(e))}finally{setBusy(false)}
  }
  function select(path:string){setFolder(path);localStorage.setItem(key+'.folder',path)}
  async function load(){
    setReview(null)
    const trees=await git(snap,'worktree_inventory')
    setRows(trees)
    if(!folder)select((trees.find(t=>t.task===issue.id)||trees.find(t=>issue.branch&&t.branch===issue.branch)||trees[0])?.path||'')
  }
  useEffect(()=>{if(snap.using_real_repo)void execute(load)},[])
  useEffect(()=>{
    let live=true
    let timer:number
    async function poll(){
      try{
        const value=await task(snap,'poll',{id:issue.id})
        if(live){
          setJob(value)
          if(value.status==='Running')timer=window.setTimeout(poll,1000)
        }
      }catch(e){if(live)setMsg(String(e))}
    }
    void poll()
    return ()=>{live=false;clearTimeout(timer)}
  },[running])
  const time=Math.floor(elapsed/1000)
  return <section className="nx-workspace">
    <header><h2>Session</h2><code>{Math.floor(time/60)}m {time%60}s</code><button onClick={()=>setActive(!active)}>{active?'Pause':'Start timer'}</button></header>
    <label>Files and notes<textarea className="mt-2 w-full rounded-lg border border-current/20 p-3" rows={3} value={files} onChange={e=>{setFiles(e.target.value);localStorage.setItem(key+'.files',e.target.value)}} placeholder="Keep paths and next steps here"/></label>
    {snap.using_real_repo&&<>
      <div className="nx-tools">
        <select aria-label="Checkout" value={folder} onChange={e=>select(e.target.value)}>
          {!row&&<option value={folder}>Select a checkout</option>}
          {rows.map(r=><option key={r.path} value={r.path}>{r.branch||r.head?.slice(0,8)} {r.primary?'· primary':''}</option>)}
        </select>
        <button disabled={busy} onClick={()=>execute(load)}>Refresh</button>
      </div>
      <code>{folder}</code>
      {!row?.detail?<p>Checkout unavailable. Choose another folder or refresh.</p>:<>
        <small>{row.head.slice(0,8)} · {row.detail.changed} changes · Opening keeps existing edits in place.</small>
        <div className="nx-tools">{['edit_worktree','open_worktree'].map(action=><button key={action} disabled={busy} onClick={()=>execute(async()=>setMsg(await git(snap,action,row.path)))}>{action==='edit_worktree'?'Open VS Code':'Open folder'}</button>)}
          <button disabled={busy} onClick={()=>execute(async()=>setReview(await git(snap,'worktree_preview',row.head,issue.id)))}>Preview isolated copy</button>
        </div>
        {review&&review.base===row.head&&<div>Only committed files from {review.base.slice(0,8)} → {review.destination}
          <button disabled={busy} onClick={()=>execute(async()=>{const path=await git(snap,'provision_worktree',JSON.stringify(review));await load();select(path.replaceAll("\\","/"))})}>Create {review.branch}</button></div>}
        {row.detail.summary.map((f,i)=><button className="text-left" key={i} onClick={()=>{const next=[...new Set([...files.split('\n'),f.slice(3)])].filter(Boolean).join('\n');setFiles(next);localStorage.setItem(key+'.files',next)}}>+ {f}</button>)}
      </>}
      <details><summary>Recent commits · {snap.repo_status.branch}</summary>
        {snap.recent_commits.slice(0,6).map(c=><p key={c.hash}>{c.hash.slice(0,8)} · {c.summary}</p>)}
      </details>
      <details><summary>Run a configured check in the primary checkout</summary><code>{snap.repo_path}</code>
        {snap.pre_push_checks.map(c=><details key={c.id}><summary>{c.name} · {c.last_status}</summary>
          <pre className="whitespace-pre-wrap">{c.command}</pre>
          <button disabled={busy||!c.enabled||!row?.primary} onClick={()=>execute(async()=>refresh(await api.runCheck(c.id)))}>Run in primary checkout</button>
          <Output value={c.last_output}/>
        </details>)}
      </details>
    </>}
    <h3>Task handoff</h3>
    <div className="nx-tools">
      <select aria-label="Assign to" value={agent} onChange={e=>setAgent(e.target.value)}>{['Me','Claude Code','Codex','Gemini CLI'].map(a=><option key={a}>{a}</option>)}</select>
      <button disabled={busy||running} onClick={()=>execute(async()=>{await task(snap,'plan',{items:[issue],agent});refresh(await api.getState());setMsg('Assigned to '+agent)})}>Assign {issue.id}</button>
      <button onClick={()=>execute(async()=>{await navigator.clipboard.writeText([issue.id+' '+issue.title,issue.description,...issue.criteria.map(c=>(c.completed?'[x] ':'[ ] ')+c.text),row?.path].join('\n'));setMsg('Brief copied')})}>Copy brief</button>
    </div>
    {issue.agent==='Claude Code'&&<details><summary>Claude Code · review brief</summary>
      <p>Send this issue’s ID, title, description and criteria to Claude Code for a planning review. Tools disabled. Requires an isolated checkout for {issue.id}. Charges may apply.</p>
      <div className="nx-tools">
        <label>Seconds <input type="number" min="5" max="900" value={seconds} onChange={e=>limit(+e.target.value)}/></label>
        <label>CLI budget per run (US cents) <input type="number" min="1" max="500" value={cents} onChange={e=>budget(+e.target.value)}/></label>
        <button disabled={busy||running||!row?.detail||row.primary||row.task!==issue.id} onClick={()=>execute(async()=>setJob(await task(snap,'review',{id:issue.id,issue,path:row.path,head:row.head,seconds,cents})))}>Send brief and start</button>
      </div>
    </details>}
    {job.status!=='Idle'&&<div>{job.status} · {job.seconds}s {job.cost!=null&&' · $'+job.cost}
      {running&&<button onClick={()=>execute(async()=>{await task(snap,'stop',{id:issue.id})})}>Stop review</button>}
      <Output value={job.output}/>
    </div>}
    <p role="status">{busy?'Working…':msg}</p>
  </section>
}
