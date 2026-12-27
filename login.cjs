const crypto=require('node:crypto')
const http=require('node:http')
const fs=require('node:fs')
const path=require('node:path')
const random=()=>crypto.randomBytes(32).toString('base64url')

async function login(root,open){
  let client
  try{client=JSON.parse(fs.readFileSync(path.join(root,'google-client.json'),'utf8')).installed}catch{}
  if(!client?.client_id||!client.client_secret)
    throw Error('Add your Google Desktop OAuth download as google-client.json in the SunTap folder.')
  const state=random(), verifier=random()
  const server=http.createServer()
  let timer
  try{
    const code=await new Promise((resolve,reject)=>{
      timer=setTimeout(()=>reject(Error('Login timed out. Try again.')),120000)
      server.on('error',()=>reject(Error('Cannot start the local login listener.')))
      server.on('request',(req,res)=>{
        const url=new URL('http://localhost'+req.url)
        if(url.pathname!=='/'||url.searchParams.get('state')!==state){
          res.writeHead(400).end();return
        }
        res.writeHead(200,{'Content-Type':'text/plain','Cache-Control':'no-store'}).end('Return to SunTap to finish signing in.')
        const value=url.searchParams.get('code')
        if(value)resolve(value)
        else reject(Error('Google sign-in cancelled.'))
      })
      server.listen(0,'127.0.0.1',()=>{
        const params=new URLSearchParams({client_id:client.client_id,redirect_uri:redirect(),
          response_type:'code',scope:'openid email',state,prompt:'select_account',
          code_challenge_method:'S256',code_challenge:crypto.createHash('sha256').update(verifier).digest('base64url')})
        open('https://accounts.google.com/o/oauth2/v2/auth?'+params).catch(()=>reject(Error('Could not open your browser.')))
      })
    })
    function redirect(){return 'http://127.0.0.1:'+server.address().port+'/'}
    const token=await fetch('https://oauth2.googleapis.com/token',{method:'POST',signal:AbortSignal.timeout(15000),
      body:new URLSearchParams({code,client_id:client.client_id,client_secret:client.client_secret,
        code_verifier:verifier,redirect_uri:redirect(),grant_type:'authorization_code'})})
    if(!token.ok)throw Error('Check your Google Desktop OAuth client settings.')
    const {access_token}=await token.json()
    const info=await fetch('https://openidconnect.googleapis.com/v1/userinfo',{
      headers:{Authorization:'Bearer '+access_token},signal:AbortSignal.timeout(15000)})
    const user=await info.json()
    if(!info.ok||!user.email_verified||!user.email)throw Error('Google could not verify this email.')
    return user.email
  }finally{clearTimeout(timer);server.close()}
}
module.exports=login
