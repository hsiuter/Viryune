<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue'
import { decodeProfile, initialRoute, routeDevice } from './profiles.js'
import { resources, audioState, audioReport, labEndpoints } from './monitor.js'
import mark from './viryune.svg'
import { createControl } from './control.js'
import { comboFrom, decodeDesktop, labels } from './hotkeys.js'
import { detect, lang, say, t, zh } from './i18n.js'
lang.value=detect(navigator.language)
const desktop = !!window.__TAURI__
const request = createControl(window.__TAURI__,location.hash)
const windows=ref([]), senders=ref([]), devices=ref([])
const game=ref(''), avatar=ref(''), route=ref('off'), confirmed=ref(false)
const profile=ref(decodeProfile('new')), hint=ref(''), storage=ref('')
const busy=ref(false), notice=ref(''), state=ref(['idle']), closed=ref(false), offline=ref(false)
const active=computed(()=>state.value[0]!=='idle')
const ready=computed(()=>state.value[0]==='live')
const autoId=ref('')
const device=computed(()=>routeDevice(devices.value,route.value,autoId.value))
const quiet=computed(()=>device.value?.[5]==='mute')
const preview=computed(()=>game.value==='avatar')
const flag=i=>active.value?state.value[i]==='true':Boolean(profile.value.flags[i])
const meter=i=>Number(state.value[i]||0)
const stats=ref(null)
const resetDialog=ref(null)
const settings=ref({close:'',note:'',guided:true,keys:[]}), guide=ref(null), keysDialog=ref(null), closeDialog=ref(null)
const recording=ref(''), keyError=ref('')
const native=async(...fields)=>{
 const text=await window.__TAURI__.core.invoke('desktop',{message:fields.join('\n')})
 if(text){settings.value=decodeDesktop(text);lang.value=settings.value.lang}
}
watch(lang,v=>{document.documentElement.lang=v==='en'?'en':'zh-Hant'},{immediate:true})
async function switchLanguage(){
 const next=lang.value==='en'?'zh':'en'
 if(!desktop){lang.value=next;return}
 try{await native('lang',next)}catch(e){notice.value=String(e)}
}
const shortcut=id=>settings.value.keys.find(k=>k.id===id&&!k.error)?.combo
async function record(id){
 keyError.value=''
 recording.value=id
 // Otherwise the current combination fires instead of reaching this dialog.
 await native('pause')
}
async function saveKey(id,combo){
 recording.value=''
 try{await native('key',id,combo);keyError.value=''}
 catch(e){keyError.value=labels[id]+'：'+String(e)+zh('，保留原設定。');await native('resume')}
}
async function stopRecording(){
 recording.value=''
 await native('resume')
}
function onKey(e){
 if(!recording.value)return
 e.preventDefault()
 e.stopPropagation()
 if(e.code==='Escape'){stopRecording();return}
 const combo=comboFrom(e)
 if(combo&&!e.repeat)saveKey(recording.value,combo)
}
async function setClose(mode,act){
 try{
 await native('close',mode)
 if(act){closeDialog.value.close();await native(mode)}
 }catch(e){keyError.value=notice.value=String(e)}
}
const askClose=()=>{if(!closeDialog.value.open)closeDialog.value.showModal()}
// Tray and hotkeys start through the same checks as the button.
async function remoteStart(){
 if(active.value||busy.value)return
 await refresh()
 if(allowed.value&&!notice.value)await toggle()
 if(!active.value||notice.value){
  if(!notice.value)notice.value=game.value?zh('目前的音訊或角色設定需要確認，請檢查後按「開始輸出」。'):zh('找不到上次的遊戲，請先開啟遊戲或手動選擇視窗。')
  await native('show')
 }
}
const lab=ref(null), testing=ref(false), result=ref(null)
const canTest=computed(()=>!busy.value&&!offline.value&&!active.value&&!preview.value&&game.value&&
  device.value&&(device.value[3]==='free'||(device.value[3]==='unknown'&&confirmed.value)))
const listed=ref([]), endpoints=computed(()=>labEndpoints(listed.value)), candidate=ref(null), labConfirmed=ref(false)
function openTest(endpoint=null){
 candidate.value=endpoint
 result.value=null
 labConfirmed.value=false
 lab.value.showModal()
}
const report=computed(()=>result.value&&(result.value.error?{passed:false,detail:say(result.value.error)}:audioReport(result.value.data)))
const testReady=computed(()=>candidate.value?
 !busy.value&&!offline.value&&!active.value&&
 (candidate.value.state==='free'||(candidate.value.state==='unknown'&&labConfirmed.value)):canTest.value)
async function testAudio(){
 if(!testReady.value)return
 const target=candidate.value?.id??device.value[1]
 busy.value=testing.value=true
 result.value=null
 try{
  const data=await request(candidate.value?'lab-test':'audio-test',target,'acknowledged',(candidate.value?labConfirmed.value:confirmed.value)?'yes':'no')
  result.value={data}
 }catch(e){result.value={error:String(e)}}
 finally{busy.value=testing.value=false}
}
const reconnecting=computed(()=>!offline.value&&ready.value&&avatar.value&&!flag(2)&&!flag(1))
const audioLabel=computed(()=>audioState(route.value,{
 live:ready.value,ready:flag(12),relay:flag(19),muted:flag(7),error:state.value[13]
}))
let statsTimer
async function monitor(){
 try{ stats.value=resources(await request('resources'),stats.value,performance.now()) }
 catch{stats.value=null}
 if(!disposed&&!closed.value)statsTimer=setTimeout(monitor,1500)
}
const level=i=>meter(i)?20*Math.log10(meter(i)/32768):-Infinity
const db=i=>Number.isFinite(level(i))?level(i).toFixed(1)+' dB':'−∞ dB'
const missing=computed(()=>!['off','meter'].includes(route.value)&&!device.value)
const allowed=computed(()=>game.value && (!preview.value||avatar.value) && !missing.value && device.value?.[3]!=='busy' && (device.value?.[3]!=='unknown'||confirmed.value))
async function loadProfile(){
 confirmed.value=custom.value=false
 const p=decodeProfile(game.value?await request('profile',game.value):'new')
 profile.value=p
 avatar.value=p.saved?p.sender:(senders.value.find(s=>/vtubestudio/i.test(s[1]))?.[1]||'VTubeStudioSpout')
 route.value=initialRoute(p,preview.value,autoId.value)
 if(game.value)hint.value=p.temporary?zh('無法取得遊戲路徑，本次設定不會儲存。'):p.saved?zh('已載入設定檔，變更會自動儲存。'):route.value==='auto'?zh('新設定檔，已自動選擇閒置的音訊裝置。'):zh('新設定檔，預設關閉音訊。')
}
async function editProfile(action){
 if(!game.value||active.value)return
 busy.value=true
 notice.value=''
 confirmed.value=false
 try{
 if(action==='save'&&profile.value.temporary)return
 if(action==='reset')storage.value=await request('reset',game.value)
 else if(action==='save')storage.value=await request('save',game.value,avatar.value,route.value,profile.value.height,profile.value.fps)
 await loadProfile()
 }catch(e){notice.value=String(e);game.value=''}
 finally{busy.value=false}
}
const status=computed(()=>offline.value?t('連線中斷'):reconnecting.value&&preview.value?t('等待角色'):ready.value?t('輸出中'):active.value?t('準備中'):t('待機'))
const refresh=async()=>{
 busy.value=true
 notice.value=''
 try{
 const rows=(await request('list')).split('\n').map(row=>row.split('\t'))
 windows.value=rows.filter(r=>r[0]==='window'&&!/^Viryune Studio(?:$| - )/.test(r[2]))
 senders.value=rows.filter(r=>r[0]==='sender')
 listed.value=rows
 devices.value=rows.filter(r=>r[0]==='device')
 autoId.value=rows.find(r=>r[0]==='auto')?.[1]||''
 if(!active.value){
 storage.value=rows.find(r=>r[0]==='storage')?.[1]||''
 hint.value=rows.find(r=>r[0]==='hint')?.[1]||''
 if(!preview.value && !windows.value.some(w=>w[1]===game.value))game.value=rows.find(r=>r[0]==='restore')?.[1]||''
 await loadProfile()
 }
 notice.value=rows.find(r=>r[0]==='warning')?.[1]||''
 }catch(e){notice.value=String(e)}finally{busy.value=false}
}
// Games opened after Viryune appear without pressing the refresh button.
// Leaves the current selection and any message alone.
let looked=0
async function look(){
 if(active.value||busy.value||offline.value||Date.now()-looked<1000)return
 looked=Date.now()
 try{
 const rows=(await request('list')).split('\n').map(row=>row.split('\t'))
 if(active.value||busy.value)return
 windows.value=rows.filter(r=>r[0]==='window'&&!/^Viryune Studio(?:$| - )/.test(r[2]))
 senders.value=rows.filter(r=>r[0]==='sender')
 const last=rows.find(r=>r[0]==='restore')?.[1]
 if(!game.value&&last){game.value=last;await loadProfile()}
 }catch{}
}
let timer,disposed=false,hold=0,revision=0
async function poll(){
 try{
 const before=revision
 const data=(await request('status')).split('\t')
 if(before===revision&&!busy.value&&Date.now()>=hold){
   const ended=active.value&&data[0]==='idle'
   state.value=data
   if(data.length>=24){
     profile.value.height=Number(data[21])
     profile.value.fps=Number(data[22])
   }
   if(data.length>=29){
     profile.value.follow=data[24]==='true'
     profile.value.chroma=data[25]
     profile.value.strength=Number(data[26])
   }
   if(data.length>=20){
     game.value=data[16]
     avatar.value=data[17]
     route.value=data[18]
     storage.value=data[20]||''
   }
   if(ended||offline.value){if(ended)game.value='';await refresh()}
   offline.value=false
 }
 }catch{offline.value=true}
 if(!disposed&&!closed.value)timer=setTimeout(poll,active.value?200:900)
}
async function command(...args){
 try{await request(...args)}catch(e){notice.value=String(e)}
}
async function toggle(){
 revision++
 busy.value=true
 notice.value=''
 try{
 if(active.value){await request('stop')}
 else{
 await request('start',game.value,avatar.value,preview.value?'off':route.value,profile.value.gain,confirmed.value?'yes':'no',profile.value.height,profile.value.fps)
 state.value=['starting']
 }
 }catch(e){notice.value=String(e)}
 finally{revision++;busy.value=false}
}
function slider(name,idx,e){
 hold=Date.now()+320
 state.value[idx]=e.target.value
 command(name,e.target.value)
}
// Works before and during output. Before output, a new game also keeps its other choices.
let adjusting
function adjust(delay=0){
 hold=Date.now()+delay+400
 clearTimeout(adjusting)
 adjusting=setTimeout(async()=>{
 try{
 const p=profile.value
 if(!active.value&&!p.saved){
  await request('save',game.value,avatar.value,route.value,p.height,p.fps)
  p.saved=true
 }
 await request('adjust',game.value,p.chroma,p.strength,p.follow?'yes':'no')
 }catch(e){notice.value=String(e)}
 },delay)
}
const presets=['','#00ff00','#0000ff'], custom=ref(false)
const keyMode=computed(()=>custom.value||!presets.includes(profile.value.chroma)?'custom':profile.value.chroma)
function chooseKey(e){
 custom.value=e.target.value==='custom'
 profile.value.chroma=custom.value?profile.value.chroma||'#ff00ff':e.target.value
 adjust()
}
const showing=computed(()=>{
 if(!ready.value||preview.value||state.value.length<29)return ''
 const name=state.value[27]
 return !name?t('正在等待遊戲重新開啟。輸出視窗會保持開啟，Discord 不用重新分享。'):
  state.value[28]!=='true'?t('已找到「{name}」，正在等待畫面。若一直沒出現，請將遊戲改為無邊框視窗。',{name}):t('目前畫面：{name}',{name})
})
function position(e){
 if(!ready.value)return
 const r=e.currentTarget.getBoundingClientRect()
 command('position',Math.round((e.clientX-r.left)*1280/r.width),Math.round((e.clientY-r.top)*720/r.height))
}
async function quit(){
 try{await request('quit');closed.value=true;clearTimeout(timer);clearTimeout(statsTimer)}catch(e){notice.value=String(e)}
}
onMounted(async()=>{
 const icon=document.createElement('link')
 icon.rel='icon';icon.href=mark;document.head.appendChild(icon)
 if(desktop){
  addEventListener('viryune-start',remoteStart)
  addEventListener('viryune-close',askClose)
  addEventListener('keydown',onKey,true)
  native('get').then(()=>{if(!settings.value.guided)guide.value.showModal()}).catch(e=>{notice.value=String(e)})
 }
 addEventListener('focus',look)
 await refresh();poll();monitor()
})
onUnmounted(()=>{disposed=true;removeEventListener('focus',look);removeEventListener('viryune-start',remoteStart);removeEventListener('viryune-close',askClose);removeEventListener('keydown',onKey,true);clearTimeout(timer);clearTimeout(statsTimer)})
</script>

<template>
<div class="studio">
 <div v-if="closed" class="finished">{{t('Viryune Studio 已結束，可以關閉此分頁。')}}</div>
 <div v-else class="frame">
 <div class="bar">
 <div class="brand"><img :src="mark" width="38" height="38" alt="">Viryune Studio <em>v1.0.0-rc.4</em></div>
 <div class="stats" :title="t('Viryune 主程序使用量，不含瀏覽器或遊戲')">CPU <b>{{stats?.cpu??'—'}}</b> RAM <b>{{stats?.ram??'—'}}</b></div>
 <div class="badge" role="status" :class="{on:ready&&!offline}">●　{{status}}</div>
 <button class="lang" :lang="lang==='en'?'zh-Hant':'en'" :aria-label="lang==='en'?'切換為中文':'Switch to English'" @click="switchLanguage">{{lang==='en'?'中文':'EN'}}</button>
 <button @click="refresh" :disabled="active||busy">↻　{{busy?t('處理中'):t('更新來源')}}</button>
 <button v-if="desktop" @click="guide.showModal()">{{t('使用教學')}}</button>
 <button v-if="desktop" @click="keyError='';keysDialog.showModal()">{{t('快捷鍵')}}</button>
 <button :disabled="active||busy" :title="active?t('請先停止輸出'):''" @click="desktop?native('quit'):quit()">{{t('結束程式')}}</button>
 </div>
 <div class="hero">
 <div><div class="over">DISCORD　 /　 APPLICATION WINDOW</div>
 <h1>Viryune Output</h1><div class="muted">{{profile.height*16/9}} × {{profile.height}} · {{ready ? t('本機輸出 {rate}',{rate:meter(23)>0?meter(23).toFixed(1)+' FPS':t('測量中')}) : 'DirectX 11'}}</div></div>
 <div class="modes">
 <label>{{t('解析度')}}<select v-model.number="profile.height" :disabled="active||busy||!game" @change="editProfile('save')">
 <option v-for="h in [720,1080,1440]" :key="h" :value="h">{{h}}p</option></select></label>
 <label>{{t('目標幀率')}}<select v-model.number="profile.fps" :disabled="active||busy||!game" @change="editProfile('save')">
 <option v-for="f in [30,60]" :key="f" :value="f">{{f}} FPS</option></select></label>
 </div>
 <button class="run" :class="{stopBtn:active}" :disabled="busy||offline||(!active&&!allowed)" @click="toggle">{{active?'■　'+t('停止輸出'):'▶　'+t('開始輸出')}}</button>
 </div>
 <div v-if="offline||notice||(!active&&state[1])||state[13]" class="warning" role="alert">{{offline?t('連線中斷，正在重試。若主程式已關閉，請重新開啟 Viryune Studio。'):say(notice||state[13]||state[1])}}</div>
 <div v-if="reconnecting" class="retry" role="status">{{t('等待 {name}，每秒自動重連。請確認 VTube Studio 已開啟 Spout2。',{name:avatar})}}</div>
 <dialog v-if="desktop" ref="keysDialog" aria-labelledby="keysTitle" @close="recording&&stopRecording()" @cancel="recording&&$event.preventDefault()">
 <h2 id="keysTitle">{{t('快捷鍵與關閉方式')}}</h2>
 <p>{{t('在遊戲中也有效。請搭配 Ctrl、Alt 或 Win，並避開遊戲本身的按鍵。')}}</p>
 <p v-if="settings.note" class="problem">{{say(settings.note)}}</p>
 <div v-for="k in settings.keys" :key="k.id" class="keyRow">
 <span>{{say(labels[k.id])}}</span>
 <button :class="{on:recording===k.id}" @click="recording===k.id?stopRecording():record(k.id)">{{recording===k.id?t('請按組合鍵，Esc 取消'):k.combo||t('未設定')}}</button>
 <button :disabled="!k.combo||!!recording" :aria-label="t('清除{name}',{name:say(labels[k.id])})" @click="saveKey(k.id,'')">{{t('清除')}}</button>
 <small v-if="k.error" class="problem">{{t('{reason}，目前無效',{reason:say(k.error)})}}</small>
 </div>
 <p v-if="keyError" class="problem" role="alert">{{say(keyError)}}</p>
 <label for="closeMode">{{t('按下視窗的 ✕ 時')}}</label>
 <select id="closeMode" :value="settings.close" @change="setClose($event.target.value)">
 <option v-if="settings.close==='ask'" value="ask" disabled>{{t('第一次關閉時詢問')}}</option>
 <option value="tray">{{t('縮到系統匣，繼續輸出')}}</option><option value="quit">{{t('停止輸出並結束程式')}}</option></select>
 <div class="actions"><button @click="keysDialog.close()">{{t('完成')}}</button></div>
 </dialog>
 <dialog v-if="desktop" ref="guide" class="guide" aria-labelledby="guideTitle" @close="settings.guided||native('guided').catch(()=>{})">
 <h2 id="guideTitle">{{t('第一次使用 Viryune')}}</h2>
 <ol>
 <li><b>{{t('準備角色')}}</b>　{{t('在 VTube Studio 開啟 Spout2 輸出與透明背景。不用角色的話，「角色來源」選「關閉角色」。')}}</li>
 <li><b>{{t('選擇遊戲')}}</b>　{{t('先開啟遊戲，建議用無邊框視窗，再按「更新來源」並選擇遊戲視窗。')}}</li>
 <li><b>{{t('選擇音訊')}}</b>　{{autoId?t('用預設的「自動（建議）」即可。輸出時會把一個閒置裝置靜音，停止後還原。'):t('這台電腦目前沒有可自動使用的閒置裝置。請看完整手冊的 Voicemeeter 設定。')}}</li>
 <li><b>{{t('開始輸出')}}</b>　{{t('按「開始輸出」，在出現的 Viryune Output 視窗拖曳角色、用滾輪縮放。')}}</li>
 <li><b>{{t('在 Discord 分享')}}</b>　{{t('分享「Viryune Output」這個視窗並開啟音訊，不要分享整個螢幕。')}}</li>
 </ol>
 <p>{{t('第一次直播前，請用另一個帳號確認觀眾聽得到遊戲聲。')}}</p>
 <p v-if="keyError" class="problem" role="alert">{{say(keyError)}}</p>
 <div class="actions"><button @click="native('manual').catch(e=>{keyError=String(e)})">{{t('開啟完整手冊')}}</button><button class="on" autofocus @click="guide.close()">{{t('開始使用')}}</button></div>
 </dialog>
 <dialog v-if="desktop" ref="closeDialog" aria-labelledby="closeTitle">
 <h2 id="closeTitle">{{t('關閉視窗後要繼續執行嗎？')}}</h2>
 <p>{{t('縮到系統匣後，Viryune 會繼續輸出，快捷鍵也有效。可從工作列右側的圖示重新開啟或結束。')}}</p>
 <p v-if="active" class="problem">{{t('目前正在輸出，結束程式會中斷直播畫面。')}}</p>
 <p>{{t('之後會記住這個選擇，可在「快捷鍵」中更改。')}}</p>
 <div class="actions"><button @click="setClose('quit',true)">{{t('結束程式')}}</button><button class="on" autofocus @click="setClose('tray',true)">{{t('縮到系統匣')}}</button></div>
 </dialog>
 <dialog ref="resetDialog" aria-labelledby="resetTitle">
 <h2 id="resetTitle">{{preview?t('重設角色預覽設定？'):t('重設此遊戲設定？')}}</h2>
 <p>{{t('將清除角色位置、去背、視窗跟隨、音訊裝置、解析度與幀率設定。')}}</p>
 <form method="dialog" class="actions"><button autofocus>{{t('取消')}}</button><button class="stopBtn" @click="editProfile('reset')">{{t('確認重設')}}</button></form>
 </dialog>
 <dialog ref="lab" aria-labelledby="labTitle" @cancel="testing&&$event.preventDefault()">
 <h2 id="labTitle">{{t('Viryune Audio · 聲道測試')}}</h2>
 <p class="target">{{candidate?.name??device?.[2]}}</p>
 <label class="confirm" v-if="candidate?.state==='unknown'"><input type="checkbox" v-model="labConfirmed" :disabled="testing">{{t('已確認測試通道閒置且無回送')}}</label>
 <p>{{t('將以 48 kHz 先送左聲道，再送右聲道，各 0.25 秒。')}} {{!candidate&&quiet?t('測試期間會將此裝置靜音，結束後還原。'):t('若裝置有回送，你可能聽見兩聲測試音。請先確認虛擬通道閒置，且沒有回送到耳機、喇叭或麥克風。')}}</p>
 <p v-if="testing" role="status">{{t('正在比對 Viryune 的程序回讀…')}}</p>
 <div v-else-if="report" role="status" class="report">
 <b :class="{problem:!report.passed}">{{report.passed?t('左右聲道回讀通過'):t('未能確認雙聲道回讀')}}</b>
 <p>{{report.detail}}</p>
 <p v-if="report.reason" class="problem">{{report.reason}}</p>
 </div>
 <p>{{t('這項測試不會建立新裝置。仍需在 Discord 確認觀眾收音，並檢查本機有沒有重複播放。')}}</p>
 <div class="actions"><button :disabled="testing" @click="lab.close()">{{t('關閉')}}</button>
 <button class="on" :disabled="!testReady" @click="testAudio">{{result?t('重新測試'):t('確認並播放測試音')}}</button></div>
 </dialog>
 <div class="columns">
 <div class="card">
 <h2>{{t('直播來源')}} <button :disabled="!game||busy||active||profile.temporary" @click="resetDialog.showModal()">{{preview?t('重設預覽'):t('重設此遊戲')}}</button></h2>
 <p v-if="storage" class="note">{{say(storage)}}</p>
 <p v-if="hint&&!active">{{say(hint)}}</p>
 <label>{{t('遊戲視窗')}}</label>
 <select :aria-label="t('遊戲視窗')" v-model="game" :disabled="active||busy" @pointerenter="look" @change="editProfile('load')">
 <option disabled value="">{{t('選擇要分享的視窗')}}</option><option value="avatar">{{t('僅預覽角色')}}</option>
 <option v-for="w in windows" :key="w[1]" :value="w[1]">{{w[2]}}　·　{{w[1].split(':')[1]}}</option>
 </select>
 <template v-if="game&&!preview">
 <label class="check"><input type="checkbox" v-model="profile.follow" :disabled="busy||(profile.temporary&&!active)" @change="adjust()">{{t('自動跟隨遊戲視窗')}}</label>
 <p role="status">{{showing||t('大廳開啟遊戲時會自動切換，遊戲關閉後繼續等待。像英雄聯盟這類遊戲，請選大廳視窗。')}}</p>
 </template>
 <label>{{t('角色來源')}} <span v-if="active&&avatar">{{flag(2)?t('已隱藏'):flag(1)?t('已連線'):t('等待訊號')}}</span></label>
 <select aria-label="Spout2" v-model="avatar" :disabled="active||busy||!game" @change="editProfile('save')"><option value="">{{t('關閉角色')}}</option>
 <option v-for="s in senders" :key="s[1]" :value="s[1]">{{s[1]}}</option>
 <option v-if="!senders.some(s=>s[1]==='VTubeStudioSpout')" value="VTubeStudioSpout">{{t('等待 {name}',{name:'VTubeStudioSpout'})}}</option>
 <option v-if="avatar&&avatar!=='VTubeStudioSpout'&&!senders.some(s=>s[1]===avatar)" :value="avatar">{{t('等待 {name}',{name:avatar})}}</option></select>
 <template v-if="avatar&&game">
 <label for="chroma">{{t('去背顏色')}}</label>
 <div class="chroma"><select id="chroma" :value="keyMode" :disabled="busy||(profile.temporary&&!active)" @change="chooseKey">
 <option value="">{{t('不使用（角色背景已透明）')}}</option><option value="#00ff00">{{t('綠色')}}</option><option value="#0000ff">{{t('藍色')}}</option><option value="custom">{{t('自訂顏色')}}</option></select>
 <input v-if="keyMode==='custom'" type="color" :aria-label="t('自訂顏色')" v-model="profile.chroma" @input="adjust(120)"></div>
 <template v-if="keyMode">
 <label for="strength">{{t('去背強度')}} <span>{{profile.strength}}%</span></label>
 <input id="strength" type="range" min="0" max="100" v-model.number="profile.strength" @input="adjust(120)">
 <p>{{t('角色身上相近的顏色也會變透明，請選角色沒有用到的顏色。')}}</p>
 </template>
 </template>
 <div class="routeHead"><label for="route">{{t('遊戲音訊 · 48 kHz 雙聲道')}}</label>
 <button v-if="!active" :disabled="!canTest" @click="openTest()">{{t('測試聲道')}}</button></div>
 <select id="route" :aria-label="t('音訊轉送')" v-model="route" :disabled="active||busy||preview||!game" @change="editProfile('save')">
 <option v-if="missing&&route!=='auto'" disabled :value="route">{{t('上次的裝置尚未連接')}}</option>
 <option v-if="autoId||route==='auto'" value="auto" :disabled="!autoId">{{autoId?t('自動（建議）· {name}',{name:devices.find(d=>d[1]===autoId)?.[2]}):t('自動 · 目前沒有閒置裝置')}}</option>
 <option value="off">{{t('關閉音訊')}}</option><option value="meter">{{t('僅監看遊戲音量')}}</option>
 <option v-for="d in devices" :key="d[1]" :value="d[1]" :disabled="d[3]==='busy'">{{d[2]}} · {{say(d[4])}}{{d[5]==='mute'&&d[3]!=='busy'?' · '+t('轉送時靜音'):''}}</option>
 </select>
 <p v-if="!active&&(missing||device?.[3]==='busy')" class="note">{{route==='auto'?t('沒有閒置的內建音效或螢幕音訊。請手動選擇裝置，或使用 Voicemeeter 等虛擬通道。'):t('原裝置不可用。請重新連接後更新來源，或手動選擇其他音訊模式。')}}</p>
 <label class="confirm" v-if="device?.[3]==='unknown'"><input type="checkbox" v-model="confirmed" :disabled="active">{{quiet?t('已確認沒有其他程式使用此裝置'):t('已確認此通道閒置，且未回送至耳機或麥克風')}}</label>
 <p>{{preview?t('角色預覽不擷取遊戲音訊。'):route==='meter'?t('此模式只顯示音量，不會轉送遊戲聲音。'):quiet?(active?t('「{name}」已靜音，停止輸出後會還原。直播中請勿取消靜音。',{name:device[2]}):t('輸出期間會將「{name}」整個靜音，停止後還原。觀眾仍聽得到，但你無法用它聽聲音。',{name:device[2]})):device?t('請使用未回送的虛擬通道，避免遊戲聲音重複播放。'):t('若要分享遊戲聲，請選擇獨立音訊輸出裝置。')}}</p>
 </div>
 <div class="card">
 <h2>{{t('角色位置')}} <button :disabled="!ready" @click="command('key','reset')">{{t('重設')}}</button></h2>
 <div class="pad" @click="position" :class="{enabled:ready}">
 <div class="inner"></div>
 <div class="pin" :class="{dim:flag(2)}" :style="{left:(state[14]??profile.x)/12.8+'%',top:(state[15]??profile.y)/7.2+'%'}"><svg viewBox="0 0 36 36" width="36" height="36" fill="currentColor"><circle cx="18" cy="12" r="6"/><path d="M6 30a12 10 0 0124 0z"/></svg></div>
 <small>16:9</small>
 </div>
 <p>{{t('輸出後點擊定位，或在輸出視窗拖曳角色。')}}</p>
 <label>{{t('縮放')}} <span>{{state[5]??profile.scale}}%</span></label>
 <input type="range" :aria-label="t('縮放')" min="5" max="400" :value="state[5]??profile.scale" :disabled="!ready" @input="slider('scale',5,$event)">
 <div class="actions"><button v-for="([key,title,i]) in [['mirror',t('水平翻轉'),3],['flip',t('上下翻轉'),4],['hide',t('隱藏'),2]]" :key="key" :disabled="!ready" :class="{on:flag(i)}" @click="command('key',key)">{{title}}</button></div>
 </div>
 </div>
 <div class="card audio">
 <div><h2>{{t('直播音量')}} <span class="audioState" :class="{problem:state[13]}">{{audioLabel}}</span><button :disabled="!ready||!flag(12)||!flag(19)" :class="{on:flag(7)}" @click="command('key','mute')">{{flag(7)?t('解除靜音'):t('靜音')}}</button></h2>
 <label>{{t('轉送增益')}} <span>{{state[6]??profile.gain}}%</span></label>
 <input :aria-label="t('轉送增益')" type="range" :disabled="!ready||!flag(12)||!flag(19)" min="0" max="100" :value="state[6]??profile.gain" @input="slider('gain',6,$event)"></div>
 <div><div class="level" v-for="([title,i]) in [[t('遊戲輸入'),8],[t('轉送寫入'),9],[t('程式回讀'),10]]" :key="i"><span>{{title}}</span><div><div :style="{width:Math.max(0,100+level(i))+'%'}"></div></div><code>{{db(i)}}</code></div></div>
 </div>
 <details v-if="!active" class="labPanel">
 <summary>{{t('Viryune Audio 實驗室')}} <span>{{endpoints.length?t('偵測到 {n} 個測試裝置',{n:endpoints.length}):t('未偵測到專用裝置')}}</span></summary>
 <p v-if="!endpoints.length">{{t('尚未找到帶有 Viryune 標記的播放裝置。此版本不會安裝驅動，可繼續使用現有虛擬通道。')}}</p>
 <template v-else>
 <p>{{t('在此測試不會更改遊戲設定。確認回讀正常後，可在「遊戲音訊」手動選取裝置。')}}</p>
 <div v-for="ep in endpoints" :key="ep.id" class="labRow">
 <div><b>{{ep.name}} · {{say(ep.reason)}}</b><p>{{t('Windows 混音')}}　{{ep.mix}}　／　{{t('48 kHz 雙聲道 PCM16')}}　{{ep.format}}</p>
 <small v-if="endpoints.length>1">{{ep.id}}</small></div>
 <button :disabled="offline||busy||ep.state==='busy'" @click="openTest(ep)">{{t('測試此裝置')}}</button>
 </div>
 </template>
 </details>
 <div class="foot">{{t('在 Discord 分享「Viryune Output」並開啟音訊。')}} {{desktop?(shortcut('toggle')?t('開始／停止')+'　'+shortcut('toggle')+(shortcut('mute')?'　　'+t('靜音')+'　'+shortcut('mute'):''):''):t('關閉面板後仍會輸出，請用「結束程式」離開。')}} <span :class="{problem:meter(11)>0}">{{t('略過封包')}}　{{state[11]??0}}</span></div>
 </div>
</div>
</template>
<style scoped src="./studio.css"></style>
