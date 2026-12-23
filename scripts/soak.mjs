// Starts Viryune and records memory, handles, frame rate and skipped audio while you stream.
// Usage: node scripts/soak.mjs [path to viryune-studio.exe]    Interval in seconds: SOAK_INTERVAL
// The log stays on this computer and never contains window or game names.
import {spawn} from 'node:child_process'
import {appendFileSync,existsSync,mkdirSync,writeFileSync} from 'node:fs'
import {createServer} from 'node:net'
import {join,resolve} from 'node:path'
import {createInterface} from 'node:readline'

const root=resolve(import.meta.dirname,'..'), every=Math.max(1,Number(process.env.SOAK_INTERVAL)||10)*1000
const exe=process.argv[2]??[join(process.env.LOCALAPPDATA,'Viryune Studio/viryune-studio.exe'),join(root,'src-tauri/target/pkg/release/viryune-studio.exe')].find(existsSync)
if(!exe||!existsSync(exe)){console.error('找不到 viryune-studio.exe，請先安裝 Viryune。');process.exit(1)}
const wait=ms=>new Promise(r=>setTimeout(r,ms))
const port=await new Promise(r=>{const s=createServer().listen(0,'127.0.0.1',()=>{const {port}=s.address();s.close(()=>r(port))})})
const app=spawn(exe,[],{detached:true,stdio:'ignore',env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${port}`}})
let closed=false
app.on('exit',()=>closed=true)
let page
for(let i=0;i<75&&!page&&!closed;i++){await wait(200);try{page=(await(await fetch(`http://127.0.0.1:${port}/json`)).json()).find(p=>p.type==='page')}catch{}}
if(!page){console.error(closed?'Viryune 已經在執行，請先從系統匣結束它，再重新執行這個工具。':'無法連接 Viryune 面板。');process.exit(1)}
const socket=new WebSocket(page.webSocketDebuggerUrl)
await new Promise((ok,no)=>{socket.onopen=ok;socket.onerror=no})
let next=0
const pending=new Map()
socket.onmessage=m=>{const d=JSON.parse(m.data);pending.get(d.id)?.(d.result?.result?.value);pending.delete(d.id)}
const ask=message=>new Promise(done=>{
  const id=++next;pending.set(id,done);setTimeout(()=>{if(pending.delete(id))done(undefined)},4000)
  socket.send(JSON.stringify({id,method:'Runtime.evaluate',params:{awaitPromise:true,returnByValue:true,expression:`window.__TAURI__?.core.invoke('control',{message:${JSON.stringify(message)}})`}}))
})

// Private memory shows leaks better than the working set, which Windows trims by itself.
let memory=[0,0]
const probe=spawn('powershell',['-NoProfile','-Command',`while($p=Get-Process -Id ${app.pid} -ErrorAction SilentlyContinue){"$($p.PrivateMemorySize64) $($p.HandleCount)";Start-Sleep -Milliseconds ${every}}`],{stdio:['ignore','pipe','ignore']})
createInterface({input:probe.stdout}).on('line',l=>memory=l.split(' ').map(Number))

const out=join(root,'soak-logs');mkdirSync(out,{recursive:true})
const name=join(out,new Date().toISOString().slice(0,19).replaceAll(':','-')), rows=[]
writeFileSync(name+'.csv','\ufeffminutes,state,memory_mb,handles,cpu_percent,fps,target_fps,skipped_packets,relay,audio_error\n')
console.log(`開始記錄。請照常選擇遊戲、開始輸出並在 Discord 分享。\n結束時關閉 Viryune，或在這裡按 Ctrl+C（Viryune 會繼續執行）。\n紀錄：${name}.csv`)
const start=Date.now()
let last,done=false
function finish(){
  if(done)return
  done=true;probe.kill()
  const live=rows.filter(r=>r.state==='live'), lines=[]
  if(live.length<2)lines.push('輸出時間太短，沒有足夠的資料。')
  else{
    // Skipped packets restart from zero with each new output session.
    const skipped=live.reduce((n,r,i)=>n+(i&&r.skipped>=live[i-1].skipped?r.skipped-live[i-1].skipped:r.skipped),0)
    const hours=live.length*every/3600000, warm=live.filter(r=>r.minutes>=live[0].minutes+5), base=warm.length>=12?warm:live
    const mean=(list,k)=>list.reduce((n,r)=>n+r[k],0)/list.length, part=Math.max(1,Math.floor(base.length/6))
    const first=base.slice(0,part), end=base.slice(-part), fps=live.map(r=>r.fps).sort((a,b)=>a-b)
    lines.push(`輸出時間：${(hours*60).toFixed(1)} 分鐘${hours<2?'（目標至少 120 分鐘）':''}`,
      `記憶體：開始 ${mean(first,'memory').toFixed(0)} MB → 結束 ${mean(end,'memory').toFixed(0)} MB，最高 ${Math.max(...live.map(r=>r.memory)).toFixed(0)} MB`,
      `系統資源代碼：開始 ${mean(first,'handles').toFixed(0)} → 結束 ${mean(end,'handles').toFixed(0)}`,
      `幀率：中位數 ${fps[fps.length>>1]}，最低 5% 為 ${fps[Math.floor(fps.length*.05)]}（目標 ${live.at(-1).target}）`,
      `略過的聲音封包：${skipped}`,`音訊錯誤的取樣次數：${live.filter(r=>r.error).length}`)
  }
  writeFileSync(name+'.txt','\ufeff'+lines.join('\r\n')+'\r\n')
  console.log('\n'+lines.join('\n')+`\n\n摘要：${name}.txt`)
  process.exit(0)
}
process.on('SIGINT',finish)
app.unref()
let shown=0
while(!closed&&socket.readyState===1){
  const [status,usage]=await Promise.all([ask('status'),ask('resources')])
  if(status!==undefined&&memory[0]){
    const s=status.split('\t'), [cpu,,cores]=(usage??'').split('\t').map(Number), now=Date.now()
    const row={minutes:(now-start)/60000,state:s[0],memory:memory[0]/1048576,handles:memory[1],cpu:last?(cpu-last.cpu)*100000/(cores*(now-last.now)):0,
      fps:Number(s[23]??0),target:Number(s[22]??0),skipped:Number(s[11]??0),relay:s[19]==='true',error:s[13]??''}
    last={cpu,now};rows.push(row)
    appendFileSync(name+'.csv',[row.minutes.toFixed(2),row.state,row.memory.toFixed(1),row.handles,row.cpu.toFixed(1),row.fps,row.target,row.skipped,row.relay,`"${row.error.replaceAll('"','""')}"`].join()+'\n')
    if(now-shown>=60000){shown=now;console.log(`${row.minutes.toFixed(0)} 分　${row.state==='live'?'輸出中':'待機'}　記憶體 ${row.memory.toFixed(0)} MB　幀率 ${row.fps}　略過 ${row.skipped}`)}
  }
  for(let t=0;t<every&&!closed;t+=200)await wait(200)
}
finish()
