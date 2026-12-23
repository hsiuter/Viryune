// Run after npm run studio:build. No capture or audio is started.
import {spawn} from 'node:child_process'
import {mkdtempSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import assert from 'node:assert/strict'
const isolated=mkdtempSync(join(tmpdir(),'viryune-smoke-'))
const proc=spawn('native/target/release/viryune-studio.exe',['--no-browser'],{windowsHide:true,env:{...process.env,LOCALAPPDATA:isolated}})
let log=''
try{
 const url=await new Promise((resolve,reject)=>{
   const timeout=setTimeout(()=>reject(Error('launch timeout')),5000)
   proc.on('error',reject)
   proc.stdout.on('data',d=>{
     log+=d
     const match=log.match(/http:\/\/127\.0\.0\.1:\d+\/#studio=[a-f0-9]{32}/)
     if(match){clearTimeout(timeout);resolve(new URL(match[0]))}
   })
 })
 const page=await(await fetch(url)).text()
 assert.match(page,/直播來源/)
 new Function(page.split('<script type="module">')[1].split('</script>')[0])
 const call=(body,key=url.hash.slice(8),origin=url.origin)=>fetch(url.origin+'/control',{method:'POST',body,headers:{'X-Viryune-Key':key,Origin:origin}})
 assert.equal((await call('list','bad')).status,403)
 assert.equal((await call('list',undefined,'https://invalid.example')).status,403)
 const send=async cmd=>{const reply=await call(cmd);assert.equal(reply.status,200);return reply.text()}
 assert.equal(await send('status'),'idle')
 assert.equal(await send('profile\navatar'),'new')
 const catalog=await send('list')
 assert.match(catalog,/window\t/)
 console.log('Sources',catalog.split('\n').length)
 assert.equal((await call('start\n0:0\n\noff\n80\nno')).status,400)
 assert.equal(await send('start\navatar\nViryuneTestNoSender\noff\n80\nno\n1080\n60'),'starting')
 for(let i=0;i<40;i++){
   if((await send('status')).startsWith('live'))break
   await new Promise(resolve=>setTimeout(resolve,50))
 }
 assert.match(await send('status'),/^live/)
 await send('position\n800\n400')
 await send('key\nflip')
 await new Promise(resolve=>setTimeout(resolve,200))
 const fields=(await send('status')).split('\t')
 assert.deepEqual(fields.slice(14,16),['800','400'])
 assert.deepEqual(fields.slice(21,23),['1080','60'])
 assert.equal(fields[4],'true')
 await send('stop')
 await new Promise(resolve=>setTimeout(resolve,250))
 assert.equal(await send('status'),'idle')
 assert.match(await send('profile\navatar'),/^saved\tViryuneTestNoSender\toff\t80\t800\t400/)
 await send('reset\navatar')
 assert.equal(await send('profile\navatar'),'new')
 assert.equal(await send('quit'),'bye')
 console.log('Studio control smoke test passed')
}finally{proc.kill()}
