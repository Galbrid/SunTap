import React,{useState,useEffect} from 'react'
import './setup.css'
import './splash.css'
import Account from './Account.jsx'

const models={
  gemini:['Google Gemini','gemini-2.5-flash'],
  openai:['OpenAI','gpt-4.1-mini'],
  anthropic:['Anthropic','claude-sonnet-4-5'],
  openrouter:['OpenRouter','openai/gpt-4.1-mini'],
  ollama:['Ollama (local)','gemma3:4b']
}
const {setup,send,listen}=window.suntap
function Credentials({info,submit,busy,fail,setBusy}){
  const saved=info.settings
  const [vendor,choose]=useState(saved.vendor||'gemini')
  const local=vendor==='ollama'
  const existing=saved.vendor===vendor&&info.remaining>0&&!local
  const [key,changeKey]=useState(''),[port,setPort]=useState(saved.port||11434)
  const [list,setList]=useState([]),[model,setModel]=useState(''),[checking,check]=useState(false)
  const [useSaved,reuse]=useState(false)
  const [expiry,date]=useState(''),[pending,queue]=useState([]),[progress,report]=useState('')
  const [catalog,remember]=useState([])
  const data={vendor,key:key.trim(),port:Number(port),useSaved,model,expiry}
  function reset(){setList([]);setModel('');fail('');queue([]);remember([]);report('')}
  useEffect(()=>{
    if(!catalog.length||busy)return
    let active=true
    const timer=setInterval(async()=>{
      try{
        const result=await setup('discover',data)
        if(!active||!result.models)return
        const ids=result.models
        const added=ids.filter(id=>!catalog.includes(id))
        setList(old=>old.filter(id=>ids.includes(id)))
        if(!ids.includes(model))setModel('')
        queue(old=>[...added,...old.filter(id=>ids.includes(id))])
        remember(ids)
      }catch{}
    },300000)
    return ()=>{active=false;clearInterval(timer)}
  },[catalog,busy,model])
  async function scan(more=false){
    check(true);setBusy(true);fail('')
    try{
      let candidates=pending
      const accepted=more?[...list]:[]
      if(!more){
        reset();report('Fetching the latest model list…')
        const result=await setup('discover',data)
        if(result.error)return fail(result.error)
        remember(result.models)
        candidates=result.models
      }
      const limit=Math.min(local?1:5,candidates.length)
      const issues=new Set()
      let consecutiveLimits=0
      for(let i=0;i<limit;i++){
        const id=candidates[i]
        report('Testing '+(i+1)+' of '+limit+' · '+id)
        const result=await setup('testModel',{...data,model:id})
        if(vendor==='gemini'&&/HTTP 429\b/.test(result.error||'')){
          issues.add(id+' reached a quota limit.')
          if(++consecutiveLimits===2){
            queue(candidates.slice(i+1))
            fail('Two consecutive quota limits. Testing paused. '+[...issues].join(' '))
            return
          }
          continue
        }
        consecutiveLimits=0
        if(result.supported){
          accepted.push(id)
          setList([...accepted])
          if(vendor==='gemini'&&accepted.length>=(more?list.length:0)+2){
            queue(candidates.slice(i+1))
            return
          }
        }else{
          const issue=result.error||'Model check failed.'
          issues.add(issue)
          if(/HTTP (429|401)|Python|timed out/i.test(issue)){
            queue(candidates.slice(i));fail(issue);return
          }
        }
      }
      queue(candidates.slice(limit))
      if(!accepted.length)fail('No vision model passed. '+[...issues].join(' · '))
    }catch{fail('Verification interrupted. Try again.')}
    finally{check(false);setBusy(false);report('')}
  }
  return <form onSubmit={async event=>{
    event.preventDefault()
    if(!list.length)return scan(false)
    if(!model||!list.includes(model))return
    if(await submit('connect',data)===false){
      setList(old=>old.filter(id=>id!==model));setModel('')
    }
  }}>
    <fieldset disabled={busy}>
      <label>AI provider<select value={vendor} onChange={e=>{reset();date('');reuse(false);changeKey('');choose(e.target.value)}}>
        {Object.entries(models).map(([id,[label]])=><option key={id} value={id}>{label}</option>)}
      </select></label>
      <div key={vendor}>
        {local?<label>Ollama port on 127.0.0.1<input value={port} onChange={e=>{reset();setPort(e.target.value)}} required type="number" min="1" max="65535"/></label>:<>
          <label htmlFor="provider-key">{models[vendor][0]} API key</label>
          <div className="keyRow">
            <input id="provider-key" value={key} readOnly={useSaved} onChange={e=>{reset();changeKey(e.target.value)}} required={!useSaved} type="password" autoComplete="off" placeholder={useSaved?'Saved key on this PC':'Paste your API key'}/>
            <button className="primary" type="button" disabled={!useSaved&&!key.trim()} onClick={()=>scan(false)}>{checking?'Checking…':list.length?'Reverify':'Verify'}</button>
          </div>
          {existing&&<button type="button" onClick={()=>{reset();changeKey('');reuse(!useSaved)}}>{useSaved?'Enter a different key':'Use saved key'}</button>}
          {!useSaved&&<label>Expiry date (optional)<input value={expiry} type="date" onChange={e=>{reset();date(e.target.value)}}/></label>}
        </>}
      </div>
      {list.length?<><div className="verifiedKey" role="status">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12l5 5 9-10"/></svg>
        {local?'Ollama connected':'Key verified'} · {list.length} models
      </div>
      <label>Model<select required value={model} onChange={e=>{fail('');setModel(e.target.value)}}>
        <option value="" disabled>Select a vision model</option>
        {list.map(id=><option key={id} value={id}>{id} · Active</option>)}
      </select></label>
      <p>Only models that passed the image test appear here. {!local&&'API charges may apply.'}</p>
      <button className="primary" disabled={!model}>{busy?'Testing…':'Connect model'}</button></>:<>
      <p>{local?'Test one installed model at a time.':'Verification tests up to five models with a sample image. API charges may apply.'}</p>
      {local&&<button className="primary">{checking?'Checking…':'Find models'}</button>}</>}
      {progress&&<small role="status">{progress}</small>}
      {pending.length>0&&<button type="button" onClick={()=>scan(true)}>Test next {Math.min(local?1:5,pending.length)} · {pending.length} untested</button>}
      {local&&!!catalog.length&&<button type="button" onClick={()=>scan(false)}>Refresh and retest</button>}
    </fieldset>
  </form>
}
export default function Setup(props){
  const [intro,setIntro]=useState(true)
  useEffect(()=>{
    const timer=setTimeout(()=>setIntro(false),4000)
    return ()=>clearTimeout(timer)
  },[])
  return <>
    <Flow {...props}/>
    {intro&&<div className="boot" role="status" aria-label="Starting SunTap">
      <div className="sunAssembly" aria-hidden="true">
        <div className="sunParts">
          {['north','west','spark','east','south','pointerPart'].map(part=>
            <img key={part} className={part} src="./sun.png" alt=""/>)}
        </div>
        <img src="./sun.png" alt=""/>
      </div>
      <div className="sunWord" aria-hidden="true">{[...'SunTap'].map((letter,i)=><span key={i}>{letter}</span>)}</div>
    </div>}
  </>
}
function Flow({Workspace,Orb}){
  const [page,go]=useState('boot'),[info,setInfo]=useState({settings:{}})
  const [busy,setBusy]=useState(false),[error,fail]=useState(''),[warning,warn]=useState('')
  async function act(action,data){
    setBusy(true);fail('')
    try{
      const result=await setup(action,data)
      if(result.error){fail(result.error);if(action==='restore')go('provider');return false}
      setInfo(result)
      if(action==='state'){
        if(!result.email)return go('welcome')
        if(!result.settings.vendor)return go('provider')
        go('checking')
        return await act('restore')
      }
      if(action==='logout'){warn('');return go('welcome')}
      if(action==='login'||action==='edit')return go('provider')
      if(action==='enter')return go('workspace')
      if(result.remaining>3)warn('')
      if(result.complete)return await act('enter',false)
      go('success')
    }catch{fail('Unable to reach SunTap. Restart the app.')}
    finally{setBusy(false)}
  }
  useEffect(()=>{
    const off=listen((name,value)=>{
      if(name==='warning')warn(value)
      if(name==='expired'){setInfo(value);fail('Your key has expired. Connect a new key to continue.');go('provider')}
    })
    const timer=setTimeout(()=>act('state'),3460)
    return ()=>{off();clearTimeout(timer)}
  },[])
  useEffect(()=>{
    if(page!=='success')return
    const timer=setTimeout(()=>go('guide'),2300)
    return ()=>clearTimeout(timer)
  },[page])
  if(page==='workspace')return <Workspace settings={info.settings} warning={warning} edit={()=>act('edit')}/>
  const saved=info.settings.vendor
  return <div className={'setup stage-'+page}>
    <div className="handle"><button aria-label="Close SunTap" onClick={()=>send('quit')}>&times;</button></div>
    {['welcome','login','register','role','hobbies'].includes(page)?
      <Account {...{page,Orb,busy,error}} go={next=>{fail('');go(next)}} finish={data=>act('login',data)}/>:
    <div key={page} className={'sheet '+page}>
      {page==='boot'?null:
       page==='checking'?<><Orb/><h1>Checking your model</h1><div className="loading"/></>:
       page==='provider'?<>
         <div className="account">{info.email}<button disabled={busy} onClick={()=>act('logout')}>Sign out</button></div>
         <h1>Connect your AI</h1>
         <Credentials info={info} submit={act} busy={busy} fail={fail} setBusy={setBusy}/>
       </>:page==='success'?<>
         <svg className="tick" viewBox="0 0 100 100"><circle cx="50" cy="50" r="46"/><path d="M28 51l15 15 30-33"/></svg>
         <h1>You're connected</h1><p>{models[saved][0]} responded successfully.</p>
       </>:<>
         <Orb/><h1>SunTap at your fingertips</h1>
         <p>{info.shortcut?<><kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd><br/>Toggle the top floating bar from any app.</>:'Shortcut unavailable. Select Floating bar in the sidebar.'}</p>
         <p>Click the sun to return. Press <kbd>Enter</kbd> to run live, or <kbd>Esc</kbd> twice to stop.</p>
         <p>Live mode controls your computer without asking. Screenshots go to your selected model.</p>
         <button disabled={busy} className="primary" onClick={()=>act('enter',true)}>Try the floating bar</button>
         <button disabled={busy} onClick={()=>act('enter',false)}>Open workspace</button>
       </>}
      {warning&&<small role="status">{warning}</small>}
      {error&&<small role="alert">{error}</small>}
    </div>}
  </div>
}
