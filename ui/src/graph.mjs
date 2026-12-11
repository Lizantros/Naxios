// Track each outstanding parent until its row. A merge can introduce multiple lanes.
export function layout(rows) {
  let lanes=[]
  return rows.map(row=>{
    const [id,raw]=row
    const parents=raw.split(' ').filter(Boolean)
    if(!lanes.includes(id))lanes.push(id)
    const col=lanes.indexOf(id), before=[...lanes]
    lanes.splice(col,1,...parents.filter(p=>!lanes.includes(p)))
    const positions=new Map(lanes.map((p,i)=>[p,i]))
    const edges=before.flatMap((ref,i)=>(ref===id?parents:[ref]).map(p=>[i,positions.get(p)]))
    return {row,col,edges,width:Math.max(before.length,lanes.length)}
  })
}
