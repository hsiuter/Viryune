import test from 'node:test'
import assert from 'node:assert/strict'
import { fit, position } from '../src/layout.js'

test('center a 4:3 game without stretching', () => {
  assert.deepEqual(fit(1280,720,4/3), {width:960,height:720,left:160,top:0})
})
test('anchor portrait avatar to bottom right after resizing', () => {
  assert.deepEqual(fit(1280,720,.5,.5,1,1), {width:180,height:360,left:1100,top:360})
})
test('drag stays inside output even at full width', () => {
  assert.equal(position(.5,90,100),1)
  assert.equal(position(.5,-90,100),0)
  assert.equal(position(.5,3,0),.5)
})
