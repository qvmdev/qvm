import { useEffect, useRef } from 'react'

type Point = [x: number, y: number, size: number, alpha: number]
type Draw = (ctx: CanvasRenderingContext2D, w: number, h: number, time: number, grow: number, dot: (p: Point) => void, lean: [number, number]) => void

const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}

/** Rolling ground in front of whatever stands behind it. Near rows hide far ones. */
const terrain: Draw = (ctx, w, h, time, grow, dot) => {
  const rows = 26
  const gap = Math.max(9, w / 150)
  const paper = getComputedStyle(ctx.canvas).getPropertyValue('--paper')
  for (let r = 0; r < rows; r++) {
    const near = r / (rows - 1)
    const depth = near ** 1.7
    const scale = 1.9 - near * 0.95
    const height = (x: number) => {
      const u = (x / w - 0.5) * scale * Math.min(1.6, Math.max(0.7, w / 1100))
      const hill = 0.62 * Math.exp(-((u + 0.34) ** 2) / 0.05) + 0.46 * Math.exp(-((u - 0.42) ** 2) / 0.07)
      const roll = 0.13 * Math.sin(u * 5.5 + r * 0.16 + time * 0.16) + 0.06 * Math.sin(u * 12 - r * 0.3 - time * 0.11)
      return h * (0.5 + depth * 0.56) - h * 0.42 * grow * (hill * (1 - near * 0.55) + roll)
    }
    ctx.beginPath()
    ctx.moveTo(-gap, h)
    for (let x = -gap; x <= w + gap; x += gap) ctx.lineTo(x, height(x))
    ctx.lineTo(w + gap, h)
    ctx.fillStyle = paper
    ctx.fill()
    const spacing = gap * (0.8 + near * 0.55)
    const shift = (w / 2) % spacing
    for (let x = shift - spacing; x < w + spacing; x += spacing) {
      const slope = (height(x + 2) - height(x - 2)) / 4
      const light = 0.5 + Math.max(-0.42, Math.min(0.5, slope * 0.9))
      const edge = smooth(0, 0.1, x / w) * smooth(0, 0.1, 1 - x / w)
      dot([x, height(x), 1 + near * 1.5, grow * light * (0.28 + 0.6 * edge) * (1 - smooth(0.78, 1, near))])
    }
  }
}

/**
 * The ribbon from the QVM banner: a sheet of dots, pinched on the left, that opens and folds as it
 * travels right. The dots drift along it, and it leans a little towards the pointer.
 */
const ribbon: Draw = (_, w, h, time, grow, dot, lean) => {
  const strands = h < 260 ? 40 : 64
  const steps = Math.round(Math.min(96, w / 9))
  const drift = (time * 0.22) % 1
  for (let i = 0; i < steps; i++) {
    const u = (i + drift) / steps
    const open = smooth(0.1, 0.95, u) * grow
    const arrived = smooth(u * 0.7, u * 0.7 + 0.3, grow)
    const ends = smooth(0, 0.16, u) * (1 - smooth(0.7, 1, u))
    const neck = 0.05 - 0.026 * Math.exp(-((u - 0.2) ** 2) / 0.012)
    const phase = u * 2.1 - time * 0.13 + lean[0] * 0.5
    for (let s = 0; s < strands; s++) {
      const v = (s / (strands - 1)) * 2 - 1
      const angle = v * 4.6 + phase
      const y = h * (0.5 + v * neck + open * (0.27 * v + 0.15 * Math.sin(angle) + 0.05 * Math.sin(v * 9 - phase * 1.4) + lean[1] * 0.05))
      const x = u * w + open * w * 0.045 * Math.cos(v * 3.4 + phase * 0.6)
      // Where the sheet turns towards you the rows crowd together, and read as an edge.
      const edge = 1 - Math.min(1, Math.abs(0.27 + 0.69 * Math.cos(angle)) / 0.62)
      dot([x, y, 1.15 + edge * 1.5 + u * 0.5, arrived * ends * (0.3 + edge * 0.7)])
    }
  }
}

const SHAPES = { terrain, ribbon }
const GROW_MS = 2200

/** A decorative field of square dots. It holds still for people who prefer less motion. */
export function Lattice({ shape, className }: { shape: keyof typeof SHAPES; className?: string }) {
  const ref = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const canvas = ref.current
    const ctx = canvas?.getContext('2d')
    if (!canvas || !ctx) return
    const still = matchMedia('(prefers-reduced-motion: reduce)')
    let frame = 0
    let last = 0
    let visible = false
    let since = 0 // when it first came into view
    const lean: [number, number] = [0, 0] // where the pointer is, from -1 to 1, followed slowly
    const aim = [0, 0]

    const draw = (now: number) => {
      const { clientWidth: w, clientHeight: h } = canvas
      const ratio = Math.min(2, devicePixelRatio)
      if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
        canvas.width = Math.round(w * ratio)
        canvas.height = Math.round(h * ratio)
      }
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0)
      ctx.clearRect(0, 0, w, h)
      const ink = getComputedStyle(canvas).color
      const grow = still.matches ? 1 : since ? 1 - (1 - Math.min(1, Math.max(0, now - since) / GROW_MS)) ** 3 : 0
      SHAPES[shape](ctx, w, h, still.matches ? 0 : now / 1000, grow, ([x, y, size, alpha]) => {
        if (alpha < 0.02) return
        ctx.globalAlpha = Math.min(1, alpha)
        ctx.fillStyle = ink
        ctx.fillRect(x - size / 2, y - size / 2, size, size)
        ctx.globalAlpha = 1
      }, lean)
    }
    const loop = (now: number) => {
      frame = visible && !still.matches ? requestAnimationFrame(loop) : 0
      if (now - last > 40) {
        last = now
        lean.forEach((at, i) => { lean[i] = at + (aim[i] - at) * 0.05 })
        draw(now)
      }
    }
    const start = () => { if (!frame && visible && !still.matches) frame = requestAnimationFrame(loop) }
    const resize = new ResizeObserver(() => draw(performance.now()))
    const watch = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting
      if (visible) since ||= performance.now()
      start()
    })
    const follow = (e: PointerEvent) => { if (e.pointerType === 'mouse') { aim[0] = (e.clientX / innerWidth) * 2 - 1; aim[1] = (e.clientY / innerHeight) * 2 - 1 } }
    addEventListener('pointermove', follow, { passive: true })
    resize.observe(canvas)
    watch.observe(canvas)
    still.addEventListener('change', start)
    return () => {
      cancelAnimationFrame(frame)
      removeEventListener('pointermove', follow)
      resize.disconnect()
      watch.disconnect()
      still.removeEventListener('change', start)
    }
  }, [shape])
  return <canvas ref={ref} className={className} aria-hidden="true" />
}
