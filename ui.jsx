import React,{useState,useRef,useEffect} from 'react'
import {createRoot} from 'react-dom/client'
import './ui.css'
import {useAudio,SoundPanel} from './audio.jsx'
import './workspace.css'
import Setup from './setup.jsx'
const {send,listen}=window.suntap
const paths={
  mic:'M9 6a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0z M5 11a7 7 0 0 0 14 0 M12 18v4',
  up:'M12 20V4 M5 11l7-7 7 7',stop:'M6 6h12v12H6z',plus:'M12 5v14 M5 12h14',
  sound:'M3 9h4l5-4v14l-5-4H3z M16 8q4 4 0 8 M19 5q7 7 0 14',
  expand:'M4 10V4h6 M14 20h6v-6 M4 4l6 6 M20 20l-6-6',
  float:'M3 6h18v12H3z M8 10h8',close:'M6 6l12 12 M6 18L18 6',min:'M5 12h14',check:'M4 12l5 5L20 6'
}
function Icon({name}){return <svg viewBox="0 0 24 24" width="19" height="19" fill={name==='stop'?'currentColor':'none'} stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round"><path d={paths[name]}/></svg>}
function Orb(){return <img className="planet" src="./sun.png" alt="" draggable={false}/>}
const sections=['General','AI provider','Sound & voice','Microphone']
function suggestions(question,task){
 const [prompt,...options]=question.split('|').map(v=>v.trim())
 let answers=options.filter(v=>v&&v.length<120).slice(0,3)
 if(/password|sign in|login|verification code|otp/i.test(prompt))
   answers=['Wait while I finish in the app','Explain the manual step']
 else if(/visible target|label or location/i.test(prompt))
   answers=[/excel|cells?|sheet/i.test(task)?'Use the Name Box or Ctrl+G to find the requested cell':'Recheck the active window and try a keyboard shortcut','Look for the original label in the toolbar','I’ll select the target myself']
 else if(!answers.length)answers=/folder|where.*save/i.test(prompt)?['Documents','Desktop','Ask me for a folder path']:
   /what do you see/i.test(prompt)?['Recheck the result without repeating the action','Explain what I should look for']:
   ['Check the current window for the answer','Explain my options in simpler words']
 return {prompt,answers}
}
function App({settings,edit,warning}){
 const [history,setHistory]=useState([]),[selected,select]=useState(null)
 const [category,section]=useState(''),[query,search]=useState('')
 const audio=useAudio(),{prefs}=audio

 const [mini,setMini]=useState(false),[busy,setBusy]=useState(false),[text,setText]=useState(''),[mic,setMic]=useState(false)
 const model=settings.model,steps=prefs.steps,tts=prefs.voice
 const [log,setLog]=useState([]),[toast,setToast]=useState(null),[last,setLast]=useState(null),[status,setStatus]=useState('Ready')
 const {prompt,answers}=suggestions(last?.question||'',last?.task||'')
 const input=useRef(),timer=useRef()
 function notify(data){clearTimeout(timer.current);setToast(data);timer.current=setTimeout(()=>setToast(null),6500)}
 useEffect(()=>listen((name,data)=>{
   switch(name){
    case 'compact':setMini(data);break
    case 'history':setHistory(data);break
    case 'inspect':select(data);setToast(null);section('');break
    case 'started':select(null);section('');setBusy(true);setLast(null);setToast(null);setStatus('Starting…');setLog([]);break
    case 'status':setStatus(data);break
    case 'retry':
      clearTimeout(timer.current)
      setToast(data?{retry:true,title:'Reconnecting in '+data.seconds+'s',detail:data.reason+' · Auto-continue '+data.attempt}:null)
      break
    case 'log':setLog(l=>[data,...l].slice(0,80));break
    case 'notice':notify({title:data});break
    case 'listening':setMic(data);break
    case 'dictated':setText(t=>(t+' '+data).trim());input.current?.focus();break
    case 'finished':send('history');setBusy(false);setStatus('Ready');setLast(data);if(data.question){setToast(null);setMini(false);select(null)}else notify(data);setText('');break
   }
 }),[])
 useEffect(()=>{if(!busy&&!mic)input.current?.focus()},[mini,busy,mic])
 useEffect(()=>{send('ready');send('history')},[])
 useEffect(()=>{send('toast',!!toast)},[mini,toast])
 const run=live=>{if(text.trim()&&!busy&&!mic)send('run',{task:text,live,model,steps,tts})}
 function reset(){send('reset');audio.silence();select(null);section('');setText('');setLast(null);setToast(null);setLog([]);requestAnimationFrame(()=>input.current?.focus())}
 const resumeButton=<button className="resume" type="button" onClick={()=>send('resume',{model,steps,tts})}>Continue</button>
 const capturing=audio.mode==='dictate',listening=mic||capturing
 const bar=<form className={'bar '+(busy||listening?'active':'')} onSubmit={e=>{e.preventDefault();run(true)}}>
  {mini&&<button type="button" className="sunButton" title="Open dashboard" onClick={()=>send('size',false)}><Orb/></button>}
  {last?.resumable&&!busy&&!listening&&<div className="choices">{resumeButton}<button type="button" onClick={reset}>New task</button></div>}
  {busy||listening?<div className="progress">{capturing?<canvas className="liveMic" ref={audio.canvas} width="512" height="84"/>:<span className="wave"><i/><i/><i/><i/><i/></span>}{capturing?'Listening…':mic?'Transcribing…':status}</div>:
    <input maxLength="4000" ref={input} value={text} onChange={e=>setText(e.target.value)} placeholder={mini?'Control computer…':'Describe a task on your computer…'}/>}
  {!busy&&<button type="button" className={listening?'record':''} title={capturing?'Finish dictation':mic?'Cancel':'Dictate a task'} onClick={()=>mic?send('mic'):audio.start('dictate')}><Icon name={listening?'stop':'mic'}/></button>}
  {busy?<button key="stop" type="button" className="stop" onClick={()=>send('stop')}><Icon name="stop"/>Stop</button>:
    <button key="send" disabled={listening||!text.trim()} className="send" title="Run live automatically">{!mini&&'Run live'}<Icon name="up"/></button>}
 </form>
 const notification=toast&&<div role="status" className="toast"><b>{toast.ok?'\u2713':'!'}</b><div><strong>{toast.title}</strong><small>{toast.detail}</small></div>
 {toast.resumable&&resumeButton}
 {toast.speech&&<button title="Replay" onClick={()=>send('speak',toast.speech)}><Icon name="sound"/></button>}
 {toast.retry?<button className="stop" onClick={()=>send('stop')}>Cancel</button>:
 <button title="Dismiss" onClick={()=>setToast(null)}><Icon name="close"/></button>}</div>

 if(last?.question)return <div className="setup"><form className="sheet question" onSubmit={e=>{
   e.preventDefault()
   if(text.trim())send('resume',{answer:text,steps,tts})
 }}>
   <h2>Help SunTap continue</h2>
   <p>{prompt}</p>
   <div className="suggestions">{answers.map((a,i)=><button key={i} type="button" aria-pressed={text===a} onClick={()=>setText(a)}>{a}{i===0&&<b>Recommended</b>}</button>)}</div>
   <label htmlFor="customReply">Or type your answer</label>
   <textarea id="customReply" required maxLength={1200} value={text} onChange={e=>setText(e.target.value)}
     aria-label="Reply to SunTap" placeholder="Add details or edit a suggestion…"/>
   <small>Your reply goes to the model. Enter passwords and codes directly in the target app.</small>
   <button className="primary" disabled={!text.trim()}>Reply and continue</button>
   <button type="button" onClick={reset}>Cancel task</button>
 </form></div>
 if(mini){return <section className="mini">{bar}{notification}</section>}
 return <main>
  <aside>
    <header><Orb/>SunTap</header>
    {category?<>
      <button className="tile" onClick={()=>section('')}>← Workspace</button>
      <h4>Settings</h4>
      {sections.map(item=><button className="tile" aria-pressed={category===item} key={item} onClick={()=>section(item)}>{item}</button>)}
    </>:<>
      <button className="tile" disabled={busy||listening} onClick={reset}><Icon name="plus"/>New task</button>
      <button className="tile" onClick={()=>send('size',true)}><Icon name="float"/>Floating bar</button>
      <h4>Task history</h4>
      <input className="searchTasks" placeholder="Search tasks" value={query} onChange={e=>search(e.target.value)}/>
      <div className="recent">{history.filter(r=>r.task.toLowerCase().includes(query.toLowerCase())).map(r=>
        <button className="past" key={r.id} disabled={busy||listening} aria-pressed={r.id===selected?.id} onClick={()=>send('inspect',r.id)}>
          <span>{r.task}</span><small>{r.status} · {r.count} steps · {r.id.slice(6,8)}/{r.id.slice(4,6)}</small>
        </button>)}
        {!history.length&&<small>Completed runs appear here.</small>}
      </div>
      {warning&&<small role="alert">{warning}</small>}
      <button className="tile" disabled={busy||listening} onClick={()=>section('General')}>Settings</button>
    </>}
    <footer>Live actions run automatically. Screenshots go to your model. <strong>Esc twice to stop.</strong></footer>
  </aside>
  <article>
   <nav><span>{busy?'Running':mic?'Listening':'Ready'}</span><button onClick={()=>send('min')}><Icon name="min"/></button><button onClick={()=>send('quit')}><Icon name="close"/></button></nav>
   {category?<section className="preferences" key={category}>
     <h2>{category}</h2>
     {category==='General'?<>
       <label>Maximum steps per task<select value={steps} onChange={e=>audio.change('steps',+e.target.value)}>{[10,20,30,50].map(n=><option key={n}>{n}</option>)}</select></label>
       <p>Ctrl + Shift + Space toggles the floating bar. Press Esc twice to stop a task.</p>
       <p>History is saved on this computer and can include typed text.</p>
     </>:category==='AI provider'?<>
       <p>{settings.vendor} · {model}</p>
       <button className="tile" onClick={edit}>Change model or account</button>
     </>:<SoundPanel audio={audio} category={category}/>}
   </section>:selected?<section className="history thread">
     <h2>Task conversation</h2>
     <div className="bubble mine"><small>You</small>{selected.task}</div>
     <div className="bubble"><small>SunTap · {selected.model}</small>{selected.live?'Live task':'Preview'} · {selected.status}</div>
     {selected.actions.map((a,i)=><div className="bubble" key={i}><small>Step {i+1} · {a.state}</small>{a.command}</div>)}
     <div className="bubble"><small>SunTap</small>{selected.summary||selected.status}</div>
     <div className="choices">
       {selected.live&&!selected.conversation&&selected.status!=='done'&&<button className="resume" onClick={()=>send('restore',{id:selected.id,model,steps,tts})}>Continue live</button>}
       <button onClick={()=>{reset();setText(selected.task)}}>Use as new task</button>
     </div>
     <small>Continue shares recent steps with the provider. Check the target window first.</small>
   </section>:<><div className="hero"><Orb/><h1>What can I do for you?</h1></div>
   {bar}
   <div className="options"><span>Enter to run live</span><button disabled={busy||listening||!text.trim()} onClick={()=>run(false)}>Preview only</button></div>
   {audio.error&&<small role="alert">{audio.error}</small>}<section className="activity"><h3>{last&&!busy?last.title:'Activity'}{last&&!busy&&<button onClick={()=>send('speak',last.speech)}><Icon name="sound"/>Replay</button>}</h3>
    {last&&!busy&&<p>{last.detail}</p>}
    {log.length?log.map((line,i)=><div key={i}>{line}</div>):<p>Your steps and results will appear here.</p>}
   </section></>}
  </article>{notification}

 </main>
}
createRoot(document.getElementById('root')).render(<Setup Workspace={App} Orb={Orb}/>)
