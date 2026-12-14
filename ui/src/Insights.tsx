import { useEffect, useState } from 'react'
import { LocalAI } from './LocalAI'
import { StorageHealthPanel } from './StorageHealth'
import { EngineeringSuitePanel } from './EngineeringSuite'
import { TimeMachine,ReleaseDraft } from './Explore'
import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot,Issue } from './types'
import { api } from './api'
import { parseRequest,report,rank,inactiveIssues } from './insights.mjs'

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
export function SchemaDocs({snap}){
  const [folder,change]=useState('migrations')
  const [schema,set]=useState<any>()
  const [error,fail]=useState('')
  const [busy,wait]=useState(false)
  const [copied,mark]=useState(false)
  async function scan(){
    wait(true);fail('');mark(false)
    try{set(await git(snap,'schema_docs',folder))}
    catch(e){fail(String(e))}
    finally{wait(false)}
  }
  const link=r=>r.column+' → '+r.table+'.'+(r.target||'(primary key)')
  const fields=c=>[c.name,c.type,c.pk?'PK '+c.pk:'',c.required?'NOT NULL':''].filter(Boolean).join(' · ')
  const clean=s=>String(s).replace(/[\r\n\t]/g,' ').replaceAll(String.fromCharCode(96),'ʼ')
  const markdown=schema?['# SQLite schema',schema.head,'Migrations applied: '+schema.applied.length,
    ...(schema.failed?['Incomplete. Stopped at '+clean(schema.failed)]:[]),
    ...schema.tables.flatMap(t=>['','## '+clean(t.name),...t.columns.map(c=>'    '+clean(fields(c))),...t.references.map(r=>'    '+clean(link(r)))])].join('\n'):''
  return <details><summary>Database schema · SQLite</summary>
    <p>Read committed SQL migrations in path order. Use a folder with forward migrations only. No connection to your database.</p>
    <div className="nx-tools">
      <input aria-label="Migrations folder" value={folder} disabled={busy} onChange={e=>{change(e.target.value);set(null);fail('');mark(false)}}/>
      <button disabled={busy||!folder} onClick={scan}>{busy?'Reading…':'Generate schema'}</button>
    </div>
    {error&&<p role="alert">{error} {schema&&'Showing the previous scan.'}</p>}
    {schema&&<>
      <p>{schema.head.slice(0,10)} · {schema.tables.length} tables · {schema.applied.length} migrations applied</p>
      {schema.failed&&<p role="alert">Unsupported or invalid SQL in {schema.failed}. This file was rolled back. Later migrations were skipped.</p>}
      <details><summary>Applied files</summary>{schema.applied.map(file=><p key={file}>{file}</p>)}</details>
      <h3>Relationships</h3>
      {schema.tables.flatMap(t=>t.references.map(r=><p key={JSON.stringify([t.name,r.id,r.seq])}><strong>{t.name}</strong>.{link(r)}</p>))}
      {!schema.tables.some(t=>t.references.length)&&<p>No foreign keys in the applied migrations.</p>}
      {schema.tables.map(t=><details key={t.name}><summary>{t.name} · {t.columns.length} columns</summary>
        {t.columns.map(c=><p key={c.name}><code>{fields(c)}</code></p>)}
        {t.references.map(r=><p key={r.id+'-'+r.seq}>{link(r)}</p>)}
      </details>)}
      <button onClick={async()=>{try{await navigator.clipboard.writeText(markdown);mark(true)}catch{fail('Select the Markdown preview to copy manually.')}}}>{copied?'Copied':'Copy schema Markdown'}</button>
      <details><summary>Markdown preview</summary><Output value={markdown}/></details>
    </>}
  </details>
}
export function Architecture({data,head,show,busy}){
  const map=data.architecture
  const [file,pick]=useState(map.nodes[0]||'')
  const [message,status]=useState('')
  const outgoing=map.edges.filter(e=>e.file===file)
  const incoming=map.edges.filter(e=>e.target===file)
  const unknown=map.unresolved.filter(e=>e.file===file)
  const summary=map.nodes.length+' modules · '+map.edges.length+' imports · '+map.edges.filter(e=>e.cycle).length+' edges in cycles · '+map.unresolved.length+' unresolved'
  const limits='Static relative imports only. '+data.skipped+' files skipped.'+(map.truncated?' Partial map (4,000 references).':'')
  function markdown(){
    const link=(name,line=1)=>'['+name.replace(/[\\[\]<>\r\n]/g,'_')+'](./'+name.split('/').map(encodeURIComponent).join('/').replaceAll('(','%28').replaceAll(')','%29')+'#L'+line+')'
    return ['# Module dependencies','',head,'',summary,'',limits,'','## Modules',...map.nodes.map(n=>'- '+link(n)),'','## Imports',
      ...map.edges.map(e=>'- '+link(e.file,e.line)+' → '+link(e.target)+(e.cycle?' (cycle)':'')),
      '','## Unresolved references',...map.unresolved.map(e=>'- '+link(e.file,e.line)+' line '+e.line)].join('\n')
  }
  return <details><summary>Architecture · {summary}</summary>
    <small>{limits} Markdown links are relative to the repository root.</small>
    <div className="nx-tools">
      <select aria-label="Source module" value={file} onChange={e=>pick(e.target.value)}>
        {map.nodes.map(n=><option key={n}>{n}</option>)}
      </select>
      <button disabled={busy||!file} onClick={()=>show({file,line:1})}>View source</button>
      <button onClick={async()=>{try{await navigator.clipboard.writeText(markdown());status('Markdown copied.')}catch{status('Copy failed. Select the preview below.')}}}>Copy Markdown</button>
      <small role="status">{message}</small>
    </div>
    {([['Imports',outgoing],['Imported by',incoming],['Unresolved',unknown]] as [string,any[]][]).map(([title,items]:[string,any[]])=>
      <details key={title}><summary>{title} · {items.length}</summary>
        <div className="nx-scroll">{items.map((e,i)=><div key={i} className="nx-tools">
          {e.target&&<button onClick={()=>pick(title==='Imports'?e.target:e.file)}>{title==='Imports'?e.target:e.file}</button>}
          <button disabled={busy} onClick={()=>show(e)}>{e.file}:{e.line}</button>
          {e.cycle&&<strong>Cycle</strong>}
        </div>)}</div>
      </details>)}
    <details><summary>Markdown preview</summary><Output value={markdown()}/></details>
  </details>
}
export function Health({snap,openIssue}:{snap:AppSnapshot,openIssue:(issue:Issue)=>void}){
  const [scan,setScan]=useState<any>()
  const [days,setDays]=useState(90)
  const [age,setAge]=useState(14)
  const [zone,setZone]=useState(Intl.DateTimeFormat().resolvedOptions().timeZone)
  const [target,setTarget]=useState('HEAD')
  const [simulation,simulate]=useState('')
  const storage='health.hidden.'+snap.active_project_id
  const [hidden,hide]=useState<string[]>(()=>{try{return JSON.parse(localStorage.getItem(storage)||'[]')}catch{return []}})
  function suppress(keys:string[]){hide(keys);localStorage.setItem(storage,JSON.stringify(keys))}
  const key=m=>JSON.stringify([m.kind,m.file,m.name])
  const quiet=scan?.times&&inactiveIssues(snap.issues,scan.times,age,zone,scan.time)
  const data=scan?.maintenance
  async function compare(b){
    setBusy(true);simulate('')
    try{
      const p=await git(snap,'simulate','refs/heads/'+b.name,target)
      const base=target==='HEAD'?scan.head:scan.branches.find(t=>'refs/heads/'+t.name===target)?.sha
      if(p.theirs!==b.sha||p.ours!==base)throw Error('Branch changed. Scan again.')
      simulate([b.name+' → '+target+' · '+p.kind,...p.conflicts,p.patch].join('\n'))
    }catch(e){simulate(String(e))}finally{setBusy(false)}
  }
  const [busy,setBusy]=useState(false)
  const [msg,setMsg]=useState('')
  const [preview,setPreview]=useState('')
  async function reload(){
    setBusy(true);setScan(null);setMsg('');setPreview('');simulate('');setTarget('HEAD')
    try{setScan({...await git(snap,'health'),times:await task(snap,'issue_times',{}).catch(()=>null),time:Date.now()})}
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
    <SchemaDocs key={snap.active_project_id+snap.repo_path} snap={snap}/>
    <TimeMachine inspect={(action,a,b)=>git(snap,action,a,b)}/>
    <ReleaseDraft project={snap.active_project_id} inspect={(action,a,b)=>git(snap,action,a,b)}/>
    {scan&&<>
      <small>Local branches and tracked source · {scan.head.slice(0,10)} · {new Date(scan.time).toLocaleString()}</small>
      <details><summary>TODO and FIXME · {scan.markers?scan.markers.length>500?'500+':scan.markers.length:'Unavailable'}</summary>
        <div className="nx-scroll">{scan.markers?.slice(0,500).map((m,i)=><button key={i} className="nx-row" disabled={busy} onClick={()=>show(m)}>{m.kind} · {m.file}:{m.line}</button>)}</div>
      </details>
      {!data?<p>Maintenance scan unavailable</p>:<>
        {data.architecture&&<Architecture data={data} head={scan.head} show={show} busy={busy}/>}
        <small>JS/TS, Vue, npm and Markdown · {data.files} files · {data.skipped} skipped · {data.links}{data.more?'+':''} links reviewed. {data.dynamic?'Dynamic loading detected. ':''}Verify candidates manually.</small>
        {[['packages','Possibly unused dependencies'],['functions','Possibly unused functions'],['docs','Documentation to review']].map(([id,label])=>{
          const visible=data[id].filter(m=>!hidden.includes(key(m)))
          return <details key={id}><summary>{label} · {visible.length}</summary>
            <div className="nx-scroll">{visible.map((m,n)=><div key={n} className="nx-tools my-2">
              <button disabled={busy} onClick={()=>show(m)}>{m.file}:{m.line} · {m.kind} · {m.name}</button>
              <button onClick={()=>suppress([...hidden,key(m)])}>Dismiss</button>
            </div>)}</div>
          </details>
        })}
        {!!hidden.length&&<button onClick={()=>suppress([])}>Restore {hidden.length} dismissed findings</button>}
      </>}
      <Output value={preview}/>
      <details><summary>Branches with no commits in {days} days · {stale.length}</summary>
        <div className="nx-tools">
          <label>Minimum age<select value={days} onChange={e=>{setDays(+e.target.value);simulate('')}}>{[0,7,30,60,90,180].map(n=><option key={n}>{n}</option>)}</select></label>
          <label>Merge into<select disabled={busy} value={target} onChange={e=>{setTarget(e.target.value);simulate('')}}><option>HEAD</option>{scan.branches.map(b=><option key={b.name} value={'refs/heads/'+b.name}>{b.name}</option>)}</select></label>
        </div>
        <div className="nx-scroll">{stale.map(b=><button className="nx-row" key={b.name} disabled={busy||target==='refs/heads/'+b.name} onClick={()=>compare(b)}>Simulate {b.name} · {b.sha.slice(0,8)} · {new Date(b.time*1000).toLocaleDateString()}</button>)}</div>
        <Output value={simulation}/>
      </details>
      <details><summary>Inactive open issues · {quiet?quiet.rows.length:'Unavailable'}</summary>
        {quiet&&<>
          <div className="nx-tools">
            <label>Days<select value={age} onChange={e=>setAge(+e.target.value)}>{[1,7,14,30,60,90].map(n=><option key={n}>{n}</option>)}</select></label>
            <label>Timezone<select value={zone} onChange={e=>setZone(e.target.value)}>{[...new Set([zone,'UTC',...(Intl as any).supportedValuesOf?.('timeZone')||[]])].map(z=><option key={z}>{z}</option>)}</select></label>
          </div>
          <small>Since last recorded edit or comment at scan time. {quiet.missing.length} without dated activity.</small>
          {quiet.rows.map(r=><button key={r.issue.id} className="nx-row" onClick={()=>openIssue(r.issue)}>{r.issue.id} · {r.days} days · {r.issue.title}</button>)}
        </>}
      </details>
    </>}
    <details><summary>Saved test reports · {reports.filter(r=>r.stats).length} of {reports.length} readable</summary>
      <small>Cargo and Node summaries from saved check output.</small>
      {!reports.length&&<p>Unavailable. Add and run a check below.</p>}
      {reports.map(({stats:s,...c})=>{
        const revision=c.last_output?.match(/^\[Naxios revision ([^\]]+)\]/)?.[1]
        return <details key={c.id}><summary>{c.name} · {s?(s.rate===null?'No tests executed':s.rate+'% passed')+' · '+s.pass+' passed, '+s.fail+' failed, '+s.skip+' skipped':'Summary unavailable'}</summary>
          <p>{revision||'Revision unknown'} {scan&&revision&&!revision.startsWith(scan.head)&&' · Different from scanned HEAD'}</p>
          <Output value={c.last_output}/>
        </details>
      })}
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

function FocusProcesses({snap,issue,row}:{snap:AppSnapshot,issue:Issue,row:any}){
  const [session]=useState(()=>crypto.randomUUID())
  const [review,inspect]=useState<any>()
  const [notes,annotate]=useState('')
  const [approved,approve]=useState(false)
  const [result,reportResult]=useState('')
  useEffect(()=>{inspect(null);approve(false);annotate('')},[row?.path,row?.head,issue.agent])
  const [jobs,setJobs]=useState<any>({})
  const [pending,wait]=useState('')
  const [error,fail]=useState('')
  const [selected,choose]=useState<Record<string,string>>({})
  const request=(op,p={})=>task(snap,'focus_'+op,{session,id:issue.id,...p})
  useEffect(()=>{
    let live=true
    let timer:number
    async function read(){
      try{
        const value=await request('poll')
        if(live)setJobs(value)
      }catch(e){if(live)fail(String(e))}
      if(live)timer=window.setTimeout(read,1000)
    }
    void read()
    return ()=>{live=false;clearTimeout(timer);void request('stop').catch(()=>{})}
  },[])
  async function action(slot,fn){
    wait(slot);fail('')
    if(slot!=='merge'){inspect(null);approve(false)}
    try{await fn();setJobs(await request('poll'))}catch(e){fail(String(e))}finally{wait('')}
  }
  return <div>
    <h3>Session commands</h3>
    <small>Review the command and working directory. Leaving Focus stops both processes.</small>
    {['Server','Test'].map(slot=>{
      const presets=slot==='Server'?['npm run dev','npm start','cargo run']:['cargo test','npm test','node --test']
      const options=[...presets.map(command=>({id:'preset',command,name:command})),...snap.pre_push_checks.filter(c=>c.enabled)]
      const key=o=>JSON.stringify([o.id,o.command])
      const opt=options.find(o=>key(o)===selected[slot])||options[0]
      const job=jobs[slot]
      const active=job?.status==='Running'
      const output=job?.log.join('\n')||''
      return <details key={slot} className="mt-3">
        <summary>{slot} · {job?job.status+' · '+job.seconds+'s':'Idle'}</summary>
        {!active&&<label>Command<select disabled={!!pending} value={key(opt)} onChange={e=>choose({...selected,[slot]:e.target.value})}>
          {options.map(o=><option key={key(o)} value={key(o)}>{o.name}</option>)}
        </select></label>}
        <p><code>{active?job.command:opt.command}</code></p>
        <p>{active?job.path:row?.path} · {(active?job.head:row?.head)?.slice(0,10)}</p>
        {active?<button disabled={!!pending} onClick={()=>action(slot,()=>request('stop',{slot}))}>Stop {slot.toLowerCase()}</button>:
          <button disabled={!row?.detail||!!pending} onClick={()=>action(slot,()=>request('start',{slot,command:opt.command,check:opt.id,path:row.path,head:row.head}))}>{job?'Run again':'Approve and run'}</button>}
        {job&&!active&&<small> Last run · {job.command} · {job.path} · {job.head.slice(0,10)}</small>}
        {/EADDRINUSE|address already in use|port .*in use/i.test(output)&&<p>Port busy. Choose another command or free the port and retry.</p>}
        <Output value={output}/>
      </details>
    })}
    {issue.agent&&row?.task===issue.id&&!row.primary&&<details className="mt-3">
      <summary>Independent review and local merge</summary>
      <p>Use a clean task checkout. Run a test here before requesting review.</p>
      <button disabled={!!pending} onClick={()=>action('review',async()=>{
        reportResult('');annotate('')
        inspect(await request('review',{path:row.path,head:row.head}))
      })}>Review changes against current branch</button>
      {review&&<div className="mt-3 grid gap-2">
        <p>{review.preview.kind} · {review.agent} → {review.preview.branch}</p>
        <code>{review.preview.theirs} → {review.preview.ours}</code>
        <p>{review.test?'Passed · '+review.test:'No qualifying test'} · {review.configured?`${review.used} of ${review.cap} US cents charged or reserved`:'No issue cap · provider cost unavailable'}</p>
        <Output value={review.preview.patch}/>
        <textarea value={notes} className="rounded-lg border p-3" placeholder="Record review findings, including file and line" onChange={e=>{annotate(e.target.value);approve(false)}}/>
        <label><input type="checkbox" checked={approved} onChange={e=>approve(e.target.checked)}/> I independently reviewed this revision and approve its local merge.</label>
        <div className="nx-tools">
          <button disabled={!!pending} onClick={()=>{inspect(null);approve(false)}}>Reject and retain checkout</button>
          <button className="nx-primary" disabled={!!pending||!approved||!review.test||!['Fast-forward','Clean merge'].includes(review.preview.kind)} onClick={()=>action('merge',async()=>{
            const r=await request('merge',{path:row.path,head:row.head,review,approved:review.preview.theirs,independent:approved,notes})
            reportResult(r.result+(r.saved?'':' · Review comment unavailable'));inspect(null);approve(false)
          })}>Merge {review.preview.theirs.slice(0,8)}</button>
        </div>
      </div>}
      <p role="status">{result}</p>
    </details>}
    {error&&<p role="alert">{error}</p>}
  </div>
}

export function McpRegistration({snap}:{snap:AppSnapshot}){
  const [check,setCheck]=useState<any>()
  const [clients,setClients]=useState<any[]>([])
  const [busy,setBusy]=useState(false)
  const [error,fail]=useState('')
  async function run(action:string){
    setBusy(true);fail('')
    try{
      if(action==='inspect'){
        setCheck(undefined)
        setClients(await task(snap,'providers',{}))
      }
      setCheck(await invoke('mcp_registration',{action,expected:check?.fingerprint||''}))
    }catch(e){fail(String(e))}finally{setBusy(false)}
  }
  return <section className="nx-workspace mb-3">
    <h3>Codex MCP</h3>
    <p>Check the registered Windows server in memory and detect installed agent clients.</p>
    <button disabled={busy} onClick={()=>run('inspect')}>{busy?'Checking…':'Check installation'}</button>
    {error&&<p role="alert">{error}</p>}
    {check&&<>
      <p>Registered · {check.registered??'Unavailable'} tools<br/>Bundled · {check.bundled} tools</p>
      <code className="text-xs">{check.path}</code>
      {check.current&&<strong>Registration verified</strong>}
      {check.backup&&<small>Previous configuration saved to {check.backup}</small>}
      {check.canUpdate&&<>
        <p>Install build {check.version} and update the server path in Codex. A backup is created first. Permissions stay unchanged.</p>
        <button className="nx-primary" disabled={busy} onClick={()=>run('update')}>Update Naxios MCP</button>
      </>}
      <small>Running clients can retain an earlier tool list. Reconnect Codex after updating.</small>
    </>}
    {clients.map(c=><details key={c.name}>
      <summary>{c.name} · {c.available?'Detected':'Unavailable'}</summary>
      <small>{c.location||c.message}</small>
    </details>)}
  </section>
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
  const [link,setLink]=useState(()=>localStorage.getItem(key+'.link')||'')
  const [source,setSource]=useState<any>()
  const [funds,setFunds]=useState({cap:0,used:0,configured:false})
  const [uncapped,accept]=useState(false)
  const [clients,setClients]=useState<any[]>([])
  const adapter=clients.find(c=>c.name===issue.agent)
  const candidate=clients.find(c=>c.name===agent)
  const metered=issue.agent==='Claude Code'
  const permitted=adapter?.available&&(metered?cents>0&&cents<=funds.cap-funds.used:uncapped&&!funds.configured)
  useEffect(()=>{accept(false)},[issue.agent,folder,link,seconds,source,issue.title,issue.description])
  async function discover(){setClients(await task(snap,'providers',{}))}
  useEffect(()=>{void discover().catch(e=>setMsg(String(e)))},[])
  const [cap,setCap]=useState(100)
  const [job,setJob]=useState<any>({status:'Idle'})
  const [msg,setMsg]=useState('')
  const [busy,setBusy]=useState(false)
  const row=rows.find(r=>r.path.replaceAll('\\','/')===folder.replaceAll('\\','/'))
  const linked=[...new Set([...files.split('\n'),...Array.from(issue.description.matchAll(/\]\(([^)#]+)(?:#[^)]*)?\)/g),m=>m[1])].filter(f=>/^[^:\\]+\.[A-Za-z0-9]+$/.test(f)))]
  function relink(value:string){setSource(null);setLink(value);localStorage.setItem(key+'.link',value)}
  async function readFile(){
    setSource(null)
    const text=await task(snap,'read_link',{id:issue.id,path:row.path,head:row.head,file:link})
    setSource({path:row.path,head:row.head,file:link,original:text})
    const next=[...new Set([...files.split('\n'),link])].filter(Boolean).join('\n')
    setFiles(next);localStorage.setItem(key+'.files',next)
  }
  const shown=source&&source.path===row?.path&&source.head===row?.head&&link===source.file
  async function submit(file=false){
    const permissions=metered?{cents}:{acceptUncapped:uncapped}
    accept(false)
    setJob(await task(snap,'review',{id:issue.id,issue,provider:issue.agent,path:row.path,head:row.head,seconds,...permissions,...(file?source:{})}))
  }
  const [history,setHistory]=useState<any[]>([])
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
        const runs=await task(snap,'history',{id:issue.id})
        if(live)setHistory(runs)
        if(value.status!=='Running'){
          const current=await task(snap,'budget',{id:issue.id})
          if(live){setFunds(current);setCap(current.cap||100)}
        }
        if(live){
          setJob(value)
          if(value.status==='Running')timer=window.setTimeout(poll,1000)
        }
      }catch(e){if(live)setMsg(String(e))}
    }
    void poll()
    return ()=>{live=false;clearTimeout(timer)}
  },[running,key])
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
      <details>
        <summary>Linked files and docs · {linked.length}</summary>
        <div className="nx-tools">{linked.map(file=><button key={file} onClick={()=>relink(file)}>{file}</button>)}</div>
        <div className="nx-tools">
          <input aria-label="Repository file" value={link} onChange={e=>relink(e.target.value)} placeholder="Relative path, e.g. docs/guide.md"/>
          <button disabled={busy||!row?.detail||!link} onClick={()=>execute(readFile)}>Open and remember</button>
        </div>
        <small>If a file moved, edit the path and remove the old entry from your notes.</small>
        {shown&&<Output value={source.original}/>}
      </details>
      {!row?.detail?<p>Checkout unavailable. Choose another folder or refresh.</p>:<>
        <small>{row.head.slice(0,8)} · {row.detail.changed} changes · Opening keeps existing edits in place.</small>
        <div className="nx-tools">{['edit_worktree','open_worktree'].map(action=><button key={action} disabled={busy} onClick={()=>execute(async()=>setMsg(await git(snap,action,row.path)))}>{action==='edit_worktree'?'Open VS Code':'Open folder'}</button>)}
          <button disabled={busy} onClick={()=>execute(async()=>setReview(await git(snap,'worktree_preview',row.head,issue.id)))}>Preview isolated copy</button>
        </div>
        {review&&review.base===row.head&&<div>Only committed files from {review.base.slice(0,8)} → {review.destination}
          <button disabled={busy} onClick={()=>execute(async()=>{const path=await git(snap,'provision_worktree',JSON.stringify(review));await load();select(path.replaceAll("\\","/"))})}>Create {review.branch}</button></div>}
        {row.detail.summary.map((f,i)=><button className="text-left" key={i} onClick={()=>{const next=[...new Set([...files.split('\n'),f.slice(3)])].filter(Boolean).join('\n');setFiles(next);localStorage.setItem(key+'.files',next)}}>+ {f}</button>)}
      </>}
      <FocusProcesses snap={snap} issue={issue} row={row}/>
      {row?.detail&&<details><summary>Recent commits · {row.branch||row.head.slice(0,8)}</summary>
        {row.detail.recent?.map(c=><p key={c}>{c}</p>)}
      </details>}
    </>}
    <LocalAI key={key} snap={snap} issue={issue}/>
    <h3>Task handoff</h3>
    <button disabled={busy} onClick={()=>execute(discover)}>Refresh agent detection</button>
    {candidate&&<small>{candidate.location||candidate.message}</small>}
    <div className="nx-tools">
      <select aria-label="Assign to" value={agent} onChange={e=>setAgent(e.target.value)}>{['Me','Claude Code','Codex','Gemini CLI'].map(a=><option key={a}>{a}</option>)}</select>
      <button disabled={busy||running||agent!=='Me'&&!candidate?.available} onClick={()=>execute(async()=>{await task(snap,'plan',{items:[issue],agent});refresh(await api.getState());setMsg('Assigned to '+agent)})}>Assign {issue.id}</button>
      <button onClick={()=>execute(async()=>{await navigator.clipboard.writeText([issue.id+' '+issue.title,issue.description,...issue.criteria.map(c=>(c.completed?'[x] ':'[ ] ')+c.text),row?.path].join('\n'));setMsg('Brief copied')})}>Copy brief</button>
    </div>
    {issue.agent&&<details key={issue.agent}><summary>{issue.agent} · review brief</summary>
      <p>Send the issue ID, title, description and criteria to {issue.agent}. Requires a linked, isolated checkout for {issue.id}. Charges may apply.</p>
      <small>{adapter?.location||adapter?.message}</small>
      <div className="nx-tools">
        <label>Seconds <input type="number" min="5" max="900" value={seconds} onChange={e=>limit(+e.target.value)}/></label>
        {metered?<><p>Issue budget · {funds.used} of {funds.cap} US cents charged or reserved. Unreported costs retain the reservation.</p>
        <label>Issue cap (US cents) <input type="number" min="0" max="10000" value={cap} onChange={e=>setCap(+e.target.value)}/></label>
        <button disabled={busy||running} onClick={()=>execute(async()=>setFunds(await task(snap,'set_budget',{id:issue.id,cap})))}>Save cap</button>
        <label>CLI budget per run (US cents) <input type="number" min="1" max="500" value={cents} onChange={e=>budget(+e.target.value)}/></label></>:
        <>
          <p>{issue.agent==='Codex'?'Codex uses a read-only sandbox.':'Gemini runs in plan mode.'} The client can inspect additional checkout context. Use trusted projects only.</p>
          {funds.configured?<p role="alert">This issue has a spending cap. Choose Claude Code to enforce it.</p>:
            <label><input type="checkbox" checked={uncapped} disabled={busy||running} onChange={e=>accept(e.target.checked)}/> I accept this one request without a dollar limit. Usage may be billed by {issue.agent}.</label>}
        </>}
        <button disabled={busy||running||!permitted||!row?.detail||row.primary||row.task!==issue.id} onClick={()=>execute(()=>submit())}>Send brief and start</button>
        {shown&&issue.agent!=='Gemini CLI'&&<details className="min-w-0">
          <summary>Request a single edit · {source.file}</summary>
          <p>Send the file and issue details to {issue.agent}. Review for private content. You approve writing a proposed replacement separately.</p>
          <Output value={source.original}/>
          <button disabled={busy||running||!permitted||row.primary||row.task!==issue.id||!!row.detail?.changed}
            onClick={()=>execute(()=>submit(true))}>Send this file for a proposed edit</button>
        </details>}
      </div>
    </details>}
    {history.length>0&&<details>
      <summary>Review history · {history.length}</summary>
      {history.map(run=><p key={run.id}>
        <strong>{run.provider} · {run.status}</strong> · {run.seconds}s · <code>{run.revision.slice(0,8)}</code><br/>
        {new Date(run.started*1000).toLocaleString()} · {run.charged_cents!=null?run.charged_cents+'¢ charged':run.reserved_cents!=null?run.reserved_cents+'¢ reserved':'Cost unavailable'}
      </p>)}
    </details>}
    {job.budget_error&&<p role="alert">Could not finalize this run. {job.budget_error}</p>}
    {job.status!=='Idle'&&<div>{job.status} · {job.seconds}s {job.cost!=null&&' · $'+job.cost}
      {running&&<button onClick={()=>execute(async()=>{await task(snap,'stop',{id:issue.id})})}>Stop review</button>}
      {job.provider&&<p>{job.provider} · {job.uncapped?'Provider-billed · cost unavailable':'Budgeted request'}</p>}
      <Output value={job.output}/>
      {job.edit&&<div>
        <p>{job.path} · {job.head.slice(0,8)} · {job.edit.file}</p>
        <strong>Replace</strong><Output value={job.edit.before}/>
        <strong>With</strong><Output value={job.edit.after||'(delete selection)'}/>
        <button disabled={busy||job.applied||job.path!==row?.path||job.head!==row?.head} onClick={()=>execute(async()=>{
          await task(snap,'apply_edit',{id:issue.id,edit:job.edit,path:job.path,head:job.head})
          setJob({...job,applied:true});setSource(null);await load()
        })}>{job.applied?'Applied locally':'Apply this replacement to '+job.edit.file}</button>
      </div>}
    </div>}
    <p role="status">{busy?'Working…':msg}</p>
    <StorageHealthPanel />
    <EngineeringSuitePanel />
  </section>
}
