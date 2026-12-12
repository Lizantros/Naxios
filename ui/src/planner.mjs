const stop=new Set('add fix the and for new when with from this return const let var function class src use git file test user into true false update docs tests import'.split(' '))
const words=s=>new Set(s.replace(/([a-z])([A-Z])/g,'$1 $2').toLowerCase().split(/[^\p{L}\d]+/u).filter(w=>w.length>=3&&!stop.has(w)))
const changes=b=>b.patch.split('\n').filter(l=>/^[+-]/.test(l)&&!/^([+]{3}|---) /.test(l)).join('\n')
export function match(block,issues){
  const text=block.file+' '+changes(block).replace(/^[+-]\s*export\s+(?=(?:default|const|function|class|interface|type|enum)\b)/gm,'')
  const tokens=words(text),path=words(block.file)
  const ranked=issues.filter(i=>i.status!=='Done').map(i=>{
    const direct=text.toUpperCase().split(/[^A-Z0-9-]/).includes(i.id.toUpperCase())
    const main=words(i.title+' '+(i.labels||[]).join(' ')),description=words(i.description||'')
    const hits=[...tokens].filter(w=>main.has(w)||description.has(w))
    const score=direct?100:Math.min(95,hits.reduce((s,w)=>s+(main.has(w)?27:12)+(path.has(w)?9:0),0))
    return {id:i.id,score,reason:direct?'Exact issue ID':hits.map(w=>path.has(w)?w+' (path)':w).join(', ')}
  }).sort((a,b)=>b.score-a.score)
  const first=ranked[0]
  if(!first||first.score<45)return {id:'',reason:'Insufficient evidence'}
  if(first.score-(ranked[1]?.score||0)<10)return {id:'',reason:'Ambiguous · '+ranked.slice(0,2).map(r=>r.id).join(' / ')}
  return {...first,reason:'Estimated match '+first.score+'/100 · '+first.reason}
}
export function area(file){
  if(/^(ui|frontend|client|web)\/|\.(tsx|css|vue|jsx)$/.test(file))return 'Frontend'
  if(/^(crates|backend|server|api)\/|\.rs$/.test(file))return 'Backend'
  if(/^(docs)\/|\.md$/.test(file))return 'Documentation'
  return ''
}
function relatedArea(block,blocks){
  const base=area(block.file)
  if(base==='Frontend'||base==='Backend')return base
  const stem=file=>file.split('/').pop().toLowerCase().replace(/\.[^.]+$/,'').replace(/[.-](test|spec)$/,'')
  const candidates=new Set(blocks.filter(b=>stem(b.file)===stem(block.file)).map(b=>area(b.file)).filter(a=>a&&a!=='Documentation'))
  return candidates.size===1?[...candidates][0]:base
}
export const identity=b=>JSON.stringify([b.file,b.identity,b.patch])
export function assignments(blocks,issues,byArea,manual){
  const groups={},reasons={},kept=new Map()
  for(const b of blocks){
    const key=identity(b),override=manual.get(key)
    if(override!==undefined){
      groups[b.id]=override
      kept.set(key,override)
      reasons[b.id]='Manual assignment'
    }else{
      const guess=byArea?{id:relatedArea(b,blocks),reason:'Path, extension and related filename'}:match(b,issues)
      groups[b.id]=guess.id
      reasons[b.id]=guess.reason
    }
  }
  return {groups,reasons,kept,stale:manual.size-kept.size}
}
const js=/\.[cm]?[jt]sx?$/
function resolve(file,ref){
  const parts=file.split('/').slice(0,-1)
  for(const part of ref.split('/')){
    if(part==='..'){if(!parts.length)return null;parts.pop()}
    else if(part!=='.')parts.push(part)
  }
  return parts.join('/')
}
function additions(b){
  let n=0
  const lines=[]
  for(const l of b.patch.split('\n')){
    const start=l.match(/^@@ .*?\+(\d+)/)
    if(start){n=Number(start[1]);continue}
    if(n&&l.startsWith('+'))lines.push({text:l.slice(1),line:n++})
    else if(n&&l.startsWith(' '))n++
  }
  return lines
}
export function stagedBlocks(raw){
  return (raw||'').split(/^diff --git /m).slice(1).map((patch,i)=>({
    id:-i-1,file:patch.match(/^\+\+\+ b\/(.+)$/m)?.[1]||'',patch
  }))
}
function moduleName(file){
  return file.replace(/\.(?:[cm]?[jt]sx?|py|rs)$/,'').replace(/\/(?:index|__init__|mod)$/,'')
}
function linked(file,ref){
  if(file.endsWith('.py')){
    const dots=ref.match(/^\.+/)?.[0].length||0
    return dots?resolve(file,'../'.repeat(dots-1)+ref.slice(dots).replaceAll('.','/')):ref.replaceAll('.','/')
  }
  if(file.endsWith('.rs')){
    const prefix=file.match(/^(.*?\bsrc)\//)?.[1]
    if(!prefix||!ref.startsWith('crate::'))return null
    return prefix+'/'+ref.slice(7).replaceAll('::','/')
  }
  return resolve(file,ref)
}
function symbols(b){
  const defs=[],imports=[],lines=additions(b)
  let unknown=false
  const language=js.test(b.file)?'js':b.file.endsWith('.rs')?'rs':b.file.endsWith('.py')?'py':''
  if(!language||b.binary)return {defs,imports,unknown:true}
  const addImport=(text,line,context)=>{
    const m=language==='js'?text.match(/^\s*import\s+(?:type\s+)?\{([^}]+)\}\s+from\s+['"]([.][^'"]+)['"]/):
      language==='py'?text.match(/^from\s+([.\w]+)\s+import\s+([\w, ]+)/):
      text.match(/^\s*(?:pub\s+)?use\s+(crate::[\w:]+)::(?:\{([^}]+)\}|(\w+(?:\s+as\s+\w+)?))\s*;/)
    if(!m){
      if(context&&/^\s*(?:import|from|use|pub use)\b/.test(text))unknown=true
      return false
    }
    const target=linked(b.file,language==='js'?m[2]:m[1])
    if(!target){unknown=true;return true}
    for(const item of (language==='js'?m[1]:m[2]||m[3]).split(',')){
      const [name,alias]=item.trim().replace(/^type\s+/,'').split(/\s+as\s+/)
      if(!name)continue
      const call=context&&lines.find(l=>l.text.split(/[^\w$]+/).includes(alias||name))
      if(!context||call)imports.push({b,name,line:call?call.line:line,target})
    }
    return true
  }
  for(const {text,line} of lines){
    const def=language==='js'?text.match(/^\s*export\s+(?:async\s+)?(?:function|const|let|class|interface|type|enum)\s+([\w$]+)/):
      language==='py'?text.match(/^(?:async\s+)?(?:def|class)\s+(\w+)/):
      text.match(/^\s*pub(?:\(crate\))?\s+(?:async\s+)?(?:fn|struct|enum|type|trait|const)\s+(\w+)/)
    if(/\b(?:import|require)\s*\(|\bimportlib\.|\b__import__\s*\(/.test(text))unknown=true
    if(def)defs.push({b,name:def[1],line})
    else if(!addImport(text,line,false)&&/^\s*(import|export|from|use|pub)\b/.test(text))unknown=true
  }
  for(const line of new Set([...(b.imports||[]),...b.patch.split('\n').filter(l=>l.startsWith(' ')).map(l=>l.slice(1))]))addImport(line,0,true)
  return {defs,imports,unknown}
}
export function dependencies(blocks,groups,order,staged='',context={}){
  const exports=[],imports=[],unknown=new Set(),warnings=[],dependent=new Set(),seen=new Set()
  for(const b of [...blocks,...stagedBlocks(staged)]){
    const info=symbols({...b,imports:context[(b.id<0?':':'')+b.file]??b.imports})
    exports.push(...info.defs);imports.push(...info.imports)
    if(info.unknown)unknown.add(b.file)
  }
  const position=b=>b.id<0?-1:order.indexOf(groups[b.id])<0?Infinity:order.indexOf(groups[b.id])
  for(const consumer of imports){
    const candidates=exports.filter(d=>d.name===consumer.name&&
      (js.test(d.b.file)&&js.test(consumer.b.file)||d.b.file.split('.').pop()===consumer.b.file.split('.').pop())&&
      moduleName(d.b.file)===moduleName(consumer.target))
    if(candidates.length>1){unknown.add(consumer.b.file);continue}
    const def=candidates[0]
    if(!def)continue
    if(consumer.b.id>=0&&def.b.id>=0&&groups[consumer.b.id]!==groups[def.b.id])dependent.add(groups[consumer.b.id])
    const key=[consumer.b.id,def.b.id,consumer.name,consumer.b.file].join(':')
    if(position(def.b)<=position(consumer.b)||seen.has(key))continue
    seen.add(key)
    warnings.push({caller:consumer.b.id,provider:def.b.id,group:groups[consumer.b.id],message:consumer.b.file+':'+consumer.line+' imports '+consumer.name+' before '+def.b.file+':'+def.line})
  }
  return {warnings,unknown:[...unknown],dependent}
}
