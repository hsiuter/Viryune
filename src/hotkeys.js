import {zh} from './i18n.js'
const named=['PageUp','PageDown','End','Home','Insert','Delete']
// Shown through say().
export const labels={toggle:zh('開始／停止輸出'),mute:zh('直播靜音'),hide:zh('顯示／隱藏角色')}

// Turns a keydown into the text the native side parses. Null while only modifiers are held.
export function comboFrom(e){
  const key=/^Key[A-Z]$/.test(e.code)?e.code.slice(3)
    :/^Digit\d$/.test(e.code)?e.code.slice(5)
    :/^F\d+$/.test(e.code)||named.includes(e.code)?e.code:null
  if(!key)return null
  return [e.ctrlKey&&'Ctrl',e.altKey&&'Alt',e.shiftKey&&'Shift',e.metaKey&&'Win',key].filter(Boolean).join('+')
}
export function decodeDesktop(text){
  const rows=text.split('\n').map(r=>r.split('\t'))
  const value=name=>rows.find(r=>r[0]===name)?.[1]??''
  return {close:value('close'),note:value('note'),guided:value('guided')!=='false',lang:value('lang')==='en'?'en':'zh',
    keys:rows.filter(r=>r[0]==='key').map(([,id,combo,error])=>({id,combo,error:error??''}))}
}
