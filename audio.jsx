import React,{useEffect,useRef,useState} from 'react'
const {send,listen}=window.suntap
const defaults={input:'',output:'',volume:75,effects:35,gain:100,voice:true,updates:true,noise:true,echo:true,steps:20}
const cues={started:[392,523],finished:[523,659,784],question:[659,494,659],retry:[440,392],failed:[330,247],listen:[740,988]}
export function useAudio(){
 const [prefs,set]=useState(()=>({...defaults,...JSON.parse(localStorage.getItem('sound')||'{}')}))
 const [devices,list]=useState([]),[error,fail]=useState(''),[mode,record]=useState('')
 const current=useRef(prefs),context=useRef(),playing=useRef(),capture=useRef(),canvas=useRef()
 const sayTime=useRef(0),task=useRef(''),active=useRef(false)
 function change(k,v){
   const p=current.current={...current.current,[k]:v}
   set(p);localStorage.setItem('sound',JSON.stringify(p));fail('')
   if(k==='volume'&&playing.current)playing.current.level.gain.value=v/100
   if(k==='voice'&&!v||k==='output')silence()
   if(k==='output')output().catch(handle)
 }
 function handle(e){fail(e.message);send('quiet')}
 async function output(){
   const ctx=context.current??=new AudioContext()
   const id=current.current.output
   if(id!==(ctx.sinkId||'')){
     if(!ctx.setSinkId)throw Error('Device switching unavailable on this computer.')
     await ctx.setSinkId(id)
   }
   await ctx.resume()
   return ctx
 }
 function silence(){send('quiet');playing.current?.node.stop();playing.current=null}
 async function cue(name){
   if(!current.current.effects)return
   try{
     const ctx=await output()
     cues[name].forEach((hz,i)=>{
       const o=ctx.createOscillator(),g=ctx.createGain(),t=ctx.currentTime+i*.095
       o.frequency.value=hz;o.connect(g).connect(ctx.destination)
       g.gain.setValueAtTime(.0001,t);g.gain.linearRampToValueAtTime(current.current.effects*.0014,t+.018)
       g.gain.exponentialRampToValueAtTime(.0001,t+.34);o.start(t);o.stop(t+.35)
     })
   }catch(e){handle(e)}
 }
 async function play(bytes){
   try{
     const ctx=await output(),buffer=await ctx.decodeAudioData(new Uint8Array(bytes).buffer)
     playing.current?.node.stop()
     const node=ctx.createBufferSource(),level=ctx.createGain()
     node.buffer=buffer;level.gain.value=current.current.volume/100
     node.connect(level).connect(ctx.destination);playing.current={node,level};node.start()
   }catch(e){handle(e)}
 }
 function speak(line){silence();send('narrate',line)}
 function refresh(){navigator.mediaDevices.enumerateDevices().then(list).catch(handle)}
 function stop(submit=false){
   const c=capture.current
   if(!c)return
   capture.current=null;clearTimeout(c.timer);cancelAnimationFrame(c.frame)
   c.stream?.getTracks().forEach(t=>t.stop());c.ctx?.close();record('')
   if(submit&&c.samples.length){
     const data=Int16Array.from(c.samples)
     send('mic',new Uint8Array(data.buffer))
   }
 }
 async function start(kind){
   if(capture.current){stop(kind==='dictate');return}
   silence();fail('')
   const c=capture.current={samples:[]};record(kind)
   const p=current.current
   try{
     const stream=await navigator.mediaDevices.getUserMedia({audio:{
       deviceId:p.input?{exact:p.input}:undefined,echoCancellation:p.echo,noiseSuppression:p.noise,autoGainControl:false}})
     if(capture.current!==c){stream.getTracks().forEach(t=>t.stop());return}
     c.stream=stream;refresh()
     const ctx=c.ctx=new AudioContext({sampleRate:16000})
     const amp=ctx.createGain(),meter=ctx.createAnalyser()
     meter.fftSize=512
     ctx.createMediaStreamSource(stream).connect(amp).connect(meter)
     const buf=new Uint8Array(512)
     function draw(){
       amp.gain.value=current.current.gain/100
       const el=canvas.current
       if(el){
         const g=el.getContext('2d')
         meter.getByteTimeDomainData(buf);g.clearRect(0,0,512,84)
         g.strokeStyle='#db781b';g.lineWidth=2;g.beginPath()
         buf.forEach((v,x)=>g.lineTo(x,42+(v-128)*.9));g.stroke()
       }
       c.frame=requestAnimationFrame(draw)
     }
     draw()
     if(kind==='dictate'){
       const proc=ctx.createScriptProcessor(2048,1,1)
       proc.onaudioprocess=e=>{
         if(capture.current!==c)return
         for(const x of e.inputBuffer.getChannelData(0))c.samples.push(Math.round(Math.max(-1,Math.min(1,x))*32767))
       }
       amp.connect(proc);proc.connect(ctx.destination)
       c.timer=setTimeout(()=>stop(true),8000)
     }else c.timer=setTimeout(()=>stop(),20000)
     await ctx.resume()
   }catch(e){if(capture.current===c){stop();handle(e)}}
 }
 useEffect(()=>{
   refresh();navigator.mediaDevices.addEventListener('devicechange',refresh)
   const off=listen((event,d)=>{
     const p=current.current
     if(event==='audio')play(d)
     if(event==='compact'&&d&&capture.current?.stream&&canvas.current)stop()
     if(event==='started'){active.current=true;silence();cue('started');sayTime.current=0}
     if(event==='taskName')task.current=d
     if(event==='retry'&&d?.seconds===5)cue('retry')
     if(event==='log'&&active.current&&p.voice&&p.updates&&Date.now()-sayTime.current>10000){
       const typing=/^cmd [\d.]+\s+type /.test(d)
       const cells=/excel|sheet|cells?|spreadsheet/i.test(task.current)
       const line=typing&&cells?'Okay... I’m filling in the cells now.':
         cells&&/^Stage:.*(edit|fill|enter|write|cell)/i.test(d)?'Hmm... I’m working on the spreadsheet now.':
         typing?'Hmm... I’m entering the text now.':
         /^Plan:/.test(d)?'Okay... I’ve got a plan. Let’s start.':
         /^Stage:/.test(d)?'Hmm... on to the next step.':
         /^checking result/.test(d)?'Let me check how that turned out.':''
       if(line){sayTime.current=Date.now();speak(line)}
     }
     if(event==='finished'){
       active.current=false;silence();cue(d.question?'question':d.ok?'finished':'failed')
       if(p.voice&&d.question)speak('Hmm... I could use your help with one detail.')
       else if(p.voice&&d.ok)send('speak',d.speech)
     }
   })
   return ()=>{off();navigator.mediaDevices.removeEventListener('devicechange',refresh);stop();silence();context.current?.close()}
 },[])
 return {prefs,change,devices,mode,canvas,start,stop,speak,cue,error,silence}
}

export function SoundPanel({audio:a,category}){
 const p=a.prefs
 useEffect(()=>()=>{a.stop();a.silence()},[category])
 function toggle(key,label){return <label className="switch">{label}<input type="checkbox" checked={p[key]} onChange={e=>a.change(key,e.target.checked)}/></label>}
 function slider(key,label,max=100){return <label>{label} · {p[key]}%<input type="range" min="0" max={max} value={p[key]} onChange={e=>a.change(key,+e.target.value)}/></label>}
 function device(key,label){
   const choices=a.devices.filter(d=>d.kind==='audio'+key&&d.deviceId&&d.deviceId!=='default')
   return <label>{label}<select disabled={!!a.mode} value={p[key]} onChange={e=>a.change(key,e.target.value)}>
     <option value="">Windows default</option>
     {choices.map((d,i)=><option key={d.deviceId} value={d.deviceId}>{d.label||label+' '+(i+1)}</option>)}
   </select></label>
 }
 return <>{category==='Microphone'?<>
   {device('input','Input device')}{slider('gain','Input gain',200)}
   <fieldset disabled={!!a.mode}>{toggle('noise','Noise suppression')}{toggle('echo','Echo cancellation')}</fieldset>
   <canvas width="512" height="84" ref={a.canvas}/>
   <button className="tile" onClick={()=>a.start('test')}>{a.mode?'Stop test':'Test microphone'}</button>
   <p>Speak to see your waveform. Testing stops after 20 seconds. Allow microphone access to list available devices.</p>
 </>:<>
   {device('output','Speaker')}{slider('volume','Voice volume')}
   {toggle('voice','Spoken replies')}{toggle('updates','Narrate task progress')}
   <button className="tile" onClick={()=>a.speak('Testing, one, two... Is this thing on? Oh good. My singing career starts tomorrow.')}>Test speaker</button>
   {slider('effects','Sound effects')}
   <button className="tile" onClick={()=>a.cue('finished')}>Preview completion sound</button>
   <p>Progress uses the Windows voice. Gemini replies can use Google speech. If a device is missing, run the microphone test to allow device discovery.</p>
 </>}
 {a.error&&<p role="alert">{a.error}</p>}</>
}
