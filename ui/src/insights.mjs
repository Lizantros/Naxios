export function nextWeek(now=new Date()){
  const day=new Date(now.getFullYear(),now.getMonth(),now.getDate(),12)
  const format=()=>[day.getFullYear(),String(day.getMonth()+1).padStart(2,'0'),String(day.getDate()).padStart(2,'0')].join('-')
  day.setDate(day.getDate()+7-(day.getDay()+6)%7)
  const start=format()
  day.setDate(day.getDate()+6)
  return start+' – '+format()
}

export function parseRequest(text,issues,now=new Date()){
  const query=text.trim().replace(/[?!.]+$/,'')
  const release=query.match(/^(?:show (?:me )?)?(?:changes?|what changed|what broke (.+?)|regressions? (?:in|for) (.+?)) since (?:tag )?(\S+)$/i)
  if(release)return {tag:release[3],topic:release[1]||release[2]||''}
  const open=issues.filter(i=>i.status!=='Done')
  const assign=query.match(/^assign (one|two|three|four|five|[1-9]\d?) (bugs?|issues?) to (codex|claude(?: code)?|gemini(?: cli)?|me)$/i)
  if(assign){
    const count=Number(assign[1])||['','one','two','three','four','five'].indexOf(assign[1].toLowerCase())
    const agent=/^claude/i.test(assign[3])?'Claude Code':/^gemini/i.test(assign[3])?'Gemini CLI':/^me$/i.test(assign[3])?'Me':'Codex'
    return {count,agent,items:open.filter(i=>/^issue/i.test(assign[2])||/\b(bugs?|defect|regression)\b/i.test([i.title,...i.labels].join(' ')))}
  }
  const sprint=query.match(/^(?:(?:create|plan|schedule) (?:an? )?)?(?:next week(?:['’]s)? (.+?) sprint|(.+?) sprint (?:for )?next week)$/i)
  if(sprint){
    const topic=sprint[1]||sprint[2]
    const terms=topic.toLowerCase().split(/\s+/)
    return {name:topic+' sprint',range:nextWeek(now),items:open.filter(i=>{
      const body=[i.title,i.description,...i.labels].join(' ').toLowerCase()
      return terms.every(t=>t==='authentication'?/\b(auth|authentication|login|sign[ -]?in)\b/.test(body):body.includes(t))
    })}
  }
  return null
}

export function report(text){
  const clean=text.replace(/\x1b\[[\d;]*m/g,'')
  const cargo=[...clean.matchAll(/test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored/g)]
  const node=['pass','fail','skipped'].map(k=>clean.match(new RegExp('^(?:ℹ|#) '+k+' (\\d+)','m'))?.[1])
  if(!cargo.length&&node.includes(undefined))return null
  const [pass,fail,skip]=cargo.length?[1,2,3].map(n=>cargo.reduce((s,m)=>s+Number(m[n]),0)):node.map(Number)
  return {pass,fail,skip,rate:pass+fail?Math.round(1000*pass/(pass+fail))/10:null}
}

export function rank(changes,topic){
  const terms=[...new Set(topic.toLowerCase().match(/[a-z0-9]{3,}/g)||[])]
  return changes.map(c=>({...c,hits:terms.filter(t=>c.subject.toLowerCase().includes(t))}))
    .sort((a,b)=>b.hits.length-a.hits.length)
}

export function inactiveIssues(issues,times,days,zone,now=Date.now()){
  const format=new Intl.DateTimeFormat('en-CA',{timeZone:zone,year:'numeric',month:'numeric',day:'numeric'})
  const midnight=t=>{
    const v=Object.fromEntries(format.formatToParts(t).map(p=>[p.type,Number(p.value)]))
    return Date.UTC(v.year,v.month-1,v.day)
  }
  const today=midnight(now)
  const open=issues.filter(i=>i.status!=='Done')
  const missing=open.filter(i=>!Number.isFinite(times[i.id]))
  const rows=open.filter(i=>Number.isFinite(times[i.id])).map(i=>({issue:i,days:(today-midnight(times[i.id]*1000))/86400000})).filter(r=>r.days>=days).sort((a,b)=>b.days-a.days)
  return {missing,rows}
}
