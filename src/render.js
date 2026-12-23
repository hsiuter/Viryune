import { fit } from './layout.js'

export function compositor(canvas) {
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false })
  if (!gl) throw Error('請開啟硬體加速並確認 WebGL 可用。')
  const program = gl.createProgram()
  function shader(type, source) {
    const s = gl.createShader(type)
    gl.shaderSource(s, source)
    gl.compileShader(s)
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s))
    gl.attachShader(program, s)
    gl.deleteShader(s)
  }
  shader(gl.VERTEX_SHADER, `
    attribute vec2 p;
    varying vec2 uv;
    uniform bool mirror;
    uniform bool flipY;
    void main(){
      uv = vec2(mirror ? -p.x : p.x, -p.y) * 0.5 + 0.5;
      if (flipY) uv.y = 1. - uv.y;
      gl_Position = vec4(p,0.,1.);
    }`)
  shader(gl.FRAGMENT_SHADER, `
    precision mediump float;
    varying vec2 uv;
    uniform sampler2D frame;
    uniform float threshold;
    uniform bool bgra;
    void main(){
      vec4 sampleColor = texture2D(frame, uv);
      vec3 c = bgra ? sampleColor.bgr : sampleColor.rgb;
      float a = sampleColor.a;
      if (threshold >= 0.) {
        float excess = c.g - max(c.r,c.b);
        a = 1. - smoothstep(threshold, threshold + 0.10, excess);
        c.g -= max(0., excess) * (1. - a);
      }
      gl_FragColor = vec4(c,a);
    }`)
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program))
  gl.useProgram(program)
  const buffer = gl.createBuffer()
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1,1,-1,-1,1,1,1]), gl.STATIC_DRAW)
  const p = gl.getAttribLocation(program, 'p')
  gl.enableVertexAttribArray(p)
  gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0)
  const threshold = gl.getUniformLocation(program, 'threshold')
  const mirror = gl.getUniformLocation(program, 'mirror')
  const flipY = gl.getUniformLocation(program, 'flipY')
  const bgra = gl.getUniformLocation(program, 'bgra')
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA)
  const texture = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
    gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE)

  const w = canvas.width, h = canvas.height
  function layer(video, opts) {
    if (!video || video.readyState < 2 || !video.videoWidth) return
    const box = fit(w, h, video.videoWidth / video.videoHeight, opts?.size, opts?.x, opts?.y)
    gl.viewport(box.left, h - box.top - box.height, box.width, box.height)
    gl.uniform1f(threshold, !video.pixels && opts?.key ? opts.threshold : -1)
    gl.uniform1i(mirror, opts?.mirror ? 1 : 0)
    gl.uniform1i(flipY, video.pixels && opts?.flipY ? 1 : 0)
    gl.uniform1i(bgra, video.bgra ? 1 : 0)
    gl.blendFunc(video.pixels && opts?.premultiplied ? gl.ONE : gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA)
    if (video.pixels) {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, video.videoWidth, video.videoHeight, 0,
        gl.RGBA, gl.UNSIGNED_BYTE, video.pixels)
    } else {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, video)
    }
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
    return box
  }
  return (game, avatar, opts) => {
    gl.clear(gl.COLOR_BUFFER_BIT)
    layer(game)
    return layer(avatar, opts)
  }
}
