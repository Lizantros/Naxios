import {useState} from 'react'

type Inspect=(action:string,a:string,b:string)=>Promise<any>
type BlobInfo={path:string,revision:string,oid:string,bytes:number,notice?:string,text?:string}

function Metadata({file}:{file:BlobInfo}){
  return <p className="break-all"><strong>{file.path}</strong> · {file.revision.slice(0,10)} · {file.bytes} bytes<br/>
    <code>{file.oid}</code> {file.notice}</p>
}

function Patch({text}:{text:string}){
  return <pre className="nx-patch max-h-80 overflow-auto whitespace-pre-wrap">{text.split('\n').map((line,i)=>
    <span key={i} className={line.startsWith('+')?'bg-emerald-500/20':line.startsWith('-')?'bg-red-500/20':''}>{line}{'\n'}</span>)}</pre>
}

export function TimeMachine({inspect}:{inspect:Inspect}){
  const [ref,choose]=useState('HEAD')
  const [filter,search]=useState('')
  const [tree,setTree]=useState<any>()
  const [selection,select]=useState<BlobInfo>()
  const [baseline,pin]=useState<BlobInfo>()
  const [diff,compare]=useState<any>()
  const [symbol,name]=useState('')
  const [review,preview]=useState<any>()
  const [receipt,record]=useState<any>()
  const [path,enter]=useState('')
  function plan(spec:object){
    return run(async()=>preview(await inspect('restore_preview',JSON.stringify(spec),'')))
  }
  function apply(){
    return run(async()=>{
      const result=await inspect('restore_reviewed',JSON.stringify(review),'')
      record({...result,reversed:!!review.spec.undo})
    })
  }
  const [trace,show]=useState<any>()
  const [busy,wait]=useState(false)
  const [error,fail]=useState('')
  async function run(fn:()=>Promise<void>){
    wait(true);fail('');compare(undefined);show(undefined);preview(undefined)
    try{await fn()}catch(e){fail(String(e))}finally{wait(false)}
  }
  function clear(){preview(undefined);setTree(undefined);select(undefined);compare(undefined);show(undefined);fail('')}
  return <details><summary>Time machine · Files and function history</summary>
    <p>Read committed files without switching branches. Enter HEAD, a full commit ID or a full branch or tag ref.</p>
    <fieldset disabled={busy}>
      <div className="nx-tools">
        <input aria-label="Revision" value={ref} onChange={e=>{clear();choose(e.target.value)}}/>
        <input aria-label="Filter paths" placeholder="Filter paths" value={filter} onChange={e=>{clear();search(e.target.value)}}/>
        <button disabled={!ref.trim()} onClick={()=>run(async()=>{clear();setTree(await inspect('revision_tree',ref.trim(),filter))})}>Browse revision</button>
      </div>
      {baseline&&<><h3>Comparison base</h3><Metadata file={baseline}/><button onClick={()=>{pin(undefined);compare(undefined)}}>Clear base</button></>}
      {tree&&<>
        <small>{tree.revision.slice(0,10)} · {tree.files.length} files{tree.more?' shown. Narrow the filter to see more.':''}</small>
        <div className="nx-scroll">{tree.files.map((path:string)=>
          <button className="nx-row break-all" key={path} aria-pressed={selection?.path===path} onClick={()=>run(async()=>{
            select(undefined);name('');select(await inspect('revision_file',tree.revision,path))
          })}>{path}</button>)}</div>
      </>}
      {selection&&<>
        <Metadata file={selection}/>
        <div className="nx-tools">
          <button onClick={()=>plan({revision:selection.revision,path:selection.path})}>Preview file restore</button>
          <button onClick={()=>{pin(selection);compare(undefined)}}>Use as comparison base</button>
          {baseline&&<button onClick={()=>run(async()=>compare(await inspect('revision_compare',baseline.revision,
            JSON.stringify({revision:selection.revision,before:baseline.path,after:selection.path}))))}>Compare files</button>}
        </div>
        {diff&&(diff.patch==null?<p>Metadata comparison only. See both object IDs above.</p>:diff.patch?<Patch text={diff.patch}/>:<p>Identical contents</p>)}
        {selection.text!=null&&<>
          <div className="nx-tools">
            <input aria-label="Function name" placeholder="Function name" value={symbol} onChange={e=>{name(e.target.value);show(undefined);preview(undefined)}}/>
            <button disabled={!symbol.trim()} onClick={()=>run(async()=>show(await inspect('symbol_history',selection.revision,
              JSON.stringify({path:selection.path,symbol:symbol.trim()}))))}>Trace function</button>
          </div>
          {selection.path.endsWith('.rs')&&<>
            <button disabled={!symbol.trim()} onClick={()=>plan({revision:selection.revision,path:selection.path,symbol:symbol.trim()})}>Preview Rust body restore</button>
            <small>Only a unique top-level function body changes. The signature stays intact. Rust syntax is checked, types are not.</small>
          </>}
          <small>Estimates the line range of a single fn, def or function declaration using indentation. Up to 50 changes.</small>
          {trace&&<><p>Lines {trace.start}–{trace.end}</p><Patch text={trace.log}/></>}
          <pre className="nx-patch max-h-80 overflow-auto">{selection.text||'(empty file)'}</pre>
        </>}
      </>}
      {tree&&<details>
        <summary>Restore by exact path · including deletions</summary>
        <p>Enter a repository-relative path. If it is missing at {tree.revision.slice(0,10)}, the preview proposes deleting the current tracked file.</p>
        <div className="nx-tools">
          <input aria-label="Exact restore path" value={path} onChange={e=>{enter(e.target.value);preview(undefined)}} placeholder="src/example.rs"/>
          <button disabled={!path} onClick={()=>plan({revision:tree.revision,path})}>Preview path</button>
        </div>
      </details>}
      {review&&<section aria-label="Review restore" className="grid gap-2">
        <h3>{review.kind} · {review.path}</h3>
        <p>{review.spec.undo?'Undo from checkpoint':review.spec.symbol?'Rust body · '+review.spec.symbol:'File at revision'} · {review.revision.slice(0,10)}</p>
        <small>Working file only. A checkpoint is created first. Staged changes stay intact.</small>
        <code className="break-all">{review.before} → {review.after}</code>
        {review.patch==null?<p>Binary contents · {review.bytes??0} bytes after restore</p>:<Patch text={review.patch}/>}
        <div className="nx-tools">
          <button onClick={()=>preview(undefined)}>Cancel</button>
          <button className="nx-primary" onClick={apply}>Confirm {review.kind.toLowerCase()}</button>
        </div>
      </section>}
      {receipt&&<div role="status">
        <p>{receipt.reversed?'Undo completed':'Restore completed'} · {receipt.path}</p>
        <small>Checkpoint · <code className="break-all">{receipt.checkpoint}</code></small>
        {!receipt.reversed&&<button onClick={()=>plan({path:receipt.path,undo:receipt.checkpoint})}>Preview undo</button>}
      </div>}
    </fieldset>
    {busy&&<p role="status">Reading Git…</p>}{error&&<p role="alert">{error}</p>}
  </details>
}

export function ReleaseDraft({inspect,project}:{inspect:Inspect,project:string}){
  const [tag,base]=useState('')
  const [end,target]=useState('HEAD')
  const [plan,preview]=useState<any>()
  const [notes,edit]=useState('')
  const [busy,wait]=useState(false)
  const [error,fail]=useState('')
  const [message,status]=useState('')
  function key(p){return JSON.stringify(['naxios.release',project,p.start,p.end])}
  async function generate(){
    wait(true);fail('');preview(undefined);status('')
    try{
      const p=await inspect('release_preview',tag.trim(),end.trim())
      const saved=localStorage.getItem(key(p))
      edit(saved??p.changes.map(c=>'- '+c.subject+' ('+c.sha.slice(0,10)+')').join('\n'))
      preview(p)
      if(saved!==null)status('Restored local notes for this range.')
    }catch(e){fail(String(e))}finally{wait(false)}
  }
  return <details><summary>Release notes · Version preview</summary>
    <p>Review non-merge commits after a tag. Drafts stay on this device. No tag or release is created.</p>
    <div className="nx-tools">
      <input disabled={busy} aria-label="Base tag" placeholder="Base tag, e.g. v1.0.0" value={tag} onChange={e=>{base(e.target.value);preview(undefined)}}/>
      <input disabled={busy} aria-label="End revision" value={end} onChange={e=>{target(e.target.value);preview(undefined)}}/>
      <button disabled={busy||!tag.trim()||!end.trim()} onClick={generate}>{busy?'Reading…':'Preview release'}</button>
    </div>
    {error&&<p role="alert">{error}</p>}
    {plan&&<>
      <h3>{plan.suggested?'Suggested version '+plan.suggested:'Choose a version manually'}</h3>
      <small>{plan.start.slice(0,10)} → {plan.end.slice(0,10)} · {plan.changes.length} changes</small>
      <details><summary>Review evidence</summary>
        <div className="nx-scroll">{plan.changes.map(c=><p key={c.sha}><strong>{c.reason}</strong> · {c.subject} · {c.sha.slice(0,10)}</p>)}</div>
      </details>
      <textarea aria-label="Local release notes" rows={7} className="w-full bg-transparent rounded-lg border p-3" value={notes} onChange={e=>{
        edit(e.target.value)
        try{localStorage.setItem(key(plan),e.target.value);status('Saved locally.');fail('')}catch{fail('Storage unavailable. Copy your notes before leaving.');status('')}
      }}/>
      <button onClick={async()=>{try{await navigator.clipboard.writeText(notes);status('Copied.')}catch{fail('Select the notes to copy manually.')}}}>Copy notes</button>
      <small role="status">{message}</small>
    </>}
  </details>
}
