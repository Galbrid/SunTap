const {contextBridge,ipcRenderer}=require('electron')
contextBridge.exposeInMainWorld('suntap',{
  setup:(action,data)=>ipcRenderer.invoke('setup',action,data),
  send:(name,data)=>ipcRenderer.send('action',name,data),
  listen:fn=>{const h=(_,name,data)=>fn(name,data);ipcRenderer.on('event',h);return ()=>ipcRenderer.removeListener('event',h)}
})
