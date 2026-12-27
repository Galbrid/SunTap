const fs = require('node:fs/promises')
const path = require('node:path')
const valid = /^\d{8}-\d{6}-[a-f0-9]+\.jsonl$/

function parseRun(id, raw) {
  let task='', live=false, status='interrupted', summary='', pending='', model='', error=''
  const actions=[], memory=[], proposals=new Map()
  let conversation=false,project=null
  for(const line of raw.split('\n')){
    let e
    try { e=JSON.parse(line) } catch { continue }
    if(!e)continue
    if(e.type==='session'){ live=!!e.live; model=e.provider }
    if(e.type==='suntap_task'||e.type==='orbit_task')task=e.task
    if(e.type==='project_window')project=e.window
    if(e.type==='conversation_mode')conversation=true
    if(!task&&e.type==='turn') task=e.context?.match(/^Task: (.+)/)?.[1]||''
    if(e.type==='turn_done'&&typeof e.text==='string'){
      const match=e.text.match(/^(?:click|double) [^\n]+\n(?:wait \d+\n)?(type "[^\n]+")(?=\n|$)/)
      if(match)proposals.set(e.turn,match[1])
    }
    if(e.type==='step_memory'){
      memory.push(String(e.action).slice(0,220))
      pending=e.pending||''
    }
    if(e.type==='timing'){
      const x=e.extra||{}
      const state=x.error?'Failed':x.skipped||x.repeat_skipped||x.verdict==='deny'?'Skipped':
        !live?'Preview':x.verdict==='allow'?'Dispatched':'Recorded'
      actions.push({turn:e.turn,state,command:String(e.command).slice(0,300)})
    }
    if(e.type==='run_done'){status=e.status;summary=e.summary;error=e.error}
  }
  if(!task)return null
  const last=actions.at(-1)
  if(!memory.length&&last?.state==='Dispatched'&&/^(click|double) /.test(last.command)){
    pending=proposals.get(last.turn)||''
  }
  const notes=memory.length?memory.slice(-8).map(a=>'Sent: '+a):
    actions.slice(-8).map(a=>a.state+': '+a.command)
  if(pending&&status!=='done')notes.push('Proposed only, verify focus again: '+pending.slice(0,280))
  const blockedClick=status==='stuck'?error?.match(/\bclick \d+ \d+(?: left)?\b/)?.[0]:null
  return {id,task,live,conversation,status,summary:summary||error||'',model,actions,notes,blockedClick,project}
}
async function readRun(dir,id){
  if(!valid.test(id))return null
  try{return parseRun(id,await fs.readFile(path.join(dir,id),'utf8'))}catch{return null}
}
async function recent(dir){
  const items=[]
  for(const id of (await fs.readdir(dir).catch(()=>[])).filter(v=>valid.test(v)).sort().reverse().slice(0,100)){
    const run=await readRun(dir,id)
    if(run)items.push({id,task:run.task,status:run.status,count:run.actions.length})
  }
  return items
}
async function recordLocal(dir,task,live,result){
  const stamp=new Date().toISOString().slice(0,19).replace(/[-:]/g,'').replace('T','-')
  const id=stamp+'-'+require('node:crypto').randomBytes(3).toString('hex')+'.jsonl'
  const entries=[{type:'session',live,provider:'Local tools'},{type:'suntap_task',task},
    ...result.summary.split('\n').slice(1).map((command,i)=>({
      type:'timing',turn:i+1,command,extra:{verdict:'allow'}
    })),{type:'run_done',status:result.status,summary:result.summary}]
  await fs.mkdir(dir,{recursive:true})
  await fs.writeFile(path.join(dir,id),entries.map(row=>JSON.stringify(row)).join('\n')+'\n',{flag:'wx'})
}
module.exports={recent,readRun,parseRun,recordLocal}
