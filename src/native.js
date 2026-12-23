import { reactive } from 'vue'
import { parseFrame } from './packet.js'

export function useNative(sources, names) {
  const invoke = window.__TAURI__?.core.invoke
  const n = reactive({
    desktop: !!invoke, senders: [], sender: '', spout: false, videoError: '',
    games: [], outputs: [], pid: 0, endpoint: '', gain: 80, audio: false,
    ready: false, peak: 0, dropped: 0, audioError: ''
  })
  let videoEpoch = 0, audioEpoch = 0, videoTimer, audioTimer

  async function refresh() {
    if (!invoke) return
    const [senders, games, outputs] = await Promise.allSettled(
      ['list_senders','game_windows','output_devices'].map(cmd => invoke(cmd)))
    if (senders.status === 'fulfilled') {
      n.senders = senders.value
      if (!n.sender) n.sender = n.senders.find(name => /vtube/i.test(name)) || n.senders[0] || ''
    } else n.videoError = String(senders.reason)
    if (games.status === 'fulfilled') n.games = games.value
    else n.audioError = String(games.reason)
    if (outputs.status === 'fulfilled') n.outputs = outputs.value
    else n.audioError = String(outputs.reason)
    if (!n.audio) {
      if (!n.games.some(([id]) => id === n.pid)) n.pid = 0
      if (!n.outputs.some(([id]) => id === n.endpoint)) n.endpoint = ''
    }
  }
  function stopSpout() {
    if (!n.spout) return
    videoEpoch++
    clearTimeout(videoTimer)
    n.spout = false
    delete sources.avatar
    names.avatar = ''
    invoke('stop_spout').catch(e => { n.videoError = String(e) })
  }
  function startSpout() {
    const epoch = ++videoEpoch
    n.videoError = ''
    n.spout = true
    names.avatar = 'Spout · ' + n.sender
    async function read(connect) {
      const start = performance.now()
      try {
        const data = await invoke('spout_frame', { sender:n.sender, connect })
        if (epoch !== videoEpoch) return
        if (data.byteLength !== 0) sources.avatar = parseFrame(data)
        videoTimer = setTimeout(() => read(false), Math.max(0, 33 - (performance.now()-start)))
      } catch (e) {
        if (epoch !== videoEpoch) return
        stopSpout()
        n.videoError = 'Spout 連線失敗，請確認來源名稱與顯示卡。' + e
      }
    }
    read(true)
  }
  function stopAudio() {
    if (!n.audio) return
    audioEpoch++
    clearTimeout(audioTimer)
    n.audio = n.ready = false
    n.peak = n.dropped = 0
    invoke('stop_audio').catch(e => { n.audioError = String(e) })
  }
  async function startAudio() {
    const epoch = ++audioEpoch
    n.audioError = ''
    n.audio = true
    function failed(e) {
      if (epoch !== audioEpoch) return
      stopAudio()
      n.audioError = String(e)
    }
    async function poll() {
      try {
        const status = await invoke('audio_status',{ gain:n.gain })
        if (epoch !== audioEpoch) return
        ;[n.ready,n.peak,n.dropped] = status
        audioTimer = setTimeout(poll,100)
      } catch(e) { failed(e) }
    }
    try {
      await invoke('start_audio',{ pid:n.pid, endpoint:n.endpoint, gain:n.gain })
      if (epoch === audioEpoch) poll()
    } catch(e) { failed(e) }
  }
  return { n, refresh, startSpout, stopSpout, startAudio, stopAudio }
}
