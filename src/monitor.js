import {t} from './i18n.js'
export function resources(row,previous,now){
  const [seconds,bytes,cores]=row.split('\t').map(Number)
  if(!(seconds>=0&&bytes>0&&cores>=1)) throw Error('Invalid resource sample')
  const elapsed=now-previous?.now
  const cpu=elapsed>0 && seconds>=previous.seconds
    ?Math.min(100,(seconds-previous.seconds)*100000/(cores*elapsed)).toFixed(1)+'%'
    :'—'
  return {seconds,now,cpu,ram:Math.round(bytes/1048576)+' MiB'}
}

export function audioState(route,flags){
  if(route==='off')return t('已關閉')
  if(!flags.live)return route==='meter'?t('僅監看'):t('等待輸出')
  if(flags.error)return t('音訊異常')
  if(!flags.ready)return t('連線中')
  if(route==='meter')return t('僅監看')
  if(!flags.relay)return t('未轉送')
  return flags.muted?t('已靜音'):t('轉送中')
}

export function audioReport(data){
  const [outcome,left,right,cross,blocks,noise]=data.split('\t')
  const reasons=[]
  if(blocks!=='120')reasons.push(t('測試音未完整寫入，請確認裝置仍連線。'))
  if(left<10||right<10)reasons.push(t('每側至少需要 10 個有效區塊，請檢查音量及靜音設定。'))
  if(cross>0)reasons.push(t('偵測到串音，請檢查左右聲道和混音器路由。'))
  if(noise>2)reasons.push(t('超過 2 個區塊在預定時間外收到訊號，請確認通道閒置後重測。'))
  return {
    passed:outcome==='pass',
    detail:t('左 {left}、右 {right} 個有效區塊，串音 {cross} 個，時窗外訊號 {noise} 個，寫入 {blocks}/120。',{left,right,cross,noise:noise??'—',blocks}),
    reason:reasons.join('')||(outcome==='pass'?'':t('請更新來源後重新測試。'))
  }
}

export function labEndpoints(rows){
  const devices=new Map(rows.filter(r=>r[0]==='device').map(r=>[r[1],r]))
  const formats={exact:t('支援原格式'),closest:t('需格式轉換'),unknown:t('尚未確認')}
  return rows.filter(r=>r[0]==='audio-lab'&&devices.has(r[1])).map(([,id,hz,channels,shared])=>{
    const [, ,name,state,reason]=devices.get(id)
    return {id,name,state,reason,mix:Number(hz)&&Number(channels)?t('{rate} kHz · {n} 聲道',{rate:Number(hz)/1000,n:channels}):t('混音格式未知'),
       format:formats[shared]??formats.unknown}
  })
}
