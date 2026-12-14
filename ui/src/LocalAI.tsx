import {useState,useEffect} from 'react'
import {invoke} from '@tauri-apps/api/core'
import type {AppSnapshot,Issue} from './types'

type Route={operation:string,provider:string,model:string,port:number,allow_mcp:boolean}
const operations={commit:'Commit message',classification:'Issue classification',review:'Code review',docs:'Documentation',conflicts:'Conflict resolution'}
const ports={'ollama':11434,'llama.cpp':8080}

export function LocalAI({snap,issue}:{snap:AppSnapshot,issue?:Issue}){
  const [routes,setRoutes]=useState<Route[]>([])
  const [op,choose]=useState(issue?'classification':'commit')
  const [provider,setProvider]=useState('ollama')
  const [port,setPort]=useState(11434)
  const [models,list]=useState<string[]>([])
  const [model,select]=useState('')
  const [allow,share]=useState(false)
  const [busy,wait]=useState(false)
  const [message,status]=useState('')
  const [error,fail]=useState('')
  const [input,write]=useState('')
  const [response,show]=useState('')
  const current=routes.find(r=>r.operation===op)
  const call=<T,>(action:string,payload:unknown={})=>invoke<T>('task_action',{projectId:snap.active_project_id,action,payload})
  const saved=current&&current.port===port&&current.provider===provider&&current.model===model&&current.allow_mcp===allow
  function reset(){
    list([]);select('');share(false);status('');fail('');show('')
  }
  function load(next:string,items:Route[]){
    const r=items.find(item=>item.operation===next)
    reset();choose(next);setProvider(r?.provider??'ollama');setPort(r?.port??11434)
    if(r){select(r.model);share(r.allow_mcp)}
  }
  useEffect(()=>{
    let active=true
    wait(true)
    call<Route[]>('local_routes').then(items=>{if(active){setRoutes(items);load(op,items)}})
      .catch(e=>{if(active)fail(String(e))}).finally(()=>{if(active)wait(false)})
    return ()=>{active=false}
  },[snap.active_project_id])
  async function run(fn:()=>Promise<void>){
    wait(true);fail('');status('');show('')
    try{await fn()}catch(e){fail(String(e))}finally{wait(false)}
  }
  async function scan(){
    list([])
    const items=await call<string[]>('local_models',{provider,port})
    list(items)
    if(!items.includes(model)){
      if(model)status('Saved model unavailable. Select a replacement.')
      select('');share(false)
    }
    if(!items.length)status('No local models found. Start a model and retry.')
  }
  async function save(action:string){
    const items=await call<Route[]>(action,{provider,port,model,operation:op,allow_mcp:allow})
    setRoutes(items);load(op,items);status(action==='local_clear'?'Removed for this operation.':'Saved for this project.')
  }
  async function send(text:string){
    const result=await call<{output:string}>('local_run',{operation:op,input:text,expected:current})
    show(result.output)
  }
  return <details className="nx-workspace">
    <summary>Local AI · {routes.length} of 5 configured</summary>
    <fieldset disabled={busy} className="grid min-w-0 gap-3 mt-3">
      <div className="nx-tools">{Object.entries(operations).map(([id,title])=>
        <button key={id} aria-pressed={op===id} onClick={()=>{load(id,routes);write('')}}>{title}</button>)}</div>
      <div className="nx-tools">
        <label>Runtime<select value={provider} onChange={e=>{reset();setProvider(e.target.value);setPort(ports[e.target.value])}}>
          <option value="ollama">Ollama</option><option value="llama.cpp">llama.cpp</option>
        </select></label>
        <label>Port <input type="number" min={1024} max={65535} value={port||''} onChange={e=>{reset();setPort(+e.target.value)}}/></label>
        <button disabled={!Number.isInteger(port)||port<1024||port>65535} onClick={()=>run(scan)}>Refresh models</button>
        <label>Model<select value={model} onChange={e=>{select(e.target.value);share(false);show('');status('')}}>
          <option value="">Select a model</option>
          {[...new Set([...models,...(model?[model]:[])])].map(id=><option key={id}>{id}</option>)}
        </select></label>
      </div>
      <label><input type="checkbox" checked={allow} onChange={e=>share(e.target.checked)}/> Allow MCP clients with project read permission to send prompts for this operation</label>
      <div className="nx-tools">
        <button disabled={!model||!!saved||(!models.includes(model)&&!(model===current?.model&&provider===current?.provider&&port===current?.port))} onClick={()=>run(()=>save('local_save'))}>Save model</button>
        {current&&<button onClick={()=>run(()=>save('local_clear'))}>Remove saved model</button>}
      </div>
      <small>Destination · 127.0.0.1:{port} · {model||'No model selected'}. Only the operation instruction and the submitted text are sent. Use a trusted local runtime. A server can forward data independently.</small>
      {issue&&<button onClick={()=>{show('');write([issue.id+' '+issue.title,issue.description,...issue.criteria.map(c=>c.text)].join('\n'))}}>Insert issue brief</button>}
      <textarea rows={4} className="w-full bg-transparent rounded-lg border p-3" aria-label="Local model input" placeholder="Review the text before sending" value={input} onChange={e=>{show('');write(e.target.value)}}/>
      <div className="nx-tools">
        <button disabled={!saved} onClick={()=>run(()=>send('Return a short test response.'))}>Test connection</button>
        <button className="nx-primary" disabled={!saved||!input.trim()||new TextEncoder().encode(input).length>32768} onClick={()=>run(()=>send(input))}>Run locally</button>
        {response&&<button onClick={()=>navigator.clipboard.writeText(response).then(()=>status('Copied.')).catch(()=>fail('Copy failed. Select the result manually.'))}>Copy result</button>}
      </div>
    </fieldset>
    {error&&<p role="alert">{error}</p>}
    <small role="status">{busy?'Working…':message}</small>
    {response&&<pre className="nx-patch max-h-80 overflow-auto whitespace-pre-wrap">{response}</pre>}
  </details>
}
