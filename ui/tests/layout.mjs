// Run against the production build with a deterministic Tauri snapshot.
import { chromium } from 'playwright'
import { preview } from 'vite'
import assert from 'node:assert/strict'
import { PNG } from 'pngjs'

const server = await preview({ preview: { host: '127.0.0.1', port: 4181, strictPort: true } })
const browser = await chromium.launch({ channel: 'msedge' })
try {
  const page = await browser.newPage({ viewport: {width: 1120, height: 700} })
  page.setDefaultTimeout(12000)
  page.on('pageerror', error => console.error('::error::' + error.message))
  await page.addInitScript(() => {
    localStorage.setItem('naxios_lang', 'En')
    const caps = ['ReadProjectContext','CreateAndUpdateIssues','PlanSprints','CreateBranches',
      'CommitChanges','PushToRemote','MergeBranches','DeleteProject','ManageChecks','ManageRepository']
    const snapshot = {
      projects: [{id:'p',name:'Sample',key:'NX'}], active_project_id:'p', issues:[], sprints:[],
      activity:[], approvals:[], audit_log:[], pre_push_checks:[], repo_path:'', using_real_repo:false,
      current_diff:{path:'sample',lines:[],blocks:[],additions:0,deletions:0},
      repo_status:{branch:'main',branches:['main'],ahead:0,behind:0,remote:'origin',
        files:Array.from({length:30}, (_,i)=>({path:'file'+i,file_name:'file'+i,kind:'Modified',staged:false}))},
      conflicts:[], pull_requests:[], recent_commits:[], branch_committed_files:[],
      docs_en:[],tutorial_en:[],mcp_clients:['Claude Code','Codex','Gemini CLI'].map((name,i)=>({
        id:['claude-code','codex','gemini-cli'][i],name,connected:true,
        permissions:Object.fromEntries(caps.map((cap,j)=>[cap,['Allowed','Blocked','Approval'][(i+j)%3]]))
      }))
    }
    window.__TAURI_INTERNALS__ = { invoke: async () => snapshot }
  })
  await page.goto('http://127.0.0.1:4181')
  const video = page.locator('video').first()
  await video.dispatchEvent('ended')
  await page.waitForTimeout(100)
  await video.dispatchEvent('ended')
  await page.locator('main').getByText('MCP & Agents', {exact:true}).first().click()
  for (const width of [1120,1440]) {
    await page.setViewportSize({width,height:700})
    for (const name of ['Codex','Gemini CLI','Claude Code']) {
      await page.getByText(name,{exact:true}).click()
      const rows = page.locator('main button').filter({hasText:/Allowed|Blocked|Approval/})
      assert.equal(await rows.count(),10)
      assert.ok(await rows.evaluateAll(buttons => buttons.every(b => {
        const [label,status] = b.children
        const rect = b.getBoundingClientRect()
        return label.getBoundingClientRect().left - rect.left < 22 &&
          rect.right - status.getBoundingClientRect().right < 22 &&
          getComputedStyle(b).textAlign === 'left' && b.scrollWidth <= b.clientWidth
      })), 'Permission alignment failed for '+name)
    }
  }
  await page.setViewportSize({width:1120,height:700})
  await page.locator('header').getByText('Git',{exact:true}).first().click()
  const main = page.locator('main')
  await main.evaluate(el => { el.scrollTop = 0 })
  const fetchButton = main.getByRole('button',{name:'Fetch',exact:true})
  await fetchButton.waitFor()
  const box = await fetchButton.boundingBox()
  const countTint = async () => {
    const {data} = PNG.sync.read(await page.locator('header').screenshot({animations:'disabled'}))
    let count = 0
    for(let i=0;i<data.length;i+=4) if (data[i+1]-data[i]>65) count++
    return count
  }
  await page.waitForTimeout(500)
  const before = await countTint()
  await main.evaluate((el,delta)=>{el.scrollTop=delta},box.y-10)
  await page.waitForTimeout(500)
  assert.ok((await fetchButton.boundingBox()).y < 40,'Git toolbar did not scroll behind header')
  assert.ok(await countTint() < before + 160,'Git button tint leaked into the header')
} catch (e) {
  console.error('::error::'+String(e).split('\n')[0])
  throw e
} finally {
  await browser.close()
  server.httpServer.close()
}
