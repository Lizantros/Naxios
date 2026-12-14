import test from 'node:test'
import assert from 'node:assert/strict'
import {createServer} from 'vite'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {fileURLToPath} from 'node:url'

test('desktop views render accurate actions before any invocation',async()=>{
 const server=await createServer({
   root:fileURLToPath(new URL('../',import.meta.url)),configFile:false,esbuild:{jsx:'automatic'},
   server:{middlewareMode:true,hmr:false,watch:null},optimizeDeps:{noDiscovery:true,include:[]}
 })
 const original=Object.getOwnPropertyDescriptor(globalThis,'localStorage')
 Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{getItem:()=>null}})
 try{
   const {FocusTools,Health,Architecture,CommandPlan,McpRegistration}=await server.ssrLoadModule('/src/Insights.tsx')
   const {Groups}=await server.ssrLoadModule('/src/Groups.tsx')
   const issue={id:'NX-8',title:'Login bug',labels:['bug'],agent:'Claude Code',project_id:'a',description:'[Manual](docs/login.md)',status:'Todo',criteria:[]}
   const snap={active_project_id:'a',repo_path:'fixture',projects:[{id:'a',name:'Demo'},{id:'b',name:'Another'}],
     repo_status:{branch:'feature/test',files:[]},using_real_repo:true,issues:[issue],sprints:[],pre_push_checks:[]}
   const render=(component,extra={})=>renderToStaticMarkup(createElement(component,{snap,issue,...extra}))
   const map=render(Architecture,{head:'fixture-sha',data:{skipped:0,architecture:{nodes:['a b.ts','b.ts'],edges:[{file:'a b.ts',line:4,target:'b.ts',cycle:false}],unresolved:[]}}})
   assert.match(map,/a%20b.ts#L4/)
   assert.match(map,/fixture-sha/)
   assert.match(map,/2 modules/)
   const command=query=>render(CommandPlan,{query})
   assert.match(command('assign one bug to Codex'),/Demo.*feature\/test.*NX-8/s)
   assert.match(command('assign one bug to Codex'),/disabled=""/)
   assert.match(command("next week's authentication sprint"),/Login bug/)
   assert.match(command("next week's Another sprint"),/Select the intended project/)
   assert.match(command("what broke login since v2"),/Read changes since v2/)
   assert.match(render(Groups),/Split by area/)
   assert.match(render(McpRegistration),/Check installation/)
   assert.doesNotMatch(render(McpRegistration),/Update Naxios MCP/)
   for(const agent of ['Gemini CLI','Codex']){
     const html=render(FocusTools,{issue:{...issue,agent}})
     assert.match(html,/I accept this one request without a dollar limit/)
     assert.match(html,/disabled="">Send brief and start/)
     assert.doesNotMatch(html,/Save cap/)
   }
   const focus=render(FocusTools)
   assert.doesNotMatch(focus,/without a dollar limit/)
   assert.match(focus,/docs\/login.md/)
   assert.match(focus,/Session commands/)
   assert.match(focus,/Save cap/)
   assert.match(focus,/Local AI/)
   assert.match(focus,/Insert issue brief/)
   assert.match(focus,/disabled="">Run locally/)
   assert.doesNotMatch(focus,/checked=""[^>]*\/> Allow MCP clients/)
   assert.match(render(Health),/Generate schema/)
   assert.match(render(Health),/Browse revision/)
   assert.doesNotMatch(render(Health),/Confirm (add|replace|delete)/)
   assert.match(render(Health),/disabled="">Preview release/)
   assert.match(render(Health),/No tag or release is created/)
   assert.match(render(Health),/Unavailable\. Add and run a check/)
 }finally{
   await server.close()
   if(original)Object.defineProperty(globalThis,'localStorage',original)
   else delete globalThis.localStorage
 }
})
