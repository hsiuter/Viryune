export function parseFrame(buffer) {
  if (!(buffer instanceof ArrayBuffer) || buffer.byteLength < 12) throw Error('Spout 封包不完整')
  const view = new DataView(buffer)
  const videoWidth = view.getUint32(0, true)
  const videoHeight = view.getUint32(4, true)
  const format = view.getUint32(8, true)
  if (!videoWidth || !videoHeight || format > 1 ||
      buffer.byteLength !== 12 + videoWidth * videoHeight * 4) throw Error('Spout 尺寸或格式錯誤')
  return { videoWidth, videoHeight, bgra: !!format, pixels: new Uint8Array(buffer,12) }
}
