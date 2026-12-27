import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {detect,lang,say,t} from '../src/i18n.js'
import {ui,messages} from '../src/locale/en.js'

const read=f=>readFileSync(new URL('../'+f,import.meta.url),'utf8').replaceAll('\r\n','\n')
const han=/[\u4e00-\u9fff]/, holes=s=>(s.match(/\{\w+\}/g)??[]).sort().join()
const panel=['src/Studio.vue','src/monitor.js','src/hotkeys.js','src/control.js'].map(f=>[f,read(f).replace(/^\s*\/\/.*$/gm,'')])
const native=['desktop.rs','audio.rs','audio/quiet.rs','audio/lab.rs','audio/experiment.rs','output/panel.rs','output/profiles.rs']
  .map(f=>read('native/src/'+f).split(/\n#\[(?:cfg\(test\)\]\s*mod|test\])/)[0])
const literals=code=>[...code.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map(m=>m[1])

test('every panel text goes through a translation and none is stale',()=>{
  const used=new Set()
  for(const [file,code] of panel){
    const rest=code.replace(/\b(t|zh)\('([^']*)'/g,(_,kind,key)=>{
      if(!han.test(key))return ''
      const text=kind==='zh'?messages[key]:ui[key]??messages[key]
      assert.ok(text,`${file}: no English for ${key}`)
      used.add(key)
      return ''
    }).replace(/'切換為中文'|'中文'/g,'')
    assert.doesNotMatch(rest,han,`${file}: ${rest.split('\n').find(l=>han.test(l))}`)
  }
  assert.deepEqual(Object.keys(ui).filter(k=>!used.has(k)),[])
})
test('English keeps placeholders and contains no Chinese',()=>{
  for(const [zh,en] of [...Object.entries(ui),...Object.entries(messages)]){
    assert.doesNotMatch(en,/[\u3000-\u9fff\uff00-\uffef]/,en)
    assert.equal(holes(en),holes(zh),zh)
  }
})
test('every native message can be shown in English',()=>{
  lang.value='en'
  const output=[...read('native/src/output.rs').matchAll(/(?:Err|fail)\(\s*"([^"]*)"/g)].map(m=>m[1])
  const texts=[...native.flatMap(literals),...output].filter(s=>han.test(s)&&!/音訊\]|無視窗音訊來源/.test(s))
  assert.ok(texts.length>50)
  for(const text of texts)assert.doesNotMatch(say(text.replace(/^\w+\\t/,'')),han,text)
  assert.equal(say('轉送暫停，僅重試原裝置。若狀態不明，請停止輸出後重新確認。無法將裝置靜音，未轉送 (0x80004005)'),
    'Relay paused, retrying the same device only. If this persists, stop the output and check the device. Could not mute the device, nothing was relayed (0x80004005)')
  assert.equal(say('直播靜音：已被其他程式使用，保留原設定。'),'Mute stream audio: Already used by another app. The previous shortcut was kept.')
  lang.value='zh'
  assert.equal(say('已被其他程式使用'),'已被其他程式使用')
})
test('language detection and placeholders',()=>{
  assert.deepEqual(['zh-TW','zh','en-US','ja',undefined].map(detect),['zh','zh','en','en','en'])
  assert.equal(t('等待 {name}',{name:'A$&'}),'等待 A$&')
})
