const keys={gemini:'GEMINI_API_KEY',openai:'OPENAI_API_KEY',anthropic:'ANTHROPIC_API_KEY',openrouter:'OPENROUTER_API_KEY',ollama:'OLLAMA_API_KEY'}
function days(date,now=new Date()){
  if(!date)return Infinity
  const midnight=Date.UTC(now.getFullYear(),now.getMonth(),now.getDate())
  const end=Date.parse(date+'T00:00:00Z')
  if(!Number.isFinite(end)||new Date(end).toISOString().slice(0,10)!==date)throw Error('Invalid expiry date.')
  return (end-midnight)/86400000
}
function validate({vendor,model,key,expiry,port}){
  if(!Object.hasOwn(keys,vendor)||typeof model!=='string'||!/^[a-zA-Z0-9][\w.:/-]{0,149}$/.test(model)||model.includes('..'))throw Error('Check the model ID.')
  if(vendor==='ollama'){
    if(!Number.isInteger(port)||port<1||port>65535)throw Error('Enter a valid local port.')
    return {vendor,model,port,key:'',expiry:''}
  }
  if(typeof key!=='string'||!/^\S{1,4096}$/.test(key))throw Error('Enter your API key.')
  if(days(expiry)<=0)throw Error('This key has expired. Enter a new key.')
  return {vendor,model,key,expiry}
}
function environment(config){
  const {vendor,key,port}=validate(config)
  const env={...process.env}
  for(const name of Object.keys(env)){
    if(/^FREEFALL_|_API_KEY$|^GOOGLE_CLIENT_SECRET$/i.test(name))delete env[name]
  }
  if(vendor==='ollama')env.FREEFALL_OLLAMA_BASE_URL='http://127.0.0.1:'+port+'/v1'
  else env[keys[vendor]]=key
  return env
}
async function discover(input,request=fetch){
  const {vendor,key,port}=validate({...input,model:'catalog'})
  const urls={
    gemini:'https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000',
    openai:'https://api.openai.com/v1/models',
    anthropic:'https://api.anthropic.com/v1/models?limit=100',
    openrouter:'https://openrouter.ai/api/v1/models/user',
    ollama:'http://127.0.0.1:'+port+'/api/tags'
  }
  const headers=vendor==='gemini'?{'x-goog-api-key':key}:
    vendor==='anthropic'?{'x-api-key':key,'anthropic-version':'2023-06-01'}:
    vendor==='ollama'?{}:{Authorization:'Bearer '+key}
  const signal=AbortSignal.timeout(25000)
  async function read(url){
    let response
    try{response=await request(url,{headers,signal,redirect:'error'})}
    catch{throw Error(vendor==='ollama'?'Start Ollama and check its port.':'Could not reach the provider. Check your network and try again.')}
    if(!response.ok){
      const reason=({
        400:'Check the API key and selected provider.',
        401:'The provider rejected this key. Paste a valid API key.',
        403:vendor==='gemini'?'Access denied. Check the Gemini API is enabled and the key’s project and restrictions allow it.':'Access denied. Check key permissions and model-list access.',
        429:'Rate limit reached. Check usage limits and retry later.'
      })[response.status]||'Could not load models. Try again.'
      throw Error('HTTP '+response.status+' · '+reason)
    }
    try{return await response.json()}catch{throw Error('Unexpected model list response.')}
  }
  if(vendor==='openrouter'){
    const auth=await read('https://openrouter.ai/api/v1/key')
    if(!auth?.data)throw Error('Unable to verify the OpenRouter key.')
  }
  const ids=new Set(),url=new URL(urls[vendor]),seen=new Set()
  while(!seen.has(url.href)){
    seen.add(url.href)
    const page=await read(url.href)
    const rows=page.models??page.data
    if(!Array.isArray(rows))throw Error('Provider returned an invalid model list.')
    for(const row of rows){
      const inputs=row.inputModalities??row.supportedInputModalities??row.architecture?.input_modalities
      const outputs=row.outputModalities??row.supportedOutputModalities??row.architecture?.output_modalities
      if(Array.isArray(inputs)&&!inputs.some(x=>/^image$/i.test(x)))continue
      if(Array.isArray(outputs)&&!outputs.some(x=>/^text$/i.test(x)))continue
      if(vendor==='gemini'&&!row.supportedGenerationMethods?.includes('generateContent'))continue
      if(vendor==='openrouter'&&!inputs?.includes('image'))continue
      const id=vendor==='gemini'?row.name?.replace(/^models\//,''):row.id||row.name
      if(vendor==='gemini'&&(!/^gemini-/i.test(id)||/lyria|music|video|speech|translat|dialog|deep-think|^gemini-1[.\-]/i.test(id)))continue
      if(row.deprecated===true||/^(retired|disabled|deprecated|inactive)$/i.test(row.state||row.status))continue
      if(vendor==='gemini'&&/(?:^|-)(?:image|audio|robotics|computer-use|live|embedding|deep-research)(?:-|$)/i.test(id))continue
      if(!id||/embedding|^whisper|^tts-|^dall-e|^gpt-image|moderation|imagen-|veo-|-tts|native-audio/i.test(id))continue
      try{ids.add(validate({...input,model:id}).model)}catch{continue}
    }
    if(vendor==='gemini'&&page.nextPageToken)url.searchParams.set('pageToken',page.nextPageToken)
    else if(vendor==='anthropic'&&page.has_more&&page.last_id)url.searchParams.set('after_id',page.last_id)
    else break
  }
  if(!ids.size)throw Error(vendor==='ollama'?'No installed models. Install a vision model in Ollama first.':'No compatible models were listed for this key.')
  // Prefer high-allowance candidates from the supplied free-tier table.
  // This is a test order only. Actual access depends on the current project.
  function rank(id){
    if(vendor!=='gemini')return 0
    if(/^gemini-3\.5-flash-lite(?:-|$)/.test(id))return -3
    if(/^gemini-3\.1-flash-lite(?:-|$)/.test(id))return -2
    if(/^gemini-(?:4-(?:carbon|neon)|3\.1-pro|2(?:\.0)?-flash)(?:-|$)/.test(id))return 10
    return Number(/preview|experimental|exp-|latest/i.test(id))*2+Number(!id.includes('flash'))
  }
  return [...ids].sort((a,b)=>rank(a)-rank(b)||b.localeCompare(a,'en',{numeric:true}))
}
module.exports={days,validate,environment,discover}
