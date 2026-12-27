import {ref} from 'vue'
import {ui,messages} from './locale/en.js'

// Traditional Chinese is the source text and doubles as the key. "zh" or "en".
export const lang=ref('zh')
export const detect=tag=>/^zh\b/i.test(tag??'')?'zh':'en'
const fill=(text,values)=>text.replace(/\{(\w+)\}/g,(all,name)=>values?.[name]??all)

// Text written in the panel.
export const t=(text,values)=>fill(lang.value==='en'?ui[text]??messages[text]??text:text,values)
// Marks text that is stored first and shown through say(), so it follows a language change.
export const zh=text=>text

// Messages from the native side. They may carry details such as a Windows error,
// so known phrases are replaced and everything else is kept.
const phrases=Object.entries(messages).sort((a,b)=>b[0].length-a[0].length)
const marks={'。':'. ','，':', ','：':': ','；':'; '}
export function say(text){
  if(lang.value!=='en'||!text)return text
  for(const [from,to] of phrases)text=text.replaceAll(from,()=>to)
  return text.replace(/[。，：；]/g,m=>marks[m]).trim()
}
