import { parseFrame } from '../src/packet.js'
import test from 'node:test'
import assert from 'node:assert/strict'
test('decode native texture including partial alpha',()=>{
  const bytes = new Uint8Array([1,0,0,0,1,0,0,0,1,0,0,0,30,20,10,128])
  const frame = parseFrame(bytes.buffer)
  assert.equal(frame.bgra,true)
  assert.deepEqual([...frame.pixels],[30,20,10,128])
  assert.throws(()=>parseFrame(bytes.slice(0,15).buffer))
  assert.throws(()=>parseFrame(new ArrayBuffer(0)))
})
