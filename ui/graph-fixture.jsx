import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import {Workspace} from './src/Workspace'

const app=createRoot(document.querySelector('#root'))
const output=document.querySelector('#result')
const rows=window.fixture
let late
window.__TAURI_INTERNALS__={invoke:(name,args)=>{
  if(name!=='git_workspace'||args.action!=='history'||args.a!=='100')throw Error('Unexpected request')
  if(args.projectId==='slow')return new Promise(resolve=>{late=resolve})
  return Promise.resolve(rows)
}}
const show=id=>flushSync(()=>app.render(<Workspace snap={{active_project_id:id,repo_path:id,using_real_repo:true,issues:[]}} page="history" openIssue={()=>{}}/>))
const buttons=()=>document.querySelectorAll('[aria-label="Commit graph"] button')
function check(ok,why){if(!ok){output.textContent='FAIL '+why;throw Error(why)}}
show('slow')
show('new')
const observer=new MutationObserver(()=>{
  if(buttons().length!==100)return
  observer.disconnect()
  check(buttons()[99].getBoundingClientRect().height>0,'no layout')
  late([['stale','','','test','','old project']])
  setTimeout(()=>{
    check(buttons().length===100&&buttons()[0].textContent.includes('NX-100000'),'mixed repositories')
    output.textContent='PASS 100 rows laid out, stale result discarded'
  },100)
})
observer.observe(document.querySelector('#root'),{childList:true,subtree:true})
