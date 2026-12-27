import React,{useState} from 'react'
import './account.css'

const roles={
  Student:'M2 9l10-5 10 5-10 5z M6 12v5q6 5 12 0v-5 M22 9v7',
  Developer:'M7 6l-6 6 6 6 M17 6l6 6-6 6 M14 3l-4 18',
  Designer:'M4 20l2-7L17 2l5 5-11 11z M14 5l5 5 M6 13l5 5',
  Professional:'M3 7h18v13H3z M8 7V4h8v3 M3 12q9 4 18 0 M12 12v4',
  Creator:'M3 6h13v13H3z M16 11l6-4v11l-6-4',
  Explorer:'M12 2a10 10 0 1 0 .01 0 M17 7l-3 7-7 3 3-7z'
}
const hobbies={
  Music:'M9 17V6l12-3v12 M9 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0 M21 15a3 3 0 1 1-6 0 3 3 0 0 1 6 0',
  Gaming:'M7 6h10q4 0 5 12-1 4-6-2H8q-5 6-6 2Q3 6 7 6 M6 11h4 M8 9v4 M16 12h.2 M18 10h.2',
  Reading:'M12 7Q7 4 2 5v14q5-1 10 2 5-3 10-2V5q-5-1-10 2v14',
  Photography:'M2 7h5l2-3h6l2 3h5v13H2z M12 9a4 4 0 1 0 .01 0',
  Travel:'M2 13l8-4V4q2-5 4 0v5l8 4v3l-8-2v4l2 2v2l-4-1-4 1v-2l2-2v-4l-8 2z',
  Fitness:'M2 10v4 M5 6v12 M8 8v8 M8 12h8 M16 8v8 M19 6v12 M22 10v4',
  Coding:roles.Developer,
  Art:'M12 2a10 10 0 1 0 0 20q4 0 2-4t4-4q5 0 3-6Q18 2 12 2 M7 10h.4 M11 6h.4 M16 8h.4 M7 15h.4',
  Gardening:'M4 21Q4 4 21 3q0 18-16 15 M4 21L16 9'
}
export default function Account({page,go,finish,Orb,busy,error}){
  const [name,setName]=useState(''),[email,setEmail]=useState('')
  const [role,pick]=useState(''),[likes,select]=useState([])
  const login=page==='login',register=page==='register',roleStep=page==='role'
  const step=['register','role','hobbies'].indexOf(page)+1
  const back=['welcome','register','role'][step-1]||'welcome'
  function submit(e){
    e.preventDefault()
    if(register)go('role')
    else if(roleStep)go('hobbies')
    else finish({email:email.trim()})
  }
  const google=<button type="button" className="google" disabled><strong>G</strong> Continue with Google <small>Coming soon</small></button>
  return <section className="sheet onboarding">
    <div key={page} className={'scene '+page}>
      {page==='welcome'?<>
        <Orb/><h1>Welcome to SunTap</h1>
        <p>Start with a task. Preview each step or let SunTap work on your desktop.</p>
        <button className="primary" onClick={()=>go('register')}>Create new account</button>
        <button className="alternative" onClick={()=>go('login')}>Log in</button>{google}
        <small>Demo mode · No online account is created.</small>
      </>:<>
        <div className="stepNav"><button onClick={()=>go(back)} disabled={busy}>← Back</button>
          <span>{step?'Step '+step+' of 3':'Demo login'}</span></div>
        {!!step&&<progress max="3" value={step}/>}
        <form onSubmit={submit}>
          {login||register?<>
            <h1>{login?'Welcome back':'Create your account'}</h1>
            <p>Demo only. Use sample details. Any valid email works without a password.</p>
            {register&&<label>Full name<input required maxLength={60} pattern=".*\S.*" value={name} onChange={e=>setName(e.target.value)} placeholder="Alex Kumar"/></label>}
            <label>Email address<input required type="email" maxLength={254} pattern=".+@.+[.].+" value={email} onChange={e=>setEmail(e.target.value)} placeholder="alex@example.com"/></label>
          </>:<>
            <h1>{roleStep?'What describes you best?':'What do you enjoy?'}</h1>
            <p>{roleStep?'Choose one role, '+name.trim().split(/\s+/)[0]+'.':'Pick one or more hobbies. These choices are for this demo only.'}</p>
            <div className="picks">{Object.entries(roleStep?roles:hobbies).map(([title,path])=>{
              const on=roleStep?role===title:likes.includes(title)
              return <button type="button" key={title} aria-pressed={on} onClick={()=>roleStep?pick(title):select(on?likes.filter(x=>x!==title):[...likes,title])}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d={path}/></svg>{title}
              </button>
            })}</div>
          </>}
          <button className="primary" disabled={busy||(roleStep&&!role)||(page==='hobbies'&&!likes.length)}>{login?'Log in':step===3?'Create demo account':'Continue'}</button>
          {(login||register)&&<>{google}<button type="button" onClick={()=>go(login?'register':'login')}>{login?'Create new account':'Already have an account? Log in'}</button></>}
        </form>
      </>}
      {error&&<small role="alert">{error}</small>}
    </div>
  </section>
}
