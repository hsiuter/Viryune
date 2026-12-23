export const clamp = (v, max = 1) => Math.max(0, Math.min(max, v))

// Coordinates use a top-left origin in output pixels.
export function fit(w, h, ratio, size = 1, x = .5, y = .5) {
  const height = Math.min(h, w / ratio) * size
  const width = height * ratio
  return { width, height, left: (w - width) * clamp(x), top: (h - height) * clamp(y) }
}

export const position = (start, delta, space) =>
  space < 1 ? start : clamp(start + delta / space)
