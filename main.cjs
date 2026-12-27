const {app,BrowserWindow,ipcMain,screen}=require('electron')
const path=require('path'), {spawn}=require('child_process'), readline=require('readline')
const root=app.isPackaged?path.resolve(__dirname,'../../..'):__dirname, src=root
const python=path.join(root,'.venv/Scripts/python.exe')
const records=require('./history.cjs'),runs=path.join(root,'runs')
const smoke=process.argv.includes('--smoke')
let win,job,mic,voice,compact=false,tracking,resume
const fs=require('node:fs')
const {safeStorage,shell,globalShortcut,Notification}=require('electron')
const {days,validate,environment,discover}=require('./provider.cjs')
let profile={},unlocked=false,checking=false,shortcut=false,alerted='',verified=false
const file=()=>path.join(app.getPath('userData'),'suntap-profile.bin')
function save(next){
  if(!safeStorage.isEncryptionAvailable())throw Error('Windows credential encryption unavailable.')
  fs.writeFileSync(file()+'.tmp',safeStorage.encryptString(JSON.stringify(next)))
  fs.renameSync(file()+'.tmp',file())
  profile=next
}
function state(){
  const {key,...settings}=profile.config||{}
  return {email:profile.email,settings,shortcut,remaining:days(settings.expiry)}
}
function probe(config){
  return new Promise((resolve,reject)=>{
    const child=spawn(python,['-X','utf8','connection.py',config.model],{
      cwd:root,windowsHide:true,timeout:90000,env:{...environment(config),SUNTAP_VENDOR:config.vendor}})
    let output=''
    child.stdout.on('data',chunk=>output+=chunk)
    child.stderr.resume()
    child.on('error',()=>reject(Error('Python is unavailable. Run install.ps1 first.')))
    child.on('close',(code,signal)=>{
      if(code===0&&output.trim()==='connected')return resolve()
      const status=output.trim()
      if(config.vendor==='gemini'&&/^HTTP \d{3} from /.test(status))
        return reject(Error(status.replaceAll(config.key,'[removed]').slice(0,280)))
      if(status==='403')return reject(Error('HTTP 403 · Access denied for '+config.model+'. Try another model or check your key’s generation permissions.'))
      reject(Error(signal?'Connection timed out.':!status?'Check the Python installation with install.ps1.':
        'Connection failed'+(/^\d{3}$/.test(status)?' (HTTP '+status+')':'')+'. Check your '+(config.vendor==='ollama'?'Ollama server, port':'key, quota')+' and vision model.'))
    })
  })
}
function monitor(){
  const left=days(profile.config?.expiry)
  if(left>3)return
  const message=left<=0?'API key expired. Replace it to continue.':'API key expires in '+left+' day'+(left===1?'':'s')+'. Update it in Preferences.'
  if(left<=0&&(verified||unlocked)){
    stop();quiet();verified=unlocked=false;size(false);send('expired',state())
  }
  if(alerted!==message){
    alerted=message
    send('warning',message)
    if(Notification.isSupported())new Notification({title:'SunTap',body:message}).show()
  }
}
function setup(){
  try{profile=JSON.parse(safeStorage.decryptString(fs.readFileSync(file())))}catch{profile={}}
  shortcut=globalShortcut.register('CommandOrControl+Shift+Space',()=>{
    if(unlocked){size(!compact);win.show();win.focus()}
  })
  app.on('will-quit',()=>globalShortcut.unregisterAll())
  setInterval(monitor,30000)
  ipcMain.handle('setup',async(e,action,data)=>{
    if(e.sender!==win.webContents||checking||job||mic)return {error:'Finish the current action first.'}
    checking=true
    try{
      if(action==='state')monitor()
      else if(action==='login'){
        if(typeof data?.email!=='string'||!/^\S+@\S+\.\S+$/.test(data.email)||data.email.length>254)throw Error('Enter a valid demo email.')
        save({email:data.email,demo:true})
        verified=unlocked=false
      }
      else if(action==='logout'){save({});verified=unlocked=false;alerted='';resume=null;quiet();size(false)}
      else if(action==='edit'){verified=unlocked=false;quiet();size(false)}
      else if(['discover','testModel','connect','restore'].includes(action)){
        if(!profile.email)throw Error('Sign in to the demo first.')
        if(data?.useSaved){
          if(!profile.config||profile.config.vendor!==data.vendor)throw Error('No saved key for this provider.')
          data={...data,key:profile.config.key,expiry:profile.config.expiry}
        }
        if(action==='discover')return {models:await discover(data)}
        const config=validate(action==='restore'?profile.config:data)
        await probe(config)
        validate(config)
        if(action==='testModel')return {supported:true}
        save({...profile,config,complete:action==='restore'&&profile.complete})
        verified=true
        alerted=''
        monitor()
      }else if(action==='enter'){
        if(!verified||!profile.email)throw Error('Connect a model first.')
        validate(profile.config)
        save({...profile,complete:true})
        unlocked=true
        size(!!data)
      }
      return {...state(),complete:profile.complete,verified}
    }catch(err){return {error:err.message}}
    finally{checking=false}
  })
}

const lights=[]
const cursorSize=96
const send=(name,value)=>{if(win&&!win.isDestroyed()) win.webContents.send('event',name,value)}
function size(small){
  if(small&&resume?.question)return
  compact=small
  const {x,y,width,height}=screen.getPrimaryDisplay().workArea
  const w=Math.min(width,small?488:1040),h=Math.min(height,small?76:710)
  win.setBounds({x:x+Math.round((width-w)/2),y:y+(small?0:Math.round((height-h)/2)),width:w,height:h})
  win.setAlwaysOnTop(small,'floating')
  send('compact',small)
}
async function createLights(){
  const {x,y,width:w,height:h}=screen.getPrimaryDisplay().bounds
  const shapes=[[x,y,w,16,'bottom'],[x,y+h-16,w,16,'top'],[x,y+16,16,h-32,'right'],[x+w-16,y+16,16,h-32,'left'],[x,y,cursorSize,cursorSize,'cursor']]
  await Promise.all(shapes.map(async ([x,y,width,height,side],i)=>{
    const layer=new BrowserWindow({x,y,width,height,frame:false,transparent:true,backgroundColor:'#00000000',
      show:false,hasShadow:false,skipTaskbar:true,focusable:false,resizable:false,webPreferences:{backgroundThrottling:false}})
    lights[i]=layer
    layer.setIgnoreMouseEvents(true)
    layer.setAlwaysOnTop(true,'floating')
    const horizontal=width>height
    const length=horizontal?width:height
    const count=Math.ceil(length/56)
    const stars=Array.from({length:count},(_,j)=>{
      const size=[7,10,5,8,6][j%5]
      const offset=(j+.5)*length/count
      const lane=6+(j*7)%5
      return `<i style="left:${horizontal?offset:lane}px;top:${horizontal?lane:offset}px;width:${size}px;height:${size}px;animation-delay:-${j%9*.61}s"><b style="animation-delay:-${j%13*.29}s"></b></i>`
    }).join('')
    const html=side==='cursor'?'<div></div>':stars
    await layer.loadURL('data:text/html;charset=utf-8,'+encodeURIComponent(`<!doctype html><meta charset="utf-8"><style>
      html,body{width:100%;height:100%;margin:0;overflow:hidden}
      body{background:${side==='cursor'?'transparent':'linear-gradient(to '+side+',#fffad5 0px,#ffc647 2px,#ffb727c9 3px,#ffcd586b 7px,transparent 16px)'}}
      i{position:absolute;translate:-50% -50%;filter:drop-shadow(0 0 2px #db9100);animation:drift 3.8s ease-in-out infinite alternate}
      b{display:block;width:100%;height:100%;background:radial-gradient(#fff,#fff5bf 45%,#ffbb38);
        clip-path:polygon(50% 0,62% 37%,100% 50%,62% 63%,50% 100%,38% 63%,0 50%,38% 37%);
        animation:shine 1.7s ease-in-out infinite alternate}
      @keyframes drift{from{transform:translate${horizontal?'X':'Y'}(-18px)}to{transform:translate${horizontal?'X':'Y'}(18px)}}
      div{position:fixed;inset:0;background:radial-gradient(circle,transparent 8px,#ffdb5580 17px,#ff9f24a6 21px,#ffb93248 30px,transparent 46px)}
      div:before,div:after{content:"";position:absolute;inset:28px;border-radius:50%}
      div:before{border:2px solid #fffbd8;box-shadow:0 0 0 2px #ea7900,0 0 12px 4px #ffc52d,inset 0 0 8px #ffab25}
      div:after{border:2px solid #ff9c12;animation:ripple 1.45s ease-out infinite}
      @keyframes ripple{from{transform:scale(1.1);opacity:.95}to{transform:scale(2);opacity:0}}
      @media(prefers-reduced-motion:reduce){div:after{animation:none}}
      @keyframes shine{from{opacity:.4;transform:scale(.65) rotate(-20deg)}to{opacity:1;transform:scale(1) rotate(28deg)}}
    </style>${html}`))
  }))
}
function glow(on){
  clearInterval(tracking)
  if(!on){lights.forEach(l=>l.hide());return}
  let last,visible=false
  const halo=lights[4]
  const move=()=>{
    const {x,y}=screen.getCursorScreenPoint()
    const b=win.getBounds()
    if(win.isVisible()&&x>=b.x&&x<b.x+b.width&&y>=b.y&&y<b.y+b.height){
      if(visible)halo.hide()
      visible=false
      last=null
      return
    }
    if(last?.x===x&&last.y===y)return
    last={x,y}
    lights[4].setBounds({x:x-cursorSize/2,y:y-cursorSize/2,width:cursorSize,height:cursorSize},false)
    if(!visible){halo.showInactive();visible=true}
  }
  lights.slice(0,4).forEach(l=>l.showInactive())
  move();tracking=setInterval(move,16)
}
function quiet(){if(voice)voice.kill();voice=null}
function speak(text,local=false){
  quiet()
  if(!unlocked||typeof text!=='string'||!text||(job&&!local)||mic)return
  local=local||profile.config.vendor!=='gemini'
  const child=voice=local?
    spawn('powershell.exe',['-NoProfile','-NonInteractive','-ExecutionPolicy','RemoteSigned','-File',path.join(src,'narrate.ps1')],{windowsHide:true}):
    spawn(python,['-X','utf8',path.join(src,'voice.py')],{windowsHide:true,env:environment(profile.config)})
  const audio=[]
  child.stdout.on('data',chunk=>audio.push(chunk))
  child.stdin.on('error',()=>{})
  child.stdin.end(local?Buffer.from(text.slice(0,400)).toString('base64')+'\n':text.slice(0,400))
  child.on('error',()=>send('notice','Speech service unavailable'))
  child.on('close',code=>{if(voice===child){
    voice=null
    if(code&&!local)speak(text,true)
    else if(code)send('notice','Voice playback unavailable')
    else send('audio',Buffer.concat(audio))
  }})
}
function dictate(samples){
  if(job)return
  quiet()
  if(mic){mic.kill();return}
  if(!(samples instanceof Uint8Array)||!samples.length||samples.length>400000)return
  mic=spawn('powershell.exe',['-NoProfile','-NonInteractive','-ExecutionPolicy','RemoteSigned','-File',path.join(src,'mic.ps1')],{windowsHide:true})
  mic.stdin.on('error',()=>{})
  mic.stdin.end(Buffer.from(samples))
  let text=''
  send('listening',true)
  mic.stdout.setEncoding('utf8').on('data',chunk=>text+=chunk)
  mic.on('error',()=>send('notice','Speech recognition unavailable'))
  mic.on('close',code=>{mic=null;send('listening',false);if(text.trim())send('dictated',text.trim());else send('notice',code===3?'Install a Windows speech recognition language to use dictation.':code?'Check Windows speech and microphone settings':'No speech detected')})
}
function stop(){if(job){glow(false);job.stdin.write('stop\n');send('status','Stopping…')}}
function run({task,model,steps,live,tts,blockedClick,project,answers=[],plan=''},prior){
  monitor()
  if(!unlocked)return
  model=profile.config.model
  if(job||mic||typeof task!=='string'||!task.trim()||task.length>4000||![10,20,30,50].includes(steps))return
  quiet()
  if(live){
    win.blur();size(true)
    win.showInactive();glow(true)
  }
  resume=null
  const request=task
  const history=prior?[...prior]:[]
  send('started',live)
  send('taskName',task)
  if(plan)send('log',plan)
  const env={...environment(profile.config),SUNTAP_VENDOR:profile.config.vendor,SUNTAP_DESKTOP:'1',SUNTAP_PROJECT_WINDOW:JSON.stringify(project||null),
    SUNTAP_ANSWERS:JSON.stringify(answers),SUNTAP_PLAN:plan,SUNTAP_BLOCKED_CLICK:blockedClick||'',SUNTAP_RESUME_NOTES:prior?.length?'Check the current screen first. Do not repeat completed actions. '+JSON.stringify(prior):''}
  const p=job=spawn(python,['-X','utf8','-u','suntap_worker.py','--suntap-desktop',live?'live':'preview',model,String(steps),Buffer.from(request).toString('base64')],{cwd:root,windowsHide:true,env})
  let result,problem='',timer,paused=false
  function progress(label,timed=false){
    clearInterval(timer)
    const since=Date.now()
    send('status',label)
    if(timed)timer=setInterval(()=>send('status',label+' · '+Math.floor((Date.now()-since)/1000)+'s'),1000)
  }
  p.stdin.on('error',()=>{})
  p.on('error',err=>problem=err.message)
  p.stderr.on('data',data=>{problem=data.toString().trim().split('\n').pop()})
  readline.createInterface({input:p.stdout}).on('line',line=>{
    const message=line.replace(/^\[\s*[\d.]+\]\s*/,'')
    if(message.startsWith('Design: '))progress(message.slice(8),true)
    if(message.startsWith('Stage: ')){
      const stage=message.slice(7)
      if(stage.startsWith('Plan:'))plan=stage.slice(0,200)
      progress(stage);send('log',stage)
    }
    const retry=message.match(/^SunTap retry (\d+) (\d+) (.+)$/)
    if(retry){
      progress('Reconnecting in '+retry[1]+'s')
      send('retry',{seconds:+retry[1],attempt:+retry[2],reason:retry[3]})
      if(+retry[1]===5)send('log',retry[3]+' · recovery attempt '+retry[2])
    }
    if(message==='SunTap retry end'){send('retry',null);progress('Checking current screen…')}
    if(/^(turn \d+: frame #|checking result: frame #)/.test(message)){
      if(!paused)progress(message.startsWith('checking')?'Verifying result':'Waiting for Model · '+message.split(':')[0],true)
      paused=false
    }
    if(message.startsWith('interrupted:')){paused=false;progress('Mouse or keyboard detected. Resuming after 1.5s idle.')}
    if(message.startsWith('Recovery:')){progress('Checking focus · trying another action');send('log',message)}
    if(message.startsWith('Resume:')){progress(message.slice(8));send('log',message)}
    if(message.startsWith('model call failed'))progress(message.includes('503')?'Model busy · retrying once':'Connection interrupted · retrying once')
    if(/^cmd \d+\.\d+/.test(message))progress(message.replace(/^cmd [\d.]+\s*/,'').slice(0,80))
    if(message.startsWith('Memory:')){progress('Checking text field…');send('log',message)}
    if(message.startsWith('WhatsApp:')){progress(message);send('log',message)}
    if(/^Skipped protected action/.test(message)){problem=message;stop()}
    if(/^(cmd |turn |checking |interrupted:|model call failed|provider error|result:|Skipped |  why:)/.test(message))send('log',message)
    if(message.startsWith('provider error'))problem=message
    if(line.startsWith('SUNTAP_RESULT '))result=JSON.parse(line.slice(13))
  })
  p.on('close',async code=>{
    if(result?.local)await records.recordLocal(runs,task,live,result).catch(()=>send('notice','Could not save local task history'))
    const saved=result?.log?await records.readRun(runs,result.log):null
    if(saved)history.push(...saved.notes.filter(note=>!/^\w+: (say|note|task)\b/.test(note)))
    clearInterval(timer);job=null;glow(false)
    const ok=code===0&&result?.status==='done'
    const title=ok?(live?'Task complete':'Preview complete'):({asked:'Input needed',stopped:'Stopped',stuck:'Paused · repeated step',unverified:'Check the result'}[result?.status]||'Task incomplete')
    const failed=result?.status==='error'?result.error||problem:result?'':problem
    const blocked=result?.status==='stuck'?result.error?.match(/\bclick \d+ \d+(?: left)?\b/)?.[0]:null
    const detail=blocked?'The same click made no progress. Continue will try another action.':
      /HTTP 503/.test(failed)?'Model is busy. Switch models in Preferences and press Continue.':
      /time.?out|timed out/i.test(failed)?'Model timed out. Check the connection or change models and continue.':
      result?.error||result?.summary||problem||'Review the activity log.'
    const speech=title+'. '+detail
    const question=result?.status==='asked'?result.summary||'Which detail should I use to continue?':
      result?.status==='stuck'?'Which visible target should I use instead? Describe its label or location.':
      result?.status==='unverified'?'What do you see in the target window? Tell me what still needs to change.':''
    if(question||(!ok&&live&&!result?.conversation))resume={task,model,steps,live,tts,blockedClick:blocked,history:history.slice(-9),project:saved?.project||project,answers,question,plan}
    if(question||result?.local){size(false);win.show();win.focus()}
    send('finished',{title,detail,ok,speech,resumable:!!resume,question,task})

  })
}
if(!smoke&&!app.requestSingleInstanceLock())app.quit()
else app.whenReady().then(async()=>{
  const storage=path.join(app.getPath('appData'),smoke?'SunTapSmoke':'SunTapDesktop')
  fs.mkdirSync(storage,{recursive:true})
  app.setName('SunTap')
  app.setAppUserModelId('SunTap.Desktop')
  const legacy=path.join(app.getPath('appData'),'OrbitDesktop','orbit-profile.bin')
  const current=path.join(storage,'suntap-profile.bin')
  if(!smoke&&!fs.existsSync(current)&&fs.existsSync(legacy)){
    try{fs.copyFileSync(legacy,current,fs.constants.COPYFILE_EXCL)}catch{}
  }
  app.setPath('userData',storage)
  const base={frame:false,transparent:true,resizable:false,show:false,hasShadow:false,icon:path.join(__dirname,'sun.png')}
  win=new BrowserWindow({...base,webPreferences:{preload:path.join(__dirname,'preload.cjs'),contextIsolation:true,sandbox:true,nodeIntegration:false}})
  await createLights()
  win.webContents.setWindowOpenHandler(()=>({action:'deny'}))
  win.webContents.on('will-navigate',e=>e.preventDefault())
  win.on('close',e=>{if(job){e.preventDefault();stop()}})
  win.on('minimize',()=>setImmediate(()=>{if(unlocked&&!win.isDestroyed()){win.restore();size(true);win.showInactive()}}))
  win.on('closed',()=>{quiet();mic?.kill();clearInterval(tracking);lights.forEach(l=>l.destroy());app.quit()})
  app.on('second-instance',()=>{win.show();win.focus()})
  ipcMain.on('action',(e,name,data)=>{
    if(e.sender!==win.webContents||(!unlocked&&name!=='quit'))return
    switch(name){
      case 'ready':send('compact',compact);break
      case 'history':records.recent(runs).then(items=>send('history',items));break
      case 'inspect':records.readRun(runs,data).then(item=>{if(item)send('inspect',item)});break
      case 'restore':records.readRun(runs,data.id).then(item=>{
        if(item?.live&&item.status!=='done'&&!job)run({task:item.task,live:true,model:data.model,steps:data.steps,tts:data.tts,blockedClick:item.blockedClick,project:item.project},item.notes)
      });break
      case 'size':size(!!data);break
      case 'toast':if(compact)win.setSize(Math.min(488,screen.getPrimaryDisplay().workArea.width),data?160:76);break
      case 'run':run(data);break
      case 'resume':if(resume){
        const answer=typeof data.answer==='string'?data.answer.trim().slice(0,1200):''
        if(resume.question&&!answer)break
        const answers=answer?[...resume.answers,{question:resume.question.slice(0,500),answer}].slice(-5):resume.answers
        run({...resume,answers,steps:data.steps,tts:data.tts},resume.history)
      }break
      case 'reset':resume=null;quiet();break
      case 'stop':stop();break
      case 'mic':dictate(data);break
      case 'narrate':speak(data,true);break
      case 'quiet':quiet();break
      case 'speak':speak(data);break
      case 'min':size(true);break
      case 'quit':win.close();break
    }
  })
  setup()
  size(false)
  await win.loadFile(path.join(__dirname,'index.html'))
  if(!smoke)win.show()
  else setTimeout(async()=>{
    for(const layer of lights.slice(0,4)){
      const valid=await layer.webContents.executeJavaScript(`(()=>{
        const star=document.querySelector('i'),spark=star?.firstElementChild
        return document.body.textContent.trim()==='' && !!spark &&
          getComputedStyle(spark).clipPath.startsWith('polygon') &&
          getComputedStyle(star).animationName==='drift' && getComputedStyle(spark).animationName==='shine'
      })()`)
      if(!valid)return app.exit(3)
    }
    if(!await lights[4].webContents.executeJavaScript(`(()=>{
      const ring=document.querySelector('div')
      return !ring.querySelector('img')&&getComputedStyle(ring).backgroundImage.includes('radial-gradient')
    })()`))return app.exit(4)
    let checkNumber=10
    const check=async query=>{
      checkNumber++
      await new Promise(resolve=>setTimeout(resolve,350))
      if(!await win.webContents.executeJavaScript(query))app.exit(checkNumber)
    }
    await check("!!document.querySelector('.boot') && !document.querySelector('.mini')")
    app.exit(0)
  },1900)
})
