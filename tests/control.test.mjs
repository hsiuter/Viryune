import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createControl} from '../src/control.js'

test('desktop sends profile and output commands via Tauri without HTTP',async()=>{
 const calls=[]
 const invoke=async(name,args)=>{calls.push([name,args.message]);return 'ok'}
 const request=createControl({core:{invoke}},'',()=>assert.fail('unexpected HTTP'))
 assert.equal(await request('profile','avatar'),'ok')
 await request('start','avatar','VTubeStudioSpout','off',0,'no',1080,60)
 await request('resources')
 assert.deepEqual(calls,[
   ['control','profile\navatar'],
   ['control','start\navatar\nVTubeStudioSpout\noff\n0\nno\n1080\n60'],
   ['control','resources']
 ])
})
test('loopback authenticates requests and propagates native errors',async()=>{
 const request=createControl(null,'#studio=test-key',async(url,options)=>{
   assert.equal(url,'/control')
   assert.equal(options.headers['X-Viryune-Key'],'test-key')
   assert.equal(options.body,'list')
   return {ok:false,text:async()=>'offline'}
 })
 await assert.rejects(request('list'),/offline/)
})
