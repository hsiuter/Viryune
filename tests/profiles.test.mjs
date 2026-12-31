import {test} from 'node:test'
import assert from 'node:assert/strict'
import {decodeProfile,initialRoute,routeDevice} from '../src/profiles.js'
test('new game never inherits the preceding audio route',()=>{
  assert.equal(decodeProfile('new').endpoint,'off')
  assert.equal(decodeProfile('temporary').temporary,true)
})
test('restore audio, anchor, visibility and orientation including zero gain',()=>{
  const config=decodeProfile(['saved','','route-id',0,0,610,45,true,false,true,true].join('\t'))
  assert.deepEqual(config,{saved:true,temporary:false,sender:'',endpoint:'route-id',height:720,fps:30,gain:0,x:0,y:610,scale:45,follow:true,chroma:'',strength:30,flags:{2:true,3:true,4:false,7:true}})
})

test('restore window following and the removed background color',()=>{
  const p=decodeProfile(['saved','','off',80,0,0,62,false,false,false,false,720,30,false,'#00ff00',55].join('\t'))
  assert.deepEqual([p.follow,p.chroma,p.strength],[false,'#00ff00',55])
})

test('new games use a mutable spare output, saved choices are never replaced',()=>{
  const fresh=decodeProfile('new'), saved=decodeProfile('saved\t\toff')
  assert.equal(initialRoute(fresh,false,'realtek'),'auto')
  assert.equal(initialRoute(fresh,false,''),'off')
  assert.equal(initialRoute(fresh,true,'realtek'),'off')
  assert.equal(initialRoute(saved,false,'realtek'),'off')
})
test('auto resolves only to the device chosen by the native side',()=>{
  const devices=[['device','a'],['device','b']]
  assert.equal(routeDevice(devices,'auto','b')[1],'b')
  assert.equal(routeDevice(devices,'a','b')[1],'a')
  assert.equal(routeDevice(devices,'auto',''),undefined)
  assert.equal(routeDevice(devices,'off','b'),undefined)
})

test('decode every supported output mode',()=>{
  for(const height of [720,1080,1440])for(const fps of [30,60]){
    const p=decodeProfile(['saved','','off',80,0,0,62,false,true,false,false,height,fps].join('\t'))
    assert.deepEqual([p.height,p.fps,p.flags[4]],[height,fps,true])
  }
})
