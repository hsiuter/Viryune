<script setup>
import { ref, reactive, onMounted, onBeforeUnmount, watch } from 'vue'
import { compositor } from './render.js'
import { position } from './layout.js'
import { useNative } from './native.js'

const canvas = ref(null), clean = ref(false), error = ref(''), pending = ref(false)
const status = ref('瀏覽器模式')
const names = reactive({ game: '', avatar: '' })
const labels = { game: '遊戲視窗', avatar: 'VTube Studio' }
const sources = {}
const { n, refresh, startSpout, stopSpout, startAudio, stopAudio } = useNative(sources, names)
const defaults = { size: .45, x: 1, y: 1, key: true, threshold: .18, mirror: false, flipY: false, premultiplied: false }
const opts = reactive({ ...defaults })
try {
  const saved = JSON.parse(localStorage.getItem('viryune.layout') ?? localStorage.getItem('vskin.layout'))
  for (const k in defaults) {
    if (typeof saved?.[k] === typeof defaults[k] && (typeof saved[k] === 'boolean' ||
        (saved[k] >= 0 && saved[k] <= 1))) opts[k] = saved[k]
  }
} catch {}
watch(opts, () => {
  try { localStorage.setItem('viryune.layout', JSON.stringify(opts)) } catch {}
})

let frame, box, drag, draw
function stop(id) {
  if (id === 'avatar' && n.spout) return stopSpout()
  if (id === 'game' && sources.game) stopAudio()
  const video = sources[id]
  delete sources[id]
  video?.srcObject?.getTracks().forEach(track => track.stop())
  if (video) video.srcObject = null
  names[id] = ''
}
function closeAll() {
  stopAudio()
  stop('game')
  stop('avatar')
  clean.value = false
}
async function select(id) {
  error.value = ''
  if (!navigator.mediaDevices?.getDisplayMedia) {
    error.value = '這個環境未提供畫面擷取，請改用 Edge 或 Chrome 開啟預覽版。'
    return
  }
  pending.value = true
  let stream
  try {
    stream = await navigator.mediaDevices.getDisplayMedia({
      video: { frameRate: { ideal: 30, max: 30 }, displaySurface: 'window' },
      audio: false, selfBrowserSurface: 'exclude', monitorTypeSurfaces: 'exclude'
    })
    const track = stream.getVideoTracks()[0]
    if (track.getSettings().displaySurface === 'monitor') throw Error('請選擇單一視窗，以免分享整個桌面。')
    const video = document.createElement('video')
    video.muted = true
    video.playsInline = true
    video.srcObject = stream
    await video.play()
    if (track.readyState === 'ended') throw Error('來源已結束')
    stop(id)
    sources[id] = video
    names[id] = track.label || '已連接'
    track.onended = () => { if (sources[id] === video) stop(id) }
  } catch (e) {
    stream?.getTracks().forEach(t => t.stop())
    error.value = e.name === 'NotAllowedError' ? '已取消選取或未授予擷取權限。' : e.message
  } finally {
    pending.value = false
  }
}
function begin(e) {
  if (!box || clean.value || !sources.avatar) return
  const r = canvas.value.getBoundingClientRect()
  const scale = 1280 / r.width
  const x = (e.clientX - r.left) * scale, y = (e.clientY - r.top) * scale
  if (x < box.left || x > box.left + box.width || y < box.top || y > box.top + box.height) return
  canvas.value.setPointerCapture(e.pointerId)
  drag = { x: e.clientX, y: e.clientY, start: {...opts}, scale }
}
function move(e) {
  if (!drag || !box) return
  opts.x = position(drag.start.x, (e.clientX - drag.x) * drag.scale, 1280 - box.width)
  opts.y = position(drag.start.y, (e.clientY - drag.y) * drag.scale, 720 - box.height)
}
function keydown(e) {
  if (e.key === 'Escape') clean.value = false
}
onMounted(async () => {
  window.addEventListener('keydown', keydown)
  window.addEventListener('pagehide', closeAll)
  try {
    draw = compositor(canvas.value)
    let last = -100
    function loop(t) {
      if (t - last >= 32) {
        box = draw(sources.game, sources.avatar, opts)
        last = t
      }
      frame = requestAnimationFrame(loop)
    }
    loop(0)
  } catch (e) { error.value = e.message }
  if (window.__TAURI__) {
    refresh()
    try {
      status.value = await window.__TAURI__.core.invoke('vtube_running') ? '已偵測到 VTube Studio' : '未偵測到 VTube Studio'
    } catch { status.value = '無法偵測 VTube Studio' }
  }
})
onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  window.removeEventListener('keydown', keydown)
  window.removeEventListener('pagehide', closeAll)
  closeAll()
})
</script>

<template>
  <main :class="{ clean }">
    <header v-show="!clean">
      <strong><i>V</i> Viryune Studio</strong>
      <small>{{ status }}　 /　僅擷取畫面</small>
      <button class="primary" :disabled="!names.game || pending" @click="clean=true">進入純畫面模式　↗</button>
    </header>
    <section>
      <div class="stage">
        <canvas width="1280" height="720" ref="canvas" :class="{ movable: names.avatar }"
          @pointerdown="begin" @pointermove="move" @lostpointercapture="drag=null"
          @dblclick="clean=false"></canvas>
        <div class="empty" v-if="!names.game && !names.avatar && !clean">
          <svg width="50" height="50" viewBox="0 0 48 48" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="7" width="42" height="29" rx="5"/><path d="M16 42h16M24 36v6M24 15v13M17.5 21.5h13"/></svg>
          <h2>選擇要分享的遊戲</h2>
          <p>先選遊戲視窗，再加入 VTube Studio。</p>
          <button class="primary" :disabled="pending" @click="select('game')">＋ 選擇遊戲視窗</button>
        </div>
      </div>
      <footer v-show="!clean"><span>1280 × 720　 /　16:9</span>拖曳角色調整位置</footer>
    </section>
    <aside v-show="!clean">
      <h3>畫面來源 <button v-if="n.desktop" @click="refresh">重新整理</button></h3>
      <p v-if="!n.desktop">Spout2 及遊戲音訊需使用 Windows 桌面版。</p>
      <div class="source" v-for="(label,id) in labels" :key="id">
        <button :disabled="pending" @click="select(id)">
          <b :class="{active:names[id]}">{{ names[id] ? '●' : '＋' }}</b> {{ label }}
          <small :title="names[id]">{{ names[id] || '點擊選取視窗' }}</small>
        </button>
        <button v-if="names[id]" @click="stop(id)" :aria-label="'移除'+label">×</button>
      </div>
      <p v-if="error" role="alert">{{ error }}</p>
      <template v-if="n.desktop">
        <label for="sender">Spout2 透明來源</label>
        <input id="sender" list="senders" v-model.trim="n.sender" :disabled="n.spout" placeholder="選擇或輸入發送端名稱">
        <datalist id="senders"><option v-for="s in n.senders" :key="s" :value="s"></option></datalist>
        <button class="stop" :disabled="!n.sender || pending" @click="n.spout ? stopSpout() : (stop('avatar'), startSpout())">
          {{ n.spout ? '中斷 Spout2' : '使用 Spout2 取代角色視窗' }}
        </button>
        <p v-if="n.videoError" role="alert">{{ n.videoError }}</p>
        <hr>
        <h3>獨立遊戲音訊</h3>
        <select aria-label="遊戲程序" v-model="n.pid" :disabled="n.audio">
          <option :value="0">選擇遊戲程序</option>
          <option v-for="[id,title] in n.games" :key="id" :value="id">{{ id }} · {{ title }}</option>
        </select>
        <select aria-label="轉送裝置" v-model="n.endpoint" :disabled="n.audio">
          <option value="">只看音量，不轉送</option>
          <option v-for="[id,title] in n.outputs" :key="id" :value="id">{{ title }}</option>
        </select>
        <p v-if="n.endpoint">請選獨立輸出。選到遊戲使用中的耳機會聽見兩次。</p>
        <label v-if="n.endpoint">轉送音量 <output>{{ n.gain }}%</output></label>
        <input v-if="n.endpoint" type="range" aria-label="轉送音量" min="0" max="100" v-model.number="n.gain">
        <button class="stop" :disabled="!n.pid" @click="n.audio ? stopAudio() : startAudio()">
          {{ n.audio ? '停止音訊' : n.endpoint ? '開始轉送音訊' : '測試遊戲音量' }}
        </button>
        <template v-if="n.audio">
          <label>{{ n.ready ? '輸入峰值' : '連接中…' }}
            <output>{{ n.peak ? (20*Math.log10(n.peak/32768)).toFixed(1) : '−∞' }} dBFS</output>
          </label>
          <meter min="0" max="32768" :value="n.peak"></meter>
          <small v-if="n.dropped">已略過 {{ n.dropped }} 個音訊封包</small>
        </template>
        <p v-if="n.audioError" role="alert">{{ n.audioError }}</p>
      </template>
      <hr>
      <h3>角色設定 <button @click="Object.assign(opts,defaults)">重設</button></h3>
      <label>角色圖層大小 <output>{{ Math.round(opts.size*100) }}%</output></label>
      <input aria-label="角色圖層大小" type="range" min=".1" max="1" step=".01" v-model.number="opts.size">
      <label>水平翻轉 <input type="checkbox" v-model="opts.mirror"></label>
      <template v-if="n.spout">
        <label>上下翻轉 <input type="checkbox" v-model="opts.flipY"></label>
        <label>預乘 Alpha <input type="checkbox" v-model="opts.premultiplied"></label>
      </template>
      <label v-else>綠幕去背 <input type="checkbox" v-model="opts.key"></label>
      <template v-if="!n.spout && opts.key">
        <label>綠色門檻 <output>{{ Math.round(opts.threshold*100) }}%</output></label>
        <input aria-label="綠色門檻" type="range" min="0" max=".9" step=".01" v-model.number="opts.threshold">
        <p>請先將 VTube Studio 背景設為純綠色，並隱藏操作介面。</p>
      </template>
      <hr>
      <p>進入純畫面模式後，在 Discord 分享此視窗。停止分享後按 Esc 或雙擊畫面即可返回。</p>
      <button class="stop" :disabled="pending || (!names.game && !names.avatar && !n.audio)" @click="closeAll">停止擷取</button>
    </aside>
  </main>
</template>
