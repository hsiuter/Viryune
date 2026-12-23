import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comboFrom,decodeDesktop} from '../src/hotkeys.js'
const press=(code,...mods)=>comboFrom({code,...Object.fromEntries(mods.map(m=>[m+'Key',true]))})
test('key presses become layout independent combinations in a fixed order',()=>{
  assert.equal(press('F9','alt','ctrl'),'Ctrl+Alt+F9')
  assert.equal(press('KeyK','meta','shift'),'Shift+Win+K')
  assert.equal(press('Digit5','ctrl'),'Ctrl+5')
  assert.equal(press('ControlLeft','ctrl'),null)
  assert.equal(press('Space','ctrl'),null)
})
test('desktop settings keep conflicts next to their key',()=>{
  const s=decodeDesktop('close\task\nnote\t\nkey\ttoggle\tCtrl+Alt+F9\t已被其他程式使用\nkey\tmute\t\t')
  assert.equal(s.close,'ask')
  assert.equal(decodeDesktop('guided\tfalse').guided,false)
  assert.deepEqual(s.keys,[{id:'toggle',combo:'Ctrl+Alt+F9',error:'已被其他程式使用'},{id:'mute',combo:'',error:''}])
})
