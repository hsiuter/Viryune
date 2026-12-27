import {zh} from './i18n.js'
// Both hosts accept exactly the same line-delimited control messages.
export function createControl(tauri,hash,send=fetch){
 const token=hash.slice('#studio='.length)
 return async (...fields)=>{
   const message=fields.join('\n')
   if(tauri)return tauri.core.invoke('control',{message})
   const response=await send('/control',{
     method:'POST',headers:{'X-Viryune-Key':token},body:message,
     signal:AbortSignal.timeout(10000)
   })
   const result=await response.text()
   if(!response.ok)throw Error(result||zh('本機程式連線失敗'))
   return result
 }
}
