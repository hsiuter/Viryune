import {test} from 'node:test'
import assert from 'node:assert/strict'
import {resources,audioState} from '../src/monitor.js'

test('process CPU is normalized to available cores and actual sample interval',()=>{
 const first=resources('1\t10485760\t8',null,0)
 assert.equal(first.cpu,'—')
 assert.equal(first.ram,'10 MiB')
 assert.equal(resources('3\t10485760\t8',first,2000).cpu,'12.5%')
 assert.equal(resources('0\t10485760\t8',first,2000).cpu,'—')
 assert.throws(()=>resources('invalid',null,0))
})
test('audio monitor distinguishes capture, relay, muted and device failures',()=>{
 const flags={live:true,ready:true,relay:true}
 assert.equal(audioState('off',flags),'已關閉')
 assert.equal(audioState('meter',flags),'僅監看')
 assert.equal(audioState('device',flags),'轉送中')
 assert.equal(audioState('device',{...flags,muted:true}),'已靜音')
 assert.equal(audioState('device',{...flags,error:true}),'音訊異常')
 assert.equal(audioState('device',{...flags,ready:false}),'連線中')
})

import {audioReport} from '../src/monitor.js'
test('report shows timing failures even with good channel counts',()=>{
 const ok=audioReport('pass\t26\t26\t0\t120\t0')
 assert.equal(ok.passed,true)
 assert.equal(ok.reason,'')
 const bad=audioReport('check\t26\t26\t0\t120\t4')
 assert.equal(bad.passed,false)
 assert.match(bad.detail,/時窗外訊號 4/)
 assert.match(bad.reason,/預定時間外/)
})

import {labEndpoints} from '../src/monitor.js'
test('lab discovery uses exact endpoint IDs and ignores friendly name collisions',()=>{
 const fake=['device','old','Viryune Audio','free','idle']
 const real=['device','new','Renamed','busy','default']
 const marker=['audio-lab','new','48000','2','exact']
 assert.deepEqual(labEndpoints([fake,marker]),[])
 const [endpoint]=labEndpoints([marker,fake,real])
 assert.equal(endpoint.id,'new')
 assert.equal(endpoint.state,'busy')
 assert.equal(endpoint.mix,'48 kHz · 2 聲道')
 assert.equal(endpoint.format,'支援原格式')
 assert.equal(labEndpoints([real,[...marker.slice(0,2),'0','0','unknown']])[0].format,'尚未確認')
})
