import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {build,createServer} from 'vite'
import {mkdtempSync,writeFileSync,existsSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
import {fileURLToPath,pathToFileURL} from 'node:url'
import {join} from 'node:path'
import {cpus,platform} from 'node:os'
import assert from 'node:assert/strict'

const root=fileURLToPath(new URL('../',import.meta.url))
const dir=mkdtempSync(join(root,'target','graph-'))
const git=(args,input)=>execFileSync('git',args,{cwd:dir,input,encoding:'utf8',windowsHide:true})
git(['init','-q','-b','main'])
const records=[]
for(let n=1;n<=100000;n++){
  const title='NX-'+n+' fixture'
  records.push('commit refs/heads/main\ncommitter Fixture <test@example.invalid> '+(1600000000+n)+' +0000\ndata '+title.length+'\n'+title+'\n\n')
}
git(['fast-import','--quiet'],records.join(''))
const probe=join(root,'target','debug','examples','history_probe'+(platform()==='win32'?'.exe':''))
const [latency,data]=execFileSync(probe,[dir],{encoding:'utf8',windowsHide:true}).split(/\r?\n/)
const rows=JSON.parse(data)
assert.equal(rows.length,100)
assert.equal(rows.at(-1)[5],'NX-99901 fixture')
assert.equal(git(['rev-list','--count','HEAD']).trim(),'100000')
console.log(cpus()[0].model,platform(),git(['version']).trim(),dir,'Git ms:',latency)
// Render the actual Workspace tree with only its asynchronous history read supplied synchronously.
const server=await createServer({root:join(root,'ui'),configFile:false,esbuild:{jsx:'automatic'},
  server:{middlewareMode:true,hmr:false,watch:null},optimizeDeps:{noDiscovery:true,include:[]},
  plugins:[{name:'snapshot-history',enforce:'pre',transform(code,id){
    if(!id.endsWith('/Workspace.tsx'))return
    const query="const rows=useRead<string[][]>(run,'history',String(count),String(revision))"
    assert.ok(code.includes(query),'Check the history query before measuring')
    return code.replace(query,'const rows={value:snap.fixtureRows}')
  }}]})
try{
  const {Workspace}=await server.ssrLoadModule('/src/Workspace.tsx')
  const start=performance.now()
  const html=renderToStaticMarkup(createElement(Workspace,{page:'history',
    snap:{active_project_id:'bench',repo_path:dir,using_real_repo:true,issues:[],fixtureRows:JSON.parse(data)}}))
  const ms=Number(latency)+performance.now()-start
  assert.equal(html.match(/class="nx-row"/g)?.length,100)
  assert.ok(html.includes('NX-100000')&&html.includes('NX-99901'))
  console.log('Git plus static React markup (no webview or IPC):',ms.toFixed(1),'ms')
  assert.ok(ms<2000)
}finally{await server.close()}
if(!process.argv.includes('--browser'))process.exit(0)
const entry=join(dir,'index.html')
await build({configFile:false,publicDir:false,root:join(root,'ui'),esbuild:{jsx:'automatic'},logLevel:'error',
  build:{outDir:dir,emptyOutDir:false,cssCodeSplit:false,
    rollupOptions:{input:join(root,'ui','graph-fixture.jsx'),output:{format:'iife',entryFileNames:'graph.js',assetFileNames:'graph[extname]'}}}})
writeFileSync(entry,'<!doctype html><link rel="stylesheet" href="graph.css"><div id="root"></div><output id="result">pending</output><script>window.fixture='+data+';</script><script src="graph.js"></script>')
const browser=process.env.NAXIOS_TEST_BROWSER||'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe'
assert.ok(existsSync(browser),'Set NAXIOS_TEST_BROWSER to a Chromium executable')
const html=execFileSync(browser,['--headless','--no-first-run','--disable-background-networking','--disable-extensions','--user-data-dir='+join(dir,'profile'),'--virtual-time-budget=3500','--dump-dom',pathToFileURL(entry).href],{windowsHide:true,timeout:25000,encoding:'utf8',maxBuffer:2000000})
const result=html.match(/<output id="result">(.*?)<\/output>/)?.[1]
console.log(result)
assert.match(result||'',/^PASS /)

