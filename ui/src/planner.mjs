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
// Deliberately limited to direct, relative named imports and exported declarations.
export function dependencies(blocks,groups,order,staged=''){
  const exports=[],imports=[],unknown=new Set(),warnings=[],dependent=new Set()
  for(const b of [...blocks,...stagedBlocks(staged)]){
    if(!js.test(b.file)||b.binary){unknown.add(b.file);continue}
    for(const {text,line} of additions(b)){
      const def=text.match(/^\s*export\s+(?:default\s+)?(?:async\s+)?(?:function|const|let|class|interface|type|enum)\s+([\w$]+)/)
      const imp=text.match(/^\s*import\s+(?:type\s+)?\{([^}]+)\}\s+from\s+['"]([.][^'"]+)['"]/)
      if(def&&!/^\s*export\s+default/.test(text))exports.push({b,name:def[1],line})
      else if(imp)for(const item of imp[1].split(',')){
        const name=item.trim().replace(/^type\s+/,'').split(/\s+as\s+/)[0]
        if(name)imports.push({b,name,line,target:resolve(b.file,imp[2])})
      }
      else if(/^\s*(import|export)\b/.test(text))unknown.add(b.file)
    }
  }
  const position=b=>b.id<0?-1:order.indexOf(groups[b.id])<0?Infinity:order.indexOf(groups[b.id])
  for(const consumer of imports){
    const candidates=exports.filter(d=>d.name===consumer.name&&consumer.target&&
      (d.b.file===consumer.target||d.b.file.replace(js,'')===consumer.target||d.b.file.replace(js,'')===consumer.target+'/index'))
    if(candidates.length>1){unknown.add(consumer.b.file);continue}
    const def=candidates[0]
    if(!def)continue
    if(consumer.b.id>=0&&def.b.id>=0&&groups[consumer.b.id]!==groups[def.b.id])dependent.add(groups[consumer.b.id])
    if(position(def.b)<=position(consumer.b))continue
    warnings.push({caller:consumer.b.id,provider:def.b.id,group:groups[consumer.b.id],message:consumer.b.file+':'+consumer.line+' imports '+consumer.name+' before '+def.b.file+':'+def.line})
  }
  return {warnings,unknown:[...unknown],dependent}
}
