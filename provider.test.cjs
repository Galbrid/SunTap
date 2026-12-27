const {test}=require('node:test')
const assert=require('node:assert/strict')
const {validate,environment,days}=require('./provider.cjs')
test('expiry uses local calendar days across month and year boundaries',()=>{
  const now=new Date(2026,11,29,23,59)
  assert.equal(days('2027-01-01',now),3)
  assert.equal(days('2026-12-29',now),0)
  assert.equal(days('2026-12-28',now),-1)
  assert.equal(days(''),Infinity)
  assert.throws(()=>days('2026-02-30'))
})
test('cloud requests require a key, model and valid expiry',()=>{
  const config={vendor:'gemini',model:'gemini-2.5-flash',key:'test'}
  for(const bad of [{vendor:'fake'},{key:''},{model:'../invalid'},{expiry:'2000-01-01'}]){
    assert.throws(()=>validate({...config,...bad}))
  }
})
test('each provider receives only its own key',()=>{
  for(const vendor of ['gemini','openai','anthropic','openrouter']){
    const env=environment({vendor,key:'example',model:'org/model:tag'})
    assert.equal(env[vendor.toUpperCase()+'_API_KEY'],'example')
    assert.equal(Object.keys(env).filter(k=>k.endsWith('_API_KEY')).length,1)
  }
})
test('Ollama forces loopback and discards cloud secrets',()=>{
  const local={vendor:'ollama',model:'gemma3:4b',port:11434,key:'unused'}
  assert.equal(validate(local).key,'')
  assert.equal(environment(local).FREEFALL_OLLAMA_BASE_URL,'http://127.0.0.1:11434/v1')
  assert.throws(()=>validate({...local,port:65536}))
})

test('desktop gate rejects missing login and failed probes, unlocks after success and locks on logout',async()=>{
  const vm=require('node:vm'),fs=require('node:fs')
  const {EventEmitter}=require('node:events')
  const sender={send(){}}
  let handle,pass=false,stored
  const electron={
    app:{isPackaged:false,getPath:()=>'.',on(){}},
    safeStorage:{isEncryptionAvailable:()=>true,encryptString:value=>value},
    globalShortcut:{register:()=>true},ipcMain:{handle:(_,fn)=>handle=fn},
    screen:{getPrimaryDisplay:()=>({workArea:{x:0,y:0,width:1280,height:800}})}
  }
  const mocks={
    electron,'./login.cjs':async()=>'user@example.org',
    'node:fs':{readFileSync(){throw Error()},writeFileSync(_,value){stored=value},renameSync(){}},
    child_process:{spawn(){
      const p=new EventEmitter()
      p.stdout=new EventEmitter();p.stderr={resume(){}}
      queueMicrotask(()=>{p.stdout.emit('data',pass?'connected':'401');p.emit('close',pass?0:1)})
      return p
    }}
  }
  const context={__dirname,process,require:name=>mocks[name]||require(name),setInterval(){},
    windowStub:{webContents:sender,isDestroyed:()=>false,setBounds(){},setAlwaysOnTop(){}}}
  const code=fs.readFileSync(__dirname+'/main.cjs','utf8').split('if(!smoke&&!app.requestSingleInstanceLock())')[0]
  vm.runInNewContext(code+'\nwin=windowStub;setup();this.opened=()=>unlocked',context)
  const invoke=(action,data)=>handle({sender},action,data)
  const config={vendor:'openai',key:'private-key',model:'vision'}
  assert.match((await invoke('connect',config)).error,/Sign in/)
  assert.ok((await invoke('login',{})).error)
  await invoke('login',{email:'user@example.org',password:'discard-me'})
  assert.equal(stored.includes('discard-me'),false)
  assert.match((await invoke('testModel',config)).error,/401/)
  assert.match((await invoke('connect',config)).error,/401/)
  assert.ok((await invoke('enter')).error)
  assert.equal(context.opened(),false)
  pass=true
  assert.equal((await invoke('testModel',config)).supported,true)
  assert.equal(stored.includes(config.key),false)
  assert.ok((await invoke('enter')).error)
  const result=await invoke('connect',config)
  assert.equal(result.verified,true)
  assert.equal(JSON.stringify(result).includes(config.key),false)
  assert.equal(context.opened(),false)
  await invoke('enter')
  assert.equal(context.opened(),true)
  await invoke('logout')
  assert.equal(context.opened(),false)
  assert.equal(stored,'{}')
})
test('Gemini discovery follows pagination and only lists generation candidates',async()=>{
  const {discover}=require('./provider.cjs')
  const ids=await discover({vendor:'gemini',key:'example'},async(url,options)=>{
    assert.equal(options.headers['x-goog-api-key'],'example')
    const second=url.includes('pageToken=more')
    return {ok:true,json:async()=>({nextPageToken:second?null:'more',models:[
      {name:'models/embedding'},{name:second?'models/gemini-b':'models/gemini-a',supportedGenerationMethods:['generateContent']}
    ]})}
  })
  assert.deepEqual(ids,['gemini-b','gemini-a'])
})
test('Gemini excludes music, inactive models and incompatible modalities before testing',async()=>{
  const {discover}=require('./provider.cjs')
  const rows=[
    {name:'lyria-3-pro-preview'},{name:'gemini-image-preview'},
    {name:'gemini-disabled',state:'inactive'},{name:'gemini-text',inputModalities:['TEXT']},
    {name:'gemini-music',outputModalities:['AUDIO']},{name:'gemini-other',outputModalities:['IMAGE']},
    {name:'gemini-9-flash',inputModalities:['IMAGE','TEXT'],outputModalities:['TEXT']}
  ]
  const ids=await discover({vendor:'gemini',key:'example'},async()=>({ok:true,json:async()=>({
    models:rows.map(row=>({...row,name:'models/'+row.name,supportedGenerationMethods:['generateContent']}))
  })}))
  assert.deepEqual(ids,['gemini-9-flash'])
})
test('key verification rejects forbidden catalogs and never follows redirects',async()=>{
  const {discover}=require('./provider.cjs')
  for(const vendor of ['gemini','openai','anthropic','openrouter']){
    await assert.rejects(discover({vendor,key:'sample'},async(url,options)=>{
      assert.equal(options.redirect,'error')
      return {ok:false,status:403}
    }),/403/)
  }
})
test('local model discovery uses the chosen port without credentials',async()=>{
  const {discover}=require('./provider.cjs')
  assert.deepEqual(await discover({vendor:'ollama',port:11434},async(url,options)=>{
    assert.equal(url,'http://127.0.0.1:11434/api/tags')
    assert.deepEqual(options.headers,{})
    return {ok:true,json:async()=>({models:[{name:'gemma3:4b'}]})}
  }),['gemma3:4b'])
})
test('Gemini prioritizes higher allowance Flash Lite candidates without inventing model IDs',async()=>{
  const {discover}=require('./provider.cjs')
  const names=['gemini-4-neon','gemini-3.1-flash-lite','gemini-3.8-flash','gemini-3.5-flash-lite']
  const ids=await discover({vendor:'gemini',key:'example'},async()=>({ok:true,json:async()=>({
    models:names.map(name=>({name:'models/'+name,supportedGenerationMethods:['generateContent']}))
  })}))
  assert.deepEqual(ids,[names[3],names[1],names[2],names[0]])
})
test('a task question carries the original request, plan and reply to the resumed worker',async()=>{
  const {EventEmitter}=require('node:events')
  const {PassThrough}=require('node:stream')
  const vm=require('node:vm'),fs=require('node:fs')
  const calls=[]
  let finished
  const win={show(){},focus(){},isDestroyed:()=>false,setBounds(){},setAlwaysOnTop(){},
    webContents:{send(_,name,data){if(name==='finished')finished=data}}}
  const mocks={
    electron:{app:{isPackaged:false},screen:{getPrimaryDisplay:()=>({workArea:{x:0,y:0,width:1200,height:800}})}},
    child_process:{spawn(_,args,opts){
      const child=Object.assign(new EventEmitter(),{stdin:new PassThrough(),stdout:new PassThrough(),stderr:new PassThrough()})
      calls.push({child,args,env:opts.env})
      return child
    }}
  }
  const code=fs.readFileSync(__dirname+'/main.cjs','utf8')
  const ctx={__dirname,process,Buffer,clearInterval,winStub:win,require:name=>mocks[name]||require(name)}
  vm.runInNewContext(code.split('if(!smoke&&!app.requestSingleInstanceLock())')[0]+
    "\nwin=winStub;unlocked=true;profile={config:{vendor:'openai',model:'vision',key:'example'}};run({task:'Open the editor',steps:20,live:false});"+
    "this.reply=data=>{switch('resume'){"+code.slice(code.indexOf("case 'resume':"),code.indexOf("case 'reset':"))+"}}",ctx)
  calls[0].child.stdout.write('Stage: Plan: choose editor > open\nSUNTAP_RESULT {"status":"asked","summary":"Which editor?"}\n')
  calls[0].child.emit('close',0)
  assert.equal(finished.question,'Which editor?')
  ctx.reply({steps:20,answer:' '})
  assert.equal(calls.length,1)
  ctx.reply({steps:20,answer:'Notepad'})
  assert.equal(calls[1].args.at(-1),calls[0].args.at(-1))
  assert.equal(calls[1].env.SUNTAP_PLAN,'Plan: choose editor > open')
  assert.deepEqual(JSON.parse(calls[1].env.SUNTAP_ANSWERS),[{question:'Which editor?',answer:'Notepad'}])
})
