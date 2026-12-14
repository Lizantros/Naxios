import { layout } from './graph.mjs'
import { invoke } from '@tauri-apps/api/core'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { AppSnapshot, Issue } from './types'
import { GitBranch, RotateCw, Search } from 'lucide-react'
import './workspace.css'

type Props = {snap: AppSnapshot, page: string, openIssue: (issue: Issue)=>void}
type Run = <T>(action:string,a?:string,b?:string)=>Promise<T>
type Preview = {branch:string,source:string,target:string,ours:string,theirs:string,base:string,kind:string,counts:string[],conflicts:string[],patch:string}
const short = (id:string)=>id.slice(0,8)
const label = (ref:string)=>ref.replace(/^refs\/(heads|remotes)\//,'')
function Patch({value}:{value:string}) {
  return <pre className="nx-patch">{(value || 'No file changes').split('\n').map((line,i)=>
    <span key={i} className={line.startsWith('+')?'nx-plus':line.startsWith('-')?'nx-minus':line.startsWith('@@')?'nx-hunk':''}>{line+'\n'}</span>)}</pre>
}
function useRead<T>(run:Run,op:string,a='',b='') {
  const [data,set]=useState<{key:string,run?:Run,value?:T,error?:string}>({key:''})
  const key=JSON.stringify([op,a,b])
  useEffect(()=>{
    let active=true
    if(op) run<T>(op,a,b).then(value=>{if(active)set({key,run,value})}).catch(e=>{if(active)set({key,run,error:String(e)})})
    return ()=>{active=false}
  },[run,key])
  return op&&data.key===key&&data.run===run?data:{key}
}
function Merge({run,branch}:{run:Run,branch:string}){
  const refs=useRead<string[]>(run,'refs')
  const [source,from]=useState('')
  const [target,to]=useState('HEAD')
  const [pair,preview]=useState<string[]>([])
  const [attempt,retry]=useState(0)
  const [approved,approve]=useState<Preview>()
  const [pending,busy]=useState(false)
  const [message,report]=useState('')
  const previewRun = useMemo<Run>(()=><T,>(op:string,a?:string,b?:string)=>run<T>(op,a,b),[run,attempt])
  const result=useRead<Preview>(previewRun,pair.length?'simulate':'',pair[0],pair[1])
  const p=result.value
  async function apply(value:Preview,resolution?:object){
    busy(true)
    try{report(await run<string>(resolution?'merge_reviewed':'apply_preview',JSON.stringify(resolution||value)))}
    catch(e){report(String(e))}
    finally{approve(undefined);preview([]);busy(false)}
  }
  const picker=(title:string,v:string,change:(v:string)=>void)=><label>{title}
    <select value={v} onChange={e=>{change(e.target.value);preview([])}}>
      <option value="" disabled>Select revision</option>
      <option value="HEAD">HEAD · {branch}</option>
      {refs.value?.map(r=><option key={r} value={r}>{label(r)}</option>)}
    </select></label>
  return <>
    <p>Compare local revisions without switching branches. Fetch first for up-to-date remote tips.</p>
    <div className="nx-tools">{picker('Merge from',source,from)}
      <button aria-label="Swap merge direction" disabled={!source} onClick={()=>{from(target);to(source);preview([])}}>⇄</button>
      {picker('Into',target,to)}
      <button className="nx-primary" disabled={!source||source===target} onClick={()=>{report('');approve(undefined);retry(n=>n+1);preview([source,target])}}>Preview merge</button>
    </div>
    <div role="status">{pending?'Merging…':message}</div>
    {refs.error||result.error?<p role="alert">{refs.error||result.error}</p>:pair.length&&!p?<p>Simulating…</p>:null}
    {p&&<><h3>{p.kind} {p.conflicts.length>0&&' · '+p.conflicts.length+(p.conflicts.length===1?' file':' files')}</h3>
      <p>Source {short(p.theirs)} · {p.counts[1]} incoming &nbsp; / &nbsp; Target {short(p.ours)} · {p.counts[0]} unique &nbsp; / &nbsp; Base {short(p.base)}</p>
      {p.conflicts.length?<ConflictLab key={attempt} run={run} p={p} pending={pending} apply={v=>apply(p,v)}/>:<Patch value={p.patch}/>}

      {p.branch&&(p.target==='HEAD'||p.target===p.branch)&&['Clean merge','Fast-forward'].includes(p.kind)&&
        <div className="nx-tools">
          {approved!==p?<button onClick={()=>approve(p)}>Review merge…</button>:<>
            <span>Merge {short(p.theirs)} into {label(p.branch)} locally? A checkpoint will be saved first.</span>
            <button disabled={pending} className="nx-primary" onClick={()=>apply(p)}>Confirm merge</button>
            <button disabled={pending} onClick={()=>approve(undefined)}>Cancel</button>
          </>}
        </div>}
      </>}
  </>
}

function History({run,snap,openIssue}:{run:Run}&Props){
  const [count,more]=useState(100)
  const [term,search]=useState('')
  const [pick,select]=useState<string[]>([])
  const [revision,refresh]=useState(0)
  const [notice,report]=useState('')
  const rows=useRead<string[][]>(run,'history',String(count),String(revision))
  const [previous,remember]=useState<string[][]>([])
  useEffect(()=>{if(rows.value)remember(rows.value)},[rows.value])
  const loaded=rows.value??previous
  const graph=useMemo(()=>layout(loaded),[loaded])
  const scroller=useRef<HTMLDivElement>(null)
  const oldScroll=useRef(0)
  function filter(value:string){
    if(!term&&value)oldScroll.current=scroller.current?.scrollTop??0
    search(value)
  }
  useEffect(()=>{
    if(scroller.current)scroller.current.scrollTop=term?0:oldScroll.current
  },[term])
  const [sha,parent]=pick
  const detail=useRead<string>(run,sha?'commit_diff':'',sha,parent)
  const selected=loaded.find(r=>r[0]===sha)
  const branches=useRead<string[]>(run,sha?'containing_refs':'',sha,String(revision))
  const matches=useMemo(()=>{
    const query=term.toLowerCase()
    return query?graph.filter(g=>g.row.join(' ').toLowerCase().includes(query)):graph
  },[graph,term])
  const width=Math.max(32,...graph.map(g=>g.width*14+14))
  return <>
    <div className="nx-tools"><Search size={16}/><input aria-label="Search loaded commits" placeholder="Filter author, SHA, issue or tag" value={term} onChange={e=>filter(e.target.value)} onKeyDown={e=>{if(e.key==="Escape")filter("");if(e.key==="ArrowDown"){e.preventDefault();scroller.current?.querySelector("button")?.focus()}}}/>{term&&<button onClick={()=>filter("")}>Clear search</button>}
      <span>{matches.length} of {graph.length} loaded</span>
      {graph.length===count&&count<2000&&<button disabled={!rows.value} onClick={()=>more(Math.min(count+200,2000))}>Load older</button>}</div>
    <span role="status">{notice}</span>{rows.error||(!rows.value?'Loading history…':!matches.length?'No matching commits':null)}
    <div className="nx-scroll" ref={scroller} aria-label="Commit graph" aria-busy={!rows.value&&!rows.error}>{matches.map(({row:[id,parents,date,author,refs,title],col,edges})=>
      <button key={id} className="nx-row" aria-pressed={sha===id} onClick={e=>{
        select([id,parents.split(' ')[0]])
        e.currentTarget.scrollIntoView({block:'center',inline:'nearest'})
      }} onKeyDown={e=>{
        const el=e.currentTarget
        const next=e.key==='ArrowDown'?el.nextElementSibling:e.key==='ArrowUp'?el.previousElementSibling:
          e.key==='Home'?el.parentElement?.firstElementChild:e.key==='End'?el.parentElement?.lastElementChild:null
        if(next instanceof HTMLElement){e.preventDefault();next.focus()}
      }}>
        {!term&&<svg width={width} height="46" aria-hidden="true">
          {edges.map(([x,y],i)=><path key={i} d={`M${12+x*14} 0 V23 C${12+x*14} 36 ${12+y*14} 32 ${12+y*14} 46`} fill="none" stroke={`hsl(${230+x*53} 68% 62%)`} strokeWidth="2"/>)}
          <path d={`M${12+col*14} 0 v23`} stroke="currentColor"/><circle cx={12+col*14} cy="23" r="4" fill="currentColor"/>
        </svg>}
        <code>{short(id)}</code><strong title={title}>{title}</strong>{refs&&<small title={refs}>{refs}</small>}<span>{author}</span><time>{date}</time>
      </button>)}</div>
    {selected&&<><h3>{selected[5]}</h3><p>{branches.value?.join(" · ")||branches.error||(branches.value?"No containing branch or tag":"Looking up branches…")}</p><div className="nx-tools">
      {selected[1].split(' ').filter(Boolean).map(p=><button key={p} aria-pressed={p===parent} onClick={()=>select([sha,p])}>Compare with {short(p)}</button>)}
      {snap.issues.filter(i=>selected[5].split(/[^A-Za-z0-9_-]+/).includes(i.id)).map(i=><button key={i.id} onClick={()=>openIssue(i)}>{i.id} · {i.title}</button>)}
    </div>{parent&&<Revert key={sha+parent} run={run} sha={sha} parent={parent} refresh={()=>{refresh(v=>v+1);report("Revert committed locally.")}}/>}{detail.value!==undefined?<Patch value={detail.value}/>:detail.error||'Loading diff…'}</>}
  </>
}
function Recovery({run,snap}:{run:Run,snap:AppSnapshot}){
  const [version,refresh]=useState(0)
  const [id,select]=useState('')
  const [include,toggle]=useState(false)
  const [message,report]=useState('')
  const [pending,busy]=useState(false)
  const [confirm,ask]=useState(false)
  const [undo,review]=useState('')
  const index=useRead<{before:string,after:string,patch:string,hunks:string[]}>(run,undo?'index_preview':'',undo,String(version))
  useEffect(()=>{toggle(false);preview([]);ask(false);review('')},[run])
  const [archive,showArchive]=useState(false)
  const [days,setDays]=useState('30')
  const [path,pick]=useState('')
  const [plan,preview]=useState<string[]>([])
  const points=useRead<{id:string,title:string,date:number,pinned:boolean,archived:boolean}[]>(run,'catalog',String(version))
  const scan=useRead<{files:{path:string,bytes:number,supported:boolean,large:boolean}[],ignored:string[],total:number}>(run,'capture_preview',String(version))
  const files=useRead<{path:string,staged?:string,working?:string}[]>(run,id?'point_files':'',id)
  const diff=useRead<{staged:string,working:string}>(run,path?'point_diff':'',id,path)
  const visible=points.value?.filter(p=>p.archived===archive)
  const current=visible?.find(p=>p.id===id)
  const candidates=visible?.filter(p=>!p.pinned&&p.id!==id&&p.date>0&&p.date<=Date.now()/1000-Number(days)*86400)??[]
  const validAge=Number.isInteger(Number(days))&&Number(days)>=1&&Number(days)<=36500
  const size=(bytes:number)=>bytes<1024?bytes+' B':bytes<1048576?Math.ceil(bytes/1024)+' KB':(bytes/1048576).toFixed(1)+' MB'
  function focus(hash:string){select(hash);pick('');review('');ask(false);preview([])}
  const [task,assign]=useState('')
  const history=useRead<string[][]>(run,'history','100')
  const [base,choose]=useState('')
  const provision=useRead<{branch:string,destination:string,base:string}>(run,task&&base?'worktree_preview':'',base,task)
  async function act(op:string,a:string,b=''){
    busy(true);report('');ask(false);review('');preview([])
    try{
      const value=await run<string>(op,a,b)
      if(op==='checkpoint'){showArchive(false);focus(value);toggle(false);report('Saved '+short(value))}
      else if(op==='provision_worktree'||op==='recover'){report('Created worktree at '+value);assign('');choose('')}
      else {report(value);if(op==='unarchive')showArchive(false)}
    }catch(e){report(String(e)+(op==='recover'?' Choose another checkpoint to retry.':''));toggle(false)}finally{busy(false);refresh(n=>n+1)}
  }
  return <>
    <Activity run={run} version={version} pending={pending} select={hash=>{showArchive(false);focus(hash)}} abort={m=>act('abort_reviewed',JSON.stringify(m))}/>
    <p>Automatic checkpoints capture tracked files and the index. Recovery pins the checkpoint and opens a separate worktree. Unpin it after recovery.</p>
    <div className="nx-tools">
      <button className="nx-primary" disabled={pending||(include&&!scan.value)} onClick={()=>act('checkpoint',include?'include':'',include?JSON.stringify(scan.value):'')}>Save checkpoint</button>
      <label><input type="checkbox" disabled={pending||!scan.value?.files.some(f=>f.supported)} checked={include} onChange={e=>toggle(e.target.checked)}/> Include new files {scan.value&&'('+size(scan.value.total)+')'}</label>
    </div>
    {scan.value?<details open={include||scan.value.files.some(f=>f.large||!f.supported)}>
      <summary>Review {scan.value.files.length} new {scan.value.files.length===1?'path':'paths'} and {scan.value.ignored.length} ignored {scan.value.ignored.length===1?'entry':'entries'}</summary>
      <p>Check for secrets before saving. Included files stay in the local Git object store.</p>
      <div className="nx-scroll">{scan.value.files.map(f=><div className="nx-row" key={f.path}><strong>{f.path}</strong>{f.large&&'Large file '}{size(f.bytes)} · {!f.supported?'Unsupported, excluded':include?'Included':'Excluded'}</div>)}
      {scan.value.ignored.map(p=><div className="nx-row" key={p}><strong>{p}</strong>Ignored</div>)}</div>
    </details>:scan.error||'Checking new files…'}
    <div role="status">{pending?'Working…':message}</div>
    <div className="nx-tools">
      {[false,true].map(a=><button key={String(a)} disabled={pending} aria-pressed={archive===a} onClick={()=>{showArchive(a);focus('')}}>{a?'Archive':'Checkpoints'} ({points.value?.filter(p=>p.archived===a).length??0})</button>)}
      {!archive&&<><label>Older than <input className="nx-days" type="number" min="1" max="36500" value={days} onChange={e=>{setDays(e.target.value);preview([])}}/> days</label>
      <button disabled={pending||!validAge||!candidates.length} onClick={()=>preview(candidates.map(p=>p.id))}>Review cleanup ({validAge?candidates.length:0})</button></>}
    </div>
    {plan.length>0&&<div className="nx-review"><h3>Archive {plan.length} {plan.length===1?'checkpoint':'checkpoints'}?</h3>
      <p>Pinned and selected checkpoints stay here. Archiving is reversible and keeps all Git objects on disk.</p>
      <div className="nx-scroll">{visible?.filter(p=>plan.includes(p.id)).map(p=><div className="nx-row" key={p.id}>{short(p.id)} · {p.title}</div>)}</div>
      <div className="nx-tools"><button className="nx-primary" disabled={pending||!plan.every(hash=>candidates.some(p=>p.id===hash))} onClick={()=>act('archive',days,JSON.stringify(plan))}>Move to archive</button><button onClick={()=>preview([])}>Cancel</button></div></div>}
    {points.error||(!visible?'Loading…':!visible.length?archive?'Archive is empty.':'No checkpoints yet.':null)}
    <div className="nx-scroll">{visible?.map(p=><button disabled={pending} className="nx-row" key={p.id} aria-pressed={id===p.id} onClick={()=>focus(p.id)}><code>{short(p.id)}</code><strong>{p.pinned&&'Pinned · '}{p.title}</strong><time>{new Date(p.date*1000).toLocaleString()}</time></button>)}</div>
    {current&&(archive?<button disabled={pending} onClick={()=>act('unarchive',id)}>Return {short(id)} to checkpoints</button>:<><div className="nx-tools">
      <button disabled={pending} onClick={()=>act(current.pinned?'unpin':'pin',id)}>{current.pinned?'Unpin':'Pin'}</button>
      <button disabled={pending||!files.value} onClick={()=>{review('');ask(true)}}>Recover {short(id)}</button>
      <button disabled={pending} onClick={()=>{ask(false);review(id)}}>Preview staging undo</button>
      {confirm&&<><button className="nx-primary" disabled={pending} onClick={()=>act('recover',id)}>Create recovery worktree</button><button onClick={()=>ask(false)}>Cancel</button></>}</div>
      {undo?<><h3>Replace staging only</h3>
        {index.value?index.value.before===index.value.after?<p>Staging already matches.</p>:<>
          <p>Working files stay unchanged. A checkpoint saves your current staging first.</p>
          {index.value.hunks.map((patch,i)=><details key={i}>
            <summary>Hunk {i+1} · {patch.split('\n')[0].replace(/^diff --git /,'')}</summary>
            <Patch value={patch}/>
            <button disabled={pending} onClick={()=>act('restore_hunk',JSON.stringify(index.value),String(i))}>Restore only hunk {i+1}</button>
          </details>)}
          <details open={!index.value.hunks.length}><summary>Replace all staging, including file additions and deletions</summary>
            <Patch value={index.value.patch}/>
            <button disabled={pending} onClick={()=>act('restore_index',JSON.stringify(index.value))}>Replace entire index</button>
          </details>
        </>:index.error||'Loading…'}
        <div><button onClick={()=>review('')}>Back to checkpoint</button></div>
      </>:files.value?<><h3>{files.value.length} changed {files.value.length===1?'path':'paths'}</h3>
        <div className="nx-scroll">{files.value.map(f=><button className="nx-row" key={f.path} aria-pressed={path===f.path} onClick={()=>pick(f.path)}><strong>{f.path}</strong>{f.staged&&'Staged '+f.staged} {f.working&&'Working '+f.working}</button>)}</div>
        {path&&(diff.value?<>{diff.value.staged&&<><h3>Staged changes</h3><Patch value={diff.value.staged}/></>}{diff.value.working&&<><h3>Working changes</h3><Patch value={diff.value.working}/></>}</>:diff.error||'Loading diff…')}</>:files.error?<p role="alert">{files.error} Select another checkpoint.</p>:'Checking files…'}</>)}
    <LocalBranches run={run}/><h3>Isolated worktrees</h3>
    <div className="nx-tools">
      <select aria-label="Issue" value={task} onChange={e=>assign(e.target.value)}><option value="">Choose issue</option>{snap.issues.filter(i=>i.status!=='Done').map(i=><option key={i.id} value={i.id}>{i.id} · {i.title}</option>)}</select>
      <select aria-label="Starting commit" value={base} onChange={e=>choose(e.target.value)}><option value="">Starting commit</option>{history.value?.map(r=><option key={r[0]} value={r[0]}>{short(r[0])} · {r[5]}</option>)}</select>
    </div>
    {history.error||provision.error}
    {provision.value&&<div className="nx-review">
      <strong>{task} · {provision.value.branch}</strong>
      <code>{provision.value.base}</code><code>{provision.value.destination}</code>
      <button disabled={pending} onClick={()=>act('provision_worktree',JSON.stringify(provision.value))}>Create worktree</button>
    </div>}
    <TreeList key={version} run={run} pending={pending} act={act}/>
  </>
}
type Worktree={path:string,head:string,branch:string,task?:string,missing:boolean,primary:boolean,locked:boolean,error?:string,detail?:{changed:number,ahead:string,last:string,summary:string[]}}
type Overlap={left:string,right:string,file:string,base:string,ranges:number[][],opaque:boolean}
function TreeList({run,pending,act}:{run:Run,pending:boolean,act:(op:string,a:string)=>Promise<void>}){
  const [rev,refresh]=useState(0)
  const [confirm,ask]=useState('')
  const rows=useRead<Worktree[]>(run,'worktree_inventory',String(rev))
  const pairs=useRead<Overlap[]>(run,rev?'worktree_overlaps':'',String(rev))
  return <>
    <div className="nx-tools"><button disabled={pending||!!rev&&!pairs.value&&!pairs.error} onClick={()=>{ask('');refresh(v=>v+1)}}>Check for overlapping edits</button>
      <span role="status">{pairs.error||(pairs.value?pairs.value.length+' possible overlaps':rev?'Comparing worktrees…':'')}</span></div>
    {pairs.value?.map((p,i)=><div className="nx-conflict" key={i}>
      <strong>{p.file}</strong> · {p.left||'Detached'} / {p.right||'Detached'}
      <p>{p.opaque?'Check both file versions':('Shared lines in '+short(p.base)+' · '+p.ranges.map(r=>r.join('–')).join(', '))}</p>
    </div>)}
    {rows.error||(!rows.value?'Reading worktrees…':null)}
    {rows.value?.map(row=><details key={row.path} className="nx-review">
      <summary>{row.primary?'Primary · ':''}{row.task&&row.task+' · '}{row.branch||short(row.head)} {row.locked?'· Locked ':''}
        {row.missing?'· Missing':row.detail?'· '+row.detail.changed+' changes · '+row.detail.ahead+' commits outside current HEAD':''}</summary>
      <code>{row.path}</code>
      {row.missing?<p role="alert">Directory unavailable. Reconnect the drive or repair the moved checkout with git worktree repair. Registration retained.</p>:row.error||row.detail&&<>
        <p>Latest commit · {short(row.head)} · {new Date(Number(row.detail.last)*1000).toLocaleString()}</p>
        {!!row.detail.changed&&<pre className="nx-patch">{row.detail.summary.join('\n')}</pre>}
        <div className="nx-tools">
          <button disabled={pending} onClick={()=>act('open_worktree',row.path)}>Open folder</button>
          {!row.primary&&row.task&&<button disabled={pending||row.locked||!!row.detail.changed||row.detail.ahead!=='0'} onClick={()=>ask(row.path)}>Review removal</button>}
        </div>
        {confirm===row.path&&<div className="nx-tools">
          <p>Close any editors or agents using this folder first. Git will remove this checkout and retain its branch.</p>
          <button disabled={pending} onClick={()=>act('retire_worktree',JSON.stringify(row))}>Remove checkout</button>
          <button onClick={()=>ask('')}>Cancel</button>
        </div>}
      </>}
    </details>)}
  </>
}
export function Workspace(props:Props){
  const {snap,page}=props
  const [rev,refresh]=useState(0)
  const run=useMemo<Run>(()=><T,>(action:string,a='',b='')=>invoke<T>('git_workspace',{projectId:snap.active_project_id,repoPath:snap.repo_path,action,a,b}),[snap.active_project_id,snap.repo_path,rev])
  if(!snap.using_real_repo)return <p>Link a Git repository to use this view.</p>
  return <section className="nx-workspace">
    <header><GitBranch size={18}/><h2>{page==='history'?'Commit history':page==='simulate'?'Merge simulation':'Checkpoints & worktrees'}</h2>
      <button aria-label="Refresh view" onClick={()=>refresh(r=>r+1)}><RotateCw size={15}/></button></header>
    {page==='history'?<History key={JSON.stringify([snap.active_project_id,snap.repo_path,rev])} {...props} run={run}/>:page==='simulate'?<Merge run={run} branch={snap.repo_status.branch}/>:<Recovery key={JSON.stringify([snap.active_project_id,snap.repo_path])} run={run} snap={snap}/>}
  </section>
}
type BranchRow={name:string,tip:string,original:string|null,busy:boolean,upstream:string}
function LocalBranches({run}:{run:Run}){
  const [version,refresh]=useState(0)
  const rows=useRead<BranchRow[]>(run,'branch_inventory',String(version))
  const [name,select]=useState('')
  const [target,rename]=useState('')
  const [message,report]=useState('')
  const [busy,wait]=useState(false)
  const row=rows.value?.find(r=>r.name===name)
  async function move(){
    wait(true)
    try{report(await run<string>('move_local_branch',JSON.stringify(row),target));select('');refresh(v=>v+1)}
    catch(e){report(String(e))}
    finally{wait(false)}
  }
  return <details><summary>Retire or restore a local branch</summary>
    <p>Retired branches move under naxios-retired/ and keep their history and upstream. Remote branches stay unchanged.</p>
    <div className="nx-tools">
      <select aria-label="Local branch" disabled={busy} value={name} onChange={e=>{select(e.target.value);rename(rows.value?.find(r=>r.name===e.target.value)?.original||'');report('')}}>
        <option value="">Choose a branch</option>
        {rows.value?.map(r=><option key={r.name} value={r.name} disabled={r.busy}>{r.original?'Retired · '+r.original:r.name} · {short(r.tip)}{r.busy?' (checked out)':''}</option>)}
      </select>
      {row&&<><code>{row.upstream||'No upstream'}</code>
        {row.original&&<input aria-label="Restore as" value={target} onChange={e=>rename(e.target.value)}/>}
        <button disabled={busy||row.busy||!!row.original&&!target.trim()} onClick={move}>{row.original?'Restore as '+target:'Retire '+row.name}</button></>}
    </div><span role="status">{rows.error||message}</span>
  </details>
}
type Reversal={branch:string,head:string,mainline:number,blocked:string,conflicts:string[],patch:string}
function Revert({run,sha,parent,refresh}:{run:Run,sha:string,parent:string,refresh:()=>void}){
  const [open,show]=useState(false)
  const [busy,wait]=useState(false)
  const [message,report]=useState('')
  const preview=useRead<Reversal>(run,open?'revert_preview':'',sha,parent)
  const plan=preview.value
  async function apply(){
    wait(true)
    try{const result=await run<string>('apply_revert',JSON.stringify(plan));refresh();report(result)}
    catch(e){report(String(e))}
    finally{wait(false);show(false)}
  }
  return <div className="nx-review">
    <div className="nx-tools"><button disabled={busy} onClick={()=>{report('');show(!open)}}>{open?'Cancel':'Preview revert'}</button>
      <span role="status">{busy?'Creating revert…':message}</span></div>
    {open&&(plan?<><strong>Reverse {short(sha)} on {label(plan.branch)} at {short(plan.head)}</strong>
      <p>{plan.mainline>0&&'Keep parent '+plan.mainline+' ('+short(parent)+'). '}This creates a local commit and preserves existing history.</p>
      {plan.blocked&&<p role="alert">{plan.blocked}</p>}
      {plan.conflicts.map(file=><code key={file}>{file}</code>)}
      <Patch value={plan.patch}/>
      {!plan.blocked&&<button disabled={busy} onClick={apply}>Create revert commit</button>}
    </>:preview.error||'Calculating changes…')}
  </div>
}

type Side={kind:string,text?:string,bytes?:number,ranges?:string[]}
function ConflictLab({run,p,pending,apply}:{run:Run,p:Preview,pending:boolean,apply:(value:object)=>void}){
  const [confirm,ask]=useState(false)
  const [file,pick]=useState(p.conflicts[0])
  const [choices,choose]=useState<Record<string,string>>(()=>Object.create(null))
  const review=JSON.stringify(p)
  const sides=useRead<Record<string,Side>>(run,'conflict_file',review,file)
  const changed=Object.keys(choices).length>0
  const plan=useRead<{tree:string,remaining:number,patch:string}>(run,changed?'conflict_plan':'',review,JSON.stringify(choices))
  function select(side:string){
    ask(false)
    const next=Object.assign(Object.create(null),choices)
    if(side)next[file]=side
    else delete next[file]
    choose(next)
  }
  return <fieldset disabled={pending} className="nx-review">
    <div className="nx-tools">
      <select aria-label="Conflicting file" value={file} onChange={e=>pick(e.target.value)}>
        {p.conflicts.map(f=><option key={f} value={f}>{choices[f]?'✓ ':''}{f}</option>)}
      </select>
      <strong role="status">{changed?plan.value?plan.value.remaining+' unresolved':'Updating preview…':p.conflicts.length+' unresolved'}</strong>
      <button disabled={!changed} onClick={()=>{choose(Object.create(null));ask(false)}}>Discard choices</button>
    </div>
    <p>Rehearse whole-file choices here. Your checkout stays unchanged.</p>
    {sides.value?<div style={{display:'grid',gridTemplateColumns:'repeat(auto-fit,minmax(min(100%,230px),1fr))',gap:10}}>
      {['base','ours','theirs'].map((key,i)=>{
        const side=sides.value![key]
        return <div key={key} style={{minWidth:0}}>
          <h3>{['Common base','Target','Source'][i]}</h3>
          {!!side.ranges?.length&&<small>Changes from base · {side.ranges.map(range=>{
              const [start,count=1]=range.split(',').map(Number)
              return count===0?'deletion after '+start:count===1?start:start+'–'+(start+count-1)
            }).join(', ')}</small>}
          {side.text!==undefined?<pre className="nx-patch">{side.text.split('\n').map((line,n)=><span key={n}>{String(n+1).padStart(4)}  {line}{'\n'}</span>)}</pre>:<p>{side.kind} {side.bytes!==undefined&&side.bytes+' B'}</p>}
          {i>0&&<button aria-pressed={choices[file]===key} onClick={()=>select(choices[file]===key?'':key)}>{side.kind==='Absent'?'Delete file':'Use '+(i===1?'target':'source')}</button>}
        </div>
      })}
    </div>:sides.error||'Reading versions…'}
    {plan.error&&<p role="alert">{plan.error}</p>}
    {plan.value&&<h3>Preview tree · {short(plan.value.tree)}</h3>}
    {!changed?<Patch value={p.patch}/>:plan.value&&<Patch value={plan.value.patch}/>}
    {plan.value?.remaining===0&&p.branch&&(p.target==='HEAD'||p.target===p.branch)&&
      <div className="nx-tools">{confirm?<><p>Create a local merge commit on {label(p.branch)} from the reviewed tree? A checkpoint will be saved.</p>
        <button onClick={()=>ask(false)}>Cancel</button>
        <button className="nx-primary" onClick={()=>apply({preview:p,choices,plan:plan.value})}>Confirm resolved merge</button></>:
        <button onClick={()=>ask(true)}>Review resolved merge</button>}</div>}
  </fieldset>
}

type ActionRow={id:string,date:number,title:string,detail:string,status:string,point?:boolean}
type Interrupted={head:string,branch:string,other:string,conflicts:string[],patch:string}
function Activity({run,version,select,abort,pending}:{run:Run,version:number,select:(id:string)=>void,abort:(r:Interrupted)=>void,pending:boolean}){
  const [open,show]=useState(false)
  const history=useRead<ActionRow[]>(run,open?'action_history':'',String(version))
  const merge=useRead<Interrupted|null>(run,'pending_merge',String(version))
  const m=merge.value
  return <>
    {merge.error&&<p role="alert">{merge.error}</p>}
    {m&&<details key={version} className="nx-conflict">
      <summary>Merge in progress on {m.branch} · {m.conflicts.length} unresolved</summary>
      <p>Aborting ends this merge. A checkpoint saves tracked files, including conflict markers. It cannot resume the merge or restore untracked files.</p>
      {m.conflicts.map(f=><code key={f}>{f}</code>)}
      <Patch value={m.patch}/>
      <button disabled={pending} onClick={()=>abort(m)}>Save checkpoint and abort merge</button>
    </details>}
    <details open={open} onToggle={e=>show(e.currentTarget.open)}>
      <summary>Recent actions and recovery options</summary>
      <div className="nx-scroll">{history.value?.map((r,i)=>
        <div key={i} style={{padding:'10px 0',borderBottom:'1px solid var(--line)'}}>
          <div className="nx-tools"><strong>{r.title}</strong><code>{short(r.id)}</code><time>{new Date(r.date*1000).toLocaleString()}</time></div>
          <div className="nx-tools"><span>{r.detail} · {r.status}</span>
            {r.point&&<button disabled={pending} onClick={()=>{select(r.id);show(false)}}>Inspect checkpoint</button>}</div>
        </div>)??history.error??'Reading repository history…'}</div>
    </details>
  </>
}
